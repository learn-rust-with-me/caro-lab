$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
cargo audit --version
if ($LASTEXITCODE -ne 0) { throw 'Install cargo-audit explicitly: cargo install cargo-audit --locked' }
if (-not (Test-Path Cargo.lock)) {
    cargo generate-lockfile
    if ($LASTEXITCODE -ne 0) { throw 'Lockfile generation failed' }
}
cargo audit
if ($LASTEXITCODE -ne 0) { throw 'Dependency audit failed' }
