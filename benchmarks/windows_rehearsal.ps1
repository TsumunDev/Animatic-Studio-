param(
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][string]$Baseline,
    [Parameter(Mandatory)][string]$Candidate,
    [ValidateRange(3,10)][int]$Pairs=3
)
$ErrorActionPreference='Stop'
$root=(New-Item -ItemType Directory -Path (Join-Path $PWD ("target/qa194/Essai Vallée "+[guid]::NewGuid()))).FullName
$rows=New-Object System.Collections.Generic.List[object]
$bins=@((Resolve-Path -LiteralPath $Baseline).Path,(Resolve-Path -LiteralPath $Candidate).Path)
$sourcePath=(Resolve-Path -LiteralPath $Source).Path
if (!(Test-Path -LiteralPath "$sourcePath/geonexis.json") -or (Test-Path -LiteralPath "$sourcePath/level.dat")) {throw 'Expected a disposable studio fixture'}
$previous=@($env:GEONEXIS_PROFILE,$env:GX_STAGE_PNG)
try{
    for($i=0;$i -lt $Pairs;$i++){
        foreach($k in @(($i%2), (1-($i%2)))){
            $dir=(New-Item -ItemType Directory -Path "$root/$i-$k").FullName
            $project=(New-Item -ItemType Directory -Path "$dir/Vallee").FullName
            Get-ChildItem -LiteralPath $sourcePath -File | Where-Object { $_.Extension -in '.json','.png' } | Copy-Item -Destination $project
            Copy-Item -LiteralPath "$sourcePath/takes" -Recurse -Destination $project
            $env:GEONEXIS_PROFILE=(New-Item -ItemType Directory -Path "$dir/profile").FullName
            foreach($phase in 'fresh','warm'){
                $env:GX_STAGE_PNG="$dir/$phase.png"
                $timer=[Diagnostics.Stopwatch]::StartNew()
                $p=Start-Process -FilePath $bins[$k] -WindowStyle Hidden -ArgumentList ('--project "'+$project+'" --stage') -PassThru
                $peak=0
                while(!$p.WaitForExit(40)){
                    $p.Refresh()
                    if(!$p.HasExited){$peak=[Math]::Max([long]$peak,$p.PeakWorkingSet64)}
                    if($timer.Elapsed.TotalSeconds -gt 120){$p.Kill(); throw 'Capture timeout'}
                }
                $timer.Stop()
                if($p.ExitCode -or !(Test-Path -LiteralPath $env:GX_STAGE_PNG)){throw "Capture failed in $dir"}
                $rows.Add([pscustomobject]@{package=(Split-Path (Split-Path (Split-Path $bins[$k])) -Leaf); pair=$i; phase=$phase; elapsed_ms=$timer.ElapsedMilliseconds;peak_mib=[Math]::Round($peak/1MB,1);png=(Get-FileHash $env:GX_STAGE_PNG).Hash})
                $rows | Export-Csv -Encoding UTF8 -Path "$root/timings.csv"
            }
        }
    }
}finally{
    $env:GEONEXIS_PROFILE=$previous[0]
    $env:GX_STAGE_PNG=$previous[1]
}
$rows | Format-Table -Property package,pair,phase,elapsed_ms,peak_mib
"$root/timings.csv"
