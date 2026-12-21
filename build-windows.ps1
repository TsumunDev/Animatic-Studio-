#requires -Version 5.1
# Compile a fresh Windows distribution without modifying any existing installation.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $releases = Join-Path $PSScriptRoot 'releases'
    $release = '2.5.1-beta-projection-r2'
    $dest = Join-Path $releases $release
    $launcher = Join-Path $PSScriptRoot 'Animatic Studio.exe'
    $backup = Join-Path $PSScriptRoot 'target'
    if ((Test-Path -LiteralPath $launcher) -and
        ((Get-Item -LiteralPath $launcher -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Refusing to replace a launcher link.'
    }
    if (Test-Path -LiteralPath $dest) {
        throw "Already installed: $dest. Build in a fresh checkout to keep this installation intact."
    }
    $target = if ($env:CARGO_TARGET_DIR) {
        [IO.Path]::GetFullPath($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($env:CARGO_TARGET_DIR))
    } else {
        Join-Path $PSScriptRoot 'target'
    }
    foreach ($manifest in 'Cargo.toml', 'native/Cargo.toml') {
        & cargo build --locked --release --manifest-path $manifest --target-dir $target
        if ($LASTEXITCODE -ne 0) { throw "Cargo failed for $manifest." }
    }
    $build = Join-Path $target 'release'
    $stage = Join-Path $releases ('.build-' + [Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory((Join-Path $stage 'bin')) | Out-Null
    [IO.Directory]::CreateDirectory((Join-Path $stage 'studio')) | Out-Null
    Copy-Item -LiteralPath "$build/animatic-studio-engine.exe" -Destination "$stage/bin/animatic-studio-engine.exe"
    Copy-Item -LiteralPath "$build/animatic-studio-native.exe" -Destination "$stage/bin/animatic-studio-native.exe"
    foreach ($file in 'assemble_tiles.py','assets.py','blender_compact.py','blender_navigation.py','blender_import.py',
        'blender_scene_preset.py','blender_textured.py','compact_palette.py','compact_effects.py','compact_recovery.py','map_palette.py','stage_textures.py','stage_models.py',
        'pipeline.py','tiled_export.py','vanilla_defaults.py','vanilla_model_defaults.json','compact_entities.py',
        'mob_shapes.py','mob_rig.py','mob_motion.py',
        'entity_models.py','entity_materials.py','entity_armor.py','entity_motion.py','block_motion.py','usd_shot.py','export_usd.py') {
        Copy-Item -LiteralPath "$PSScriptRoot/studio/$file" -Destination "$stage/studio/$file"
    }
    $exchange = Join-Path $stage 'studio/exchange'
    [IO.Directory]::CreateDirectory($exchange) | Out-Null
    foreach ($file in 'check_review.py','check_sound.py','check_plate.py','exchange.py') {
        Copy-Item -LiteralPath "$PSScriptRoot/benchmarks/$file" -Destination $exchange
    }
    $previous = $env:GX_RELEASE
    try {
        $env:GX_RELEASE = $release
        $candidate = Join-Path $stage 'launcher.exe'
        & rustc --edition 2024 -D warnings -O native/launcher.rs -o $candidate
        if ($LASTEXITCODE -ne 0) { throw 'Launcher compilation failed.' }
    } finally {
        $env:GX_RELEASE = $previous
    }
    # A freshly copied executable can be briefly locked by Windows.
    for ($attempt=0; ; $attempt++) {
        try {
            [IO.Directory]::Move($stage, $dest)
            break
        } catch [System.UnauthorizedAccessException], [System.IO.IOException] {
            if ($attempt -ge 10 -or (Test-Path -LiteralPath $dest)) { throw }
            Start-Sleep -Milliseconds 500
        }
    }
    $candidate = Join-Path $dest 'launcher.exe'
    $probe = Start-Process -FilePath "$dest\bin\animatic-studio-native.exe" -ArgumentList '--help' -WindowStyle Hidden -PassThru -Wait
    if ($probe.ExitCode -ne 0) { throw 'The packaged Studio failed its startup check.' }
    if (Test-Path -LiteralPath $launcher) {
        [IO.Directory]::CreateDirectory($backup) | Out-Null
        $old = Join-Path $backup ('launcher-' + [Guid]::NewGuid().ToString('N') + '.exe')
        [IO.File]::Replace($candidate, $launcher, $old)
    } else {
        [IO.File]::Move($candidate, $launcher)
    }
    Write-Output "Ready: $launcher"
} finally {
    Pop-Location
}
