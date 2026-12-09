param(
    [string]$Dxc = "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot

Push-Location $root

try {
    cargo fmt --all -- --check

    if ($LASTEXITCODE -ne 0) {
        throw "Formatting validation failed."
    }

    cargo check --locked --all-targets

    if ($LASTEXITCODE -ne 0) {
        throw "Compilation validation failed."
    }

    cargo clippy --locked --all-targets -- -D warnings

    if ($LASTEXITCODE -ne 0) {
        throw "Clippy validation failed."
    }

    cargo build --locked --release

    if ($LASTEXITCODE -ne 0) {
        throw "Release build failed."
    }

    cargo test --locked --release -- --include-ignored --nocapture

    if ($LASTEXITCODE -ne 0) {
        throw "Automated tests failed."
    }

    & "$PSScriptRoot\build-reference.ps1" -Dxc $Dxc

    Write-Host "`nValidation completed successfully."
}
finally {
    Pop-Location
}