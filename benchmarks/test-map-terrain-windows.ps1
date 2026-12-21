#requires -Version 5.1
<#
.SYNOPSIS
  Test the installed Animatic Studio window at its initial whole-world scale, not a local zoom.
.DESCRIPTION
  Pass an already generated, closed, disposable Java save whose extent exceeds the detail window.
  No Minecraft/Blender process is needed. The test only reads the save. It keeps two small
  JSON files under a fresh system-temp directory, never in the save. A pass exercises
  native painting and measured nonempty terrain, not a manual visual-fidelity comparison.
.PARAMETER Native
  Path to animatic-studio-native.exe.
.PARAMETER Engine
  Path to animatic-studio-engine.exe with map-tile support.
.PARAMETER World
  World root of the test copy, or its region directory.
.EXAMPLE
  .\benchmarks\test-map-terrain-windows.ps1 -Native .\bin\animatic-studio-native.exe -Engine .\bin\animatic-studio-engine.exe -World C:\QA\world
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Native,
    [Parameter(Mandatory=$true)][string]$Engine,
    [Parameter(Mandatory=$true)][string]$World,
    [ValidateRange(5,600)][int]$TimeoutSeconds=120,
    [int]$SampleBlockX=1472,
    [int]$SampleBlockZ=2496
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'

function Get-LiteralItem([string]$Path, [bool]$Directory) {
    $entry=Get-Item -LiteralPath $Path -ErrorAction Stop
    if ($entry.PSProvider.Name -ne 'FileSystem' -or $entry.PSIsContainer -ne $Directory) {
        throw "Unexpected file type: $Path"
    }
    return $entry
}

