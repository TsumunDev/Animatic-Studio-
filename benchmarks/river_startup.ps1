# Run from the checkout with the installed local example and beta.
$ErrorActionPreference = 'Stop'
$root = (New-Item -ItemType Directory -Path ("target/qa20/bench-" + [guid]::NewGuid())).FullName
$stage = (Resolve-Path releases/2.0.0-beta-repetition/bin/geonexis-native.exe).Path
$source = (Resolve-Path examples/Studio-2.0.0-beta/Vallee).Path
$old = $env:GEONEXIS_PROFILE, $env:GX_STAGE_PNG, $env:GX_HOME_PNG
try {
    for ($i = 0; $i -lt 3; $i++) {
        $dir = (New-Item -ItemType Directory -Path "$root/Rive été $i").FullName
        Copy-Item "$source/*.json" -Destination $dir
        Copy-Item -LiteralPath "$source/audio" -Destination $dir -Recurse
        New-Item -ItemType File -Path "$dir/studio.lock" | Out-Null
        $env:GEONEXIS_PROFILE = (New-Item -ItemType Directory -Path "$root/Profil $i").FullName
        foreach ($phase in 'fresh','warm') {
            $env:GX_STAGE_PNG = "$root/$i-$phase.png"
            $env:GX_HOME_PNG = "$root/$i-$phase-home.png"
            $timer = [Diagnostics.Stopwatch]::StartNew()
            $proc = Start-Process -FilePath $stage -ArgumentList ('--project "' + $dir + '" --stage') -WindowStyle Hidden -PassThru
            $peak = 0
            while (!$proc.WaitForExit(40)) {
                $proc.Refresh()
                if (!$proc.HasExited) { $peak = [Math]::Max([long]$peak, $proc.PeakWorkingSet64) }
                if ($timer.Elapsed.TotalSeconds -gt 70) {
                    $proc.Kill()
                    throw "Unresponsive capture in $dir"
                }
            }
            $timer.Stop()
            if ($proc.ExitCode -or !(Test-Path -LiteralPath $env:GX_STAGE_PNG)) { throw "No picture in $dir" }
            $hash = (Get-FileHash -LiteralPath $env:GX_STAGE_PNG).Hash
            "GX_PERF $phase $i $($timer.ElapsedMilliseconds) $([Math]::Round($peak/1MB,1)) $hash" |
                Tee-Object -FilePath "$root/observations.txt" -Append
        }
    }
} finally {
    $env:GEONEXIS_PROFILE, $env:GX_STAGE_PNG, $env:GX_HOME_PNG = $old
}
$root
