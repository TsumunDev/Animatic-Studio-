#requires -Version 5.1
# Compile a fresh Windows distribution without modifying any existing installation.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $releases = Join-Path $PSScriptRoot 'releases'
    $dest = Join-Path $releases '1.5.1-plateau'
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
    Copy-Item -LiteralPath "$build/geonexis.exe" -Destination "$stage/bin/geonexis-studio.exe"
    Copy-Item -LiteralPath "$build/geonexis-native.exe" -Destination "$stage/bin/geonexis-native.exe"
    foreach ($file in 'assemble_tiles.py','assets.py','blender_compact.py','blender_navigation.py','blender_import.py',
        'blender_scene_preset.py','blender_textured.py','compact_palette.py','compact_effects.py','compact_recovery.py','map_palette.py','stage_textures.py',
        'pipeline.py','tiled_export.py','vanilla_defaults.py','vanilla_model_defaults.json','compact_entities.py',
        'mob_shapes.py','mob_rig.py','mob_motion.py',
        'entity_models.py','entity_materials.py','entity_armor.py','entity_motion.py','block_motion.py','usd_shot.py','export_usd.py') {
        Copy-Item -LiteralPath "$PSScriptRoot/studio/$file" -Destination "$stage/studio/$file"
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
    Write-Output "Ready: $dest\bin\geonexis-native.exe"
} finally {
    Pop-Location
}
