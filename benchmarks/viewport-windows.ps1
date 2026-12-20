#requires -Version 7.0
# Run only on trusted local benchmark scenes. Never save the input file.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Blender,
    [Parameter(Mandatory)][string]$Scene,
    [Parameter(Mandatory)][string]$Report,
    [ValidateSet('initial','steps','full-steps','all-tiles','progressive','progressive-close','near','follow','travel')][string]$Mode='initial',
    [ValidateSet('auto','opengl','vulkan')][string]$Backend='auto',
    [ValidateRange(1024,32768)][int]$LimitMiB=9200
)
$ErrorActionPreference='Stop'
$source=(Resolve-Path -LiteralPath $Scene).Path
$dest=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Report)
if ([IO.Path]::GetExtension($source) -ne '.blend' -or [IO.Path]::GetExtension($dest) -ne '.json') {
    throw 'Expected a .blend and a new .json report'
}
foreach($file in $dest,"$dest.csv","$dest.stats","$dest.gpu.csv"){
    if(Test-Path -LiteralPath $file){ throw "Already exists: $file" }
}
$start=[Diagnostics.ProcessStartInfo]::new((Resolve-Path -LiteralPath $Blender).Path)
$start.UseShellExecute=$false
if ($Backend -ne 'auto') {
    $start.ArgumentList.Add('--gpu-backend')
    $start.ArgumentList.Add($Backend)
}
foreach($arg in @('--factory-startup','--disable-autoexec','--offline-mode','-p',25,25,1280,800,
        $source,'--python-exit-code',1,'--python',"$PSScriptRoot/viewport.py",'--',$dest)){
    if ($Mode -in 'progressive','progressive-close','near','follow','travel' -and $arg -eq '--python') {
        $start.ArgumentList.Add('--python-expr')
        $prefix = if($Mode -in 'follow','travel'){"GX_FOLLOW = True`n"}elseif($Mode -eq 'near'){"GX_NEAR = True`n"}else{''}
        $start.ArgumentList.Add($prefix+[IO.File]::ReadAllText("$PSScriptRoot/../studio/blender_navigation.py"))
    }
    if($Mode -eq 'travel' -and $arg -eq "$PSScriptRoot/viewport.py"){
        $start.ArgumentList.Add("$PSScriptRoot/compact_travel.py")
    } else {
        $start.ArgumentList.Add([string]$arg)
    }
}
$clock=[Diagnostics.Stopwatch]::StartNew()
$start.ArgumentList.Add(([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()/1000).ToString([cultureinfo]::InvariantCulture))
if($Mode -ne 'initial'){ $start.ArgumentList.Add("--$Mode") }
$p=[Diagnostics.Process]::Start($start)
$peak=0L
$reason=''
$observer=$null
try {
    # Query the driver on a separate thread. A slow WMI provider must not
    # delay the process memory guard. Missing data is never recorded as zero.
    if(Get-Command Start-ThreadJob -ErrorAction SilentlyContinue) {
        $observer=Start-ThreadJob -ArgumentList $p.Id -ScriptBlock {
            param($processId)
            while(Get-Process -Id $processId -ErrorAction SilentlyContinue){
                $rows=Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -Filter "Name like 'pid_$($processId)[_]%'" -ErrorAction Stop
                if($rows){
                    [pscustomobject]@{time=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
                        dedicated=($rows.DedicatedUsage | Measure-Object -Sum).Sum
                        shared=($rows.SharedUsage | Measure-Object -Sum).Sum}
                }
                Start-Sleep -Milliseconds 500
            }
        }
    }
    $nextMemoryCheck=0
    while(!$p.WaitForExit(100)){
        $p.Refresh()
        if($p.HasExited){break}
        $peak=[Math]::Max($peak,$p.PeakWorkingSet64)
        if($LimitMiB -gt 9200 -and $clock.ElapsedMilliseconds -ge $nextMemoryCheck){
            $available=(Get-CimInstance Win32_OperatingSystem -ErrorAction Stop).FreePhysicalMemory
            if($available -lt 3*1024*1024){$reason='Less than 3 GiB free'; break}
            $nextMemoryCheck=$clock.ElapsedMilliseconds+900
        }
        if($peak -gt $LimitMiB*1MB -or $clock.Elapsed.TotalSeconds -gt 300){
            $reason='Memory or time limit'
            break
        }
        [pscustomobject]@{time=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
          pid=$p.Id;resident=$p.WorkingSet64} | Export-Csv -LiteralPath "$dest.csv" -Append
    }
} finally {
    if(!$p.HasExited){$p.Kill($true);$p.WaitForExit()}
    [pscustomobject]@{pid=$p.Id;peak=$peak;exit=$p.ExitCode;stop=$reason} |
        ConvertTo-Json | Set-Content -LiteralPath "$dest.stats"
    $exitCode=$p.ExitCode
    $p.Dispose()
    if($observer){
        $observer | Stop-Job
        $observer | Receive-Job -ErrorAction SilentlyContinue | Export-Csv -LiteralPath "$dest.gpu.csv"
        $observer | Remove-Job
    }
}
if($reason){throw $reason}
if(!(Test-Path -LiteralPath $dest) -or $exitCode -ne 0){
    throw 'Viewport benchmark failed.'
}
