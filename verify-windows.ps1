#requires -Version 5.1
[CmdletBinding()]
param([string]$ToolRoot)

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
$settings = 'CARGO_HOME','RUSTUP_HOME','CARGO_TARGET_DIR','PATH','RUSTFLAGS','LIBRARY_PATH','CARGO_NET_OFFLINE','ANIMATIC_STUDIO_PROFILE'
$prior = @{}
foreach ($key in $settings) { $prior[$key] = [Environment]::GetEnvironmentVariable($key) }
try {
    $env:ANIMATIC_STUDIO_PROFILE = Join-Path $PSScriptRoot ('target/verify-' + [Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($env:ANIMATIC_STUDIO_PROFILE) | Out-Null
    if ($ToolRoot) {
        $root = (Resolve-Path -LiteralPath $ToolRoot).Path
        $env:CARGO_HOME = Join-Path $root 'cargo'
        $env:RUSTUP_HOME = Join-Path $root 'rustup'
        $env:CARGO_TARGET_DIR = Join-Path $root 'build'
        $env:PATH = "$root\cargo\bin;$PSScriptRoot\target\gx-tools;$root\llvm\bin;$env:PATH"
        $env:RUSTFLAGS = '-C debuginfo=0'
        $env:LIBRARY_PATH = Join-Path $env:RUSTUP_HOME 'toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\lib\self-contained'
        $env:CARGO_NET_OFFLINE = 'true'
        if (!(Test-Path -LiteralPath "$env:LIBRARY_PATH\libgcc.a")) { throw 'GNU runtime not found.' }
    }
    & rustfmt --edition 2024 --check native/launcher.rs
    if ($LASTEXITCODE) { throw 'Launcher formatting failed.' }
    foreach ($manifest in 'Cargo.toml','native/Cargo.toml') {
        & cargo fmt --manifest-path $manifest -- --check
        if ($LASTEXITCODE) { throw "Formatting failed for $manifest." }
        & cargo check --locked --all-targets --manifest-path $manifest
        if ($LASTEXITCODE) { throw "Check failed for $manifest." }
        & cargo clippy --locked --all-targets --manifest-path $manifest -- -D warnings
        if ($LASTEXITCODE) { throw "Clippy failed for $manifest." }
        & cargo test --locked --release --manifest-path $manifest
        if ($LASTEXITCODE) { throw "Tests failed for $manifest." }
        & cargo build --locked --release --manifest-path $manifest
        if ($LASTEXITCODE) { throw "Build failed for $manifest." }
    }
    foreach ($suite in 'studio','studio/tests') {
        & py -B -m unittest discover -s $suite
        if ($LASTEXITCODE) { throw "Python checks failed in $suite." }
    }
    & py -B -m unittest discover -s benchmarks -p test_review.py
    if ($LASTEXITCODE) { throw 'Review contract tests failed.' }
    & py -B research/rattle/check_section_index.py
    if ($LASTEXITCODE) { throw 'Reference index check failed.' }
} finally {
    foreach ($key in $settings) { [Environment]::SetEnvironmentVariable($key, $prior[$key]) }
    Pop-Location
}
