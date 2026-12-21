# From the Animatic Studio checkout, pass a disposable closed world and a new filename prefix outside the save.
param(
    [Parameter(Mandatory=$true)][ValidateSet('0.6.5','0.6.7','0.6.8','0.6.9','0.7.0','0.7.1','0.7.1-navigation','0.7.1-adaptive')][string]$Version,
    [Parameter(Mandatory=$true)][string]$World,
    [Parameter(Mandatory=$true)][string]$Out,
    [ValidateSet('overview','motion','biomes','altitude','complete')][string]$Mode='overview',
    [ValidateRange(1,10)][int]$Trials=3
)
$ErrorActionPreference='Stop'
$dest=(Resolve-Path "$PSScriptRoot/../releases/$Version").Path
$worldPath=(Resolve-Path -LiteralPath $World).Path
$outPath=[IO.Path]::GetFullPath($Out)
if ($outPath.StartsWith($worldPath.TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Choisir un dossier de mesures hors de la sauvegarde'}
if ($Version -eq '0.6.5' -and $Mode -in 'motion','altitude'){throw 'Mode absent de cette version'}
$names=@('WORLD','REPORT','TERRAIN','TERRAIN_HD','BIOMES','ELEVATION','MOTION','BLOCK_XZ','BLOCK_DETAIL','TEXTURE_BLOCK')
$before=@{}
foreach($key in $names){
    $name='GEONEXIS_NATIVE_SMOKE_'+$key
    $before[$name]=[Environment]::GetEnvironmentVariable($name)
    Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
}
try {
    $env:GEONEXIS_NATIVE_SMOKE_WORLD=$worldPath
    if($Mode -eq 'motion'){
        $env:GEONEXIS_NATIVE_SMOKE_MOTION='1'
        $env:GEONEXIS_NATIVE_SMOKE_BLOCK_XZ='2560 -512'
    }else{
        $env:GEONEXIS_NATIVE_SMOKE_TERRAIN='1'
        if($Mode -ne 'complete'){$env:GEONEXIS_NATIVE_SMOKE_TERRAIN_HD='1'}
        if($Mode -eq 'biomes'){$env:GEONEXIS_NATIVE_SMOKE_BIOMES='1'}
        if($Mode -eq 'altitude'){$env:GEONEXIS_NATIVE_SMOKE_ELEVATION='1'}
    }
    foreach($i in 1..$Trials){
        $env:GEONEXIS_NATIVE_SMOKE_REPORT="$outPath-$i.json"
        if(Test-Path -LiteralPath $env:GEONEXIS_NATIVE_SMOKE_REPORT){throw 'Rapport existant'}
        $p=Start-Process "$dest/bin/geonexis-native.exe" -WindowStyle Normal -WorkingDirectory "$dest/bin" -PassThru
        $peak=0L
        while(!$p.WaitForExit(50)){
            $p.Refresh()
            $peak=[Math]::Max($peak,$p.PeakWorkingSet64)
            if(((Get-Date)-$p.StartTime).TotalSeconds -gt 75){throw 'Délai dépassé'}
        }
        $q=Get-Content -Raw -LiteralPath $env:GEONEXIS_NATIVE_SMOKE_REPORT | ConvertFrom-Json
        if($p.ExitCode -ne 0 -or $q.error -or !$q.window_frame_drawn){throw "Échec de la fenêtre $($q.error)"}
        $times=@($q.frame_us|Sort-Object)
        if($Mode -eq 'motion' -and ($times.Count -ne 180 -or $q.preview.step -ne 1)){throw 'Parcours incomplet'}
        if($Mode -notin 'motion','complete' -and $q.terrain.high_detail_populated_texels -lt 1){throw 'Aucun relief détaillé'}
        [pscustomobject]@{Version=$Version;Mode=$Mode;Trial=$i;ElapsedMs=[math]::Round(($p.ExitTime-$p.StartTime).TotalMilliseconds,1);PeakBytes=$peak;P50us=$times[89];P95us=$times[170];Center1=$q.measured_centers;HD=$q.terrain.high_detail_populated_texels;Tiles=$q.terrain.tiles_cached}
    }
}finally{
    foreach($name in $before.Keys){if($null -eq $before[$name]){Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue}else{[Environment]::SetEnvironmentVariable($name,$before[$name])}}
}