function Get-Sample([string]$Path) {
    # Two 8 KiB samples per file, plus full file length and mtime. In MCA files this
    # covers the complete location/timestamp tables and the final two sectors.
    $entry=Get-LiteralItem $Path $false
    $fs=[IO.File]::Open($entry.FullName,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::ReadWrite)
    try {
        $length=$fs.Length
        $front=[int][Math]::Min(8192L,$length)
        $tail=[int][Math]::Min(8192L,$length-$front)
        $bytes=New-Object 'Byte[]' ($front+$tail)
        foreach ($part in @(@(0L,0,$front),@(($length-$tail),$front,$tail))) {
            if ($part[2] -eq 0) {continue}
            [void]$fs.Seek([long]$part[0],[IO.SeekOrigin]::Begin)
            $start=[int]$part[1]; $end=$start+[int]$part[2]
            while ($start -lt $end) {
                $read=$fs.Read($bytes,$start,$end-$start)
                if ($read -le 0) {throw "File changed or truncated during read: $Path"}
                $start+=$read
            }
        }
        $sha=[Security.Cryptography.SHA256]::Create()
        try {
            $hash=[BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-','').ToLowerInvariant()
        } finally {$sha.Dispose()}
    } finally {$fs.Dispose()}
    return [PSCustomObject]@{
        file=$entry.FullName; bytes=$length; mtime_utc_ticks=$entry.LastWriteTimeUtc.Ticks.ToString()
        sampled_bytes=$front+$tail; sample_sha256=$hash
    }
}

function Assert-Outside([string]$TestPath,[string]$Excluded) {
    $cp=[IO.Path]::GetFullPath($TestPath).TrimEnd('\','/')
    $ep=[IO.Path]::GetFullPath($Excluded).TrimEnd('\','/')
    if ($cp.Equals($ep,[StringComparison]::OrdinalIgnoreCase) -or
        $cp.StartsWith($ep+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)) {
        throw 'Evidence must not be written into the test world.'
    }
}

$nativePath=(Get-LiteralItem $Native $false).FullName
$enginePath=(Get-LiteralItem $Engine $false).FullName
$worldPath=(Get-LiteralItem $World $true).FullName
if ($nativePath -eq $enginePath) {throw 'Native and engine must be different executables.'}
$dirs=@((Join-Path $worldPath 'dimensions\minecraft\overworld\region'),(Join-Path $worldPath 'region'),$worldPath)
$regionPath=$null
foreach ($d in $dirs) {
    if ([IO.Directory]::Exists($d) -and (@([IO.Directory]::EnumerateFiles($d,'r.*.*.mca') | Select-Object -First 1).Count -gt 0)) {
        $regionPath=$d; break
    }
}
if ($null -eq $regionPath) {throw 'No existing Java Anvil regions found in test world.'}
$sampleFiles=@()
$level=Join-Path $worldPath 'level.dat'
if ([IO.File]::Exists($level)) {$sampleFiles+=$level}
$rx=[int][Math]::Floor($SampleBlockX / 512.0)
$rz=[int][Math]::Floor($SampleBlockZ / 512.0)
$targetRegion=Join-Path $regionPath ("r.{0}.{1}.mca" -f $rx,$rz)
if ([IO.File]::Exists($targetRegion)) {$sampleFiles+=$targetRegion}
$sampleFiles+=@([IO.Directory]::EnumerateFiles($regionPath,'r.*.*.mca') | Select-Object -First 2)
$sampleFiles=@($sampleFiles | Select-Object -Unique)
$before=@($sampleFiles | ForEach-Object {Get-Sample $_})
$tmp=[IO.Path]::Combine([IO.Path]::GetTempPath(),('geonexis-map-terrain-'+[Guid]::NewGuid().ToString('N')))
Assert-Outside $tmp $worldPath
[void][IO.Directory]::CreateDirectory($tmp)
$reportPath=[IO.Path]::Combine($tmp,'window.json')
$validationPath=[IO.Path]::Combine($tmp,'validation.json')
$info=New-Object Diagnostics.ProcessStartInfo
$info.FileName=$nativePath
$info.WorkingDirectory=Split-Path -LiteralPath $nativePath
$info.UseShellExecute=$false
$info.CreateNoWindow=$true
$info.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
$info.EnvironmentVariables['GEONEXIS_BIN']=$enginePath
$info.EnvironmentVariables['GEONEXIS_NATIVE_SMOKE_WORLD']=$worldPath
$info.EnvironmentVariables['GEONEXIS_NATIVE_SMOKE_REPORT']=$reportPath
$info.EnvironmentVariables['GEONEXIS_NATIVE_SMOKE_TERRAIN']='1'
$info.EnvironmentVariables.Remove('GEONEXIS_NATIVE_SMOKE_BLOCK_XZ')
$proc=New-Object Diagnostics.Process
$proc.StartInfo=$info
$clock=[Diagnostics.Stopwatch]::StartNew()
$issue=$null; $report=$null; $started=$false
try {
    $started=$proc.Start()
    if (!$started) {throw 'Native process did not start.'}
    if (!$proc.WaitForExit($TimeoutSeconds*1000)) {throw 'Timed out before initial terrain frame.'}
    if ($proc.ExitCode -ne 0) {throw "Native process exited with $($proc.ExitCode)."}
    if (![IO.File]::Exists($reportPath)) {throw "Native window did not write $reportPath."}
    $report=Get-Content -Raw -Encoding UTF8 -LiteralPath $reportPath | ConvertFrom-Json
    if ($report.PSObject.Properties['error'] -and $report.error) {throw "Application reported: $($report.error)"}
    if ($report.window_frame_drawn -isnot [bool] -or !$report.window_frame_drawn) {throw 'No drawn frame.'}
    if ($report.overview.detail_mode -isnot [bool] -or $report.overview.detail_mode) {throw 'Test requires the initial overview, not a detailed zoom.'}
    if (!$report.overview.dimension) {throw 'Missing dimension identity.'}
    $extent=@($report.overview.chunk_bounds)
    $view=@($report.overview.view_bounds)
    if ($extent.Count -ne 4 -or $view.Count -ne 4 -or
        $view[0] -gt $extent[0] -or $view[1] -gt $extent[1] -or
        $view[2] -lt $extent[2] -or $view[3] -lt $extent[3]) {throw 'The initial viewport did not enclose the save.'}
    if (([long]$report.terrain.tiles_drawn -lt 1) -or ([long]$report.terrain.populated_texels -lt 1)) {
        throw 'No populated terrain was painted in the overview.'
    }
} catch {
    $issue=$_.Exception.Message
} finally {
    $clock.Stop()
    if ($started -and !$proc.HasExited) { $proc.Kill(); [void]$proc.WaitForExit(5000) }
    $proc.Dispose()
}
$after=@($sampleFiles | ForEach-Object {Get-Sample $_})
$unchanged=(($before | ConvertTo-Json -Depth 4 -Compress) -ceq ($after | ConvertTo-Json -Depth 4 -Compress))
if (!$unchanged) {$issue="World integrity sample changed. $issue"}
$evidence=[ordered]@{
    result=if ($issue) {'fail'} else {'pass'}
    elapsed_ms=$clock.ElapsedMilliseconds
    raw_report=$reportPath
    sampled_files_unchanged=$unchanged
    integrity_scope='Path, length, mtime and up to 16 KiB per selected file; not a full-world hash.'
    before=$before; after=$after; window=$report; error=$issue
}
[IO.File]::WriteAllText($validationPath,($evidence | ConvertTo-Json -Depth 8),(New-Object Text.UTF8Encoding($false)))
if ($issue) {throw "$issue Evidence: $validationPath"}
[PSCustomObject]@{
    test='initial-world-terrain'; result='pass'; evidence=$validationPath
    chunks=$report.overview.chunk_count; tiles_drawn=$report.terrain.tiles_drawn
    populated_texels=$report.terrain.populated_texels; sampled_files_unchanged=$unchanged
    elapsed_ms=$clock.ElapsedMilliseconds
} | ConvertTo-Json -Compress
