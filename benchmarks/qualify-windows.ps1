#requires -Version 7.0
# Fixed Java 26.3 reference cuts. Use a separate, new directory for every run.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Release,
    [Parameter(Mandatory)][string]$World,
    [Parameter(Mandatory)][string]$Client,
    [Parameter(Mandatory)][string]$Pack,
    [Parameter(Mandatory)][string]$Blender,
    [Parameter(Mandatory)][string]$Output,
    [ValidateRange(1,5)][int]$Passes=3,
    [ValidateRange(1024,32768)][int]$LimitMiB=11776
)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Blender).Path
$engineName = 'animatic-studio-engine.exe'
$enginePath = Join-Path $Release "bin/$engineName"
if (!(Test-Path -LiteralPath $enginePath -PathType Leaf)) {
    $enginePath = Join-Path $Release 'bin/geonexis-studio.exe'
}
$engine=(Resolve-Path -LiteralPath $enginePath).Path
$bridge=(Resolve-Path -LiteralPath "$Release/studio/blender_compact.py").Path
$world=(Resolve-Path -LiteralPath $World).Path
$client=(Resolve-Path -LiteralPath $Client).Path
$pack=(Resolve-Path -LiteralPath $Pack).Path
$dest=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
foreach($inputPath in $world,$pack,$Release) {
    $prefix=(Resolve-Path -LiteralPath $inputPath).Path.TrimEnd('\')+'\'
    if ($dest.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)) {throw 'Use a separate output directory'}
}
New-Item -ItemType Directory -Path $dest | Out-Null
$drive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($dest))
$bg=@('-b','--factory-startup','--disable-autoexec','--offline-mode','--python-exit-code',1)
function Get-ReferenceDigests {
    foreach($path in $client,$engine,$bridge,$exe,$pack,"$world/region"){
        Get-ChildItem -LiteralPath $path -File -Recurse | Sort-Object FullName | ForEach-Object {
            [PSCustomObject]@{File=$_.FullName; SHA256=(Get-FileHash -LiteralPath $_.FullName).Hash}
        }
    }
}
function Invoke-SceneCheck([string]$Name,[array]$Options,[string]$Marker) {
    if ($drive.AvailableFreeSpace -lt 3GB) {throw 'Less than 3 GiB free on the output disk'}
    $info=[Diagnostics.ProcessStartInfo]::new($exe)
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $info.RedirectStandardOutput=$info.RedirectStandardError=$true
    foreach($value in $bg+$Options){$info.ArgumentList.Add([string]$value)}
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $proc=[Diagnostics.Process]::Start($info)
    $peak=0L
    $reason=''
    try {
        $stdout=$proc.StandardOutput.ReadToEndAsync()
        $stderr=$proc.StandardError.ReadToEndAsync()
        while(!$proc.WaitForExit(200)){
            $proc.Refresh()
            if ($proc.HasExited) {break}
            $peak=[Math]::Max($peak,$proc.PeakWorkingSet64)
            if($peak -gt ($LimitMiB * 1MB)){$reason='RAM'}
            if($timer.Elapsed.TotalSeconds -gt 300){$reason='timeout'}
            if($drive.AvailableFreeSpace -lt 2GB){$reason='disk'}
            if($reason){$proc.Kill($true); $proc.WaitForExit(); break}
        }
        $timer.Stop()
        $log=$stdout.Result
        [IO.File]::WriteAllText("$dest/$Name.log",$log+[Environment]::NewLine+$stderr.Result)
        $reports=@($log -split '\r?\n' | Where-Object { $_.StartsWith("$Marker ") })
        $stats=[ordered]@{case=$Name; seconds=[Math]::Round($timer.Elapsed.TotalSeconds,2)
            peakMiB=[Math]::Ceiling($peak/1MB); code=$proc.ExitCode; stop=$reason}
        if ($reports.Count) {$stats.result=$reports[-1].Substring($Marker.Length+1) | ConvertFrom-Json}
        $stats | ConvertTo-Json -Compress -Depth 12 | Add-Content -LiteralPath "$dest/report.jsonl"
        Write-Output "$Name $($stats.seconds) s $($stats.peakMiB) MiB"
        if ($reason -or $proc.ExitCode -ne 0 -or !$reports.Count) {throw "Check $Name failed ($reason). Read the local log."}
    } finally {
        if (!$proc.HasExited) {$proc.Kill($true)}
        $proc.Dispose()
    }
}
$before=Get-ReferenceDigests | ConvertTo-Json -Compress
[IO.File]::WriteAllText("$dest/inputs.json",$before)
$common=@('--geonexis',$engine,'--assets',$client,'--side',8,'--scene-preset','raw','--y-range=-64,319','--dense')
$small=@(128,-48,159,-17,'--origin',2303,185,-512)
$wide=@(128,-64,191,-1,'--origin',2559,185,-512,'--focus')
foreach($x in 3..4){foreach($z in 3..4){$wide+=@('--foreground',$x,$z)}}
$cases=[ordered]@{small=$small; wide=$wide; pack=($small+@('--pack',$pack))}
foreach($pass in 1..$Passes){
    foreach($case in $cases.Keys){
        $name="$case-$pass"
        $path="$dest/$name.blend"
        Invoke-SceneCheck "$name-export" (@('--python',$bridge,'--',$world,$path)+$cases[$case]+$common) 'GEONEXIS_COMPACT'
        Invoke-SceneCheck "$name-reopen" @($path,'--python',"$PSScriptRoot/compact_validate.py") 'GX_REOPENED'
        if ($pass -gt 1){
            Invoke-SceneCheck "$name-compare" @('--python',"$PSScriptRoot/compact_buffers.py",'--',"$dest/$case-1.blend",$path) 'GX_BUFFERS'
        }
    }
}
if ((Get-ReferenceDigests | ConvertTo-Json -Compress) -cne $before) {throw 'Reference inputs changed'}
Write-Output 'Reference hashes unchanged.'
