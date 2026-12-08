$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
function Invoke-CargoStep {
    param([string[]]$CargoArgs)
    & cargo @CargoArgs
    if ($LASTEXITCODE -ne 0) { throw "Cargo failed: $($CargoArgs -join ' ')" }
}
Invoke-CargoStep -CargoArgs @('check','--workspace','--all-targets')
Invoke-CargoStep -CargoArgs @('test','--workspace','--all-targets')
Invoke-CargoStep -CargoArgs @('test','-p','caro-selfplay','parallel_matches_sequential','--release','--','--ignored')
Invoke-CargoStep -CargoArgs @('clippy','--workspace','--all-targets')
New-Item -ItemType Directory -Force -Path 'data/benchmarks' | Out-Null
& cargo run -p caro-engine --example benchmark --release | Set-Content -Encoding utf8 data/benchmarks/engine-v14-16.csv
if ($LASTEXITCODE -ne 0) { throw 'Benchmark failed' }
Write-Host 'Automated quality gate passed. GUI runtime checks remain manual.'
