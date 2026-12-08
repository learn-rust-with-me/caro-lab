[CmdletBinding()]
param([switch]$Baseline, [switch]$Bootstrap, [switch]$Extended)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
Set-Location (Split-Path -Parent $PSScriptRoot)
if ($Bootstrap -and -not $Baseline) { throw 'Use -Bootstrap only with -Baseline.' }
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '2' }
$report = $env:CARO_GATE_REPORT_DIR
if (-not $report) { $report = 'reports/quality-gate/{0}-{1}' -f [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssZ'), $PID }
New-Item -ItemType Directory -Force -Path $report | Out-Null
$report = (Resolve-Path $report).Path
$steps = Join-Path $report 'steps.tsv'
if (Test-Path $steps) { throw "Report already exists: $report" }
"step`tstatus`texit_code" | Set-Content -Encoding utf8 $steps
$status = 'FAILED'
$gateExit = 1
function Write-Step([string]$Name,[string]$State,[string]$Code) {
    "$Name`t$State`t$Code" | Add-Content -Encoding utf8 $steps
}
function Invoke-GateStep {
    param([string]$Name,[string[]]$CargoArgs,[switch]$Advisory,[switch]$Csv)
    Write-Host "=== $Name ==="
    $log = Join-Path $report "$Name.log"
    $savedPreference = $ErrorActionPreference
    try {
        # Windows PowerShell 5.1 can wrap native stderr in ErrorRecord objects.
        # Cargo writes progress to stderr, so judge by the native exit code.
        $ErrorActionPreference = 'Continue'
        $global:LASTEXITCODE = 1
        if ($Csv) {
            $csvPath = Join-Path $report "$Name.csv"
            & cargo @CargoArgs 2> $log | Set-Content -Encoding utf8 $csvPath
        } else {
            & cargo @CargoArgs 2>&1 | ForEach-Object { "$_" } | Set-Content -Encoding utf8 $log
        }
        $rc = $LASTEXITCODE
        if ($Csv -and $rc -eq 0 -and (-not (Test-Path $csvPath) -or (Get-Item $csvPath).Length -eq 0)) { $rc = 1 }
    } finally { $ErrorActionPreference = $savedPreference }
    if ($rc -eq 0) { Write-Step $Name 'PASS' '0' }
    elseif ($Advisory) { Write-Step $Name 'WARN' "$rc"; Write-Warning "Advisory failure: $Name (see $log)" }
    else { Write-Step $Name 'FAIL' "$rc"; if (Test-Path $log) { Get-Content $log -Tail 50 | Write-Host }; throw "Cargo step failed: $Name (exit $rc)" }
}
try {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue) -or -not (Get-Command rustc -ErrorAction SilentlyContinue)) {
        $status = 'BLOCKED'; $gateExit = 2; Write-Step 'toolchain' 'BLOCKED' '2'; throw 'Install Rust with rustup first.'
    }
    Invoke-GateStep -Name 'cargo-version' -CargoArgs @('--version')
    & rustc -vV | Set-Content -Encoding utf8 (Join-Path $report 'rustc-version.log')
    if ($LASTEXITCODE -ne 0) { Write-Step 'rustc-version' 'FAIL' "$LASTEXITCODE"; throw 'rustc -vV failed' }
    Write-Step 'rustc-version' 'PASS' '0'
    Invoke-GateStep -Name 'rustfmt-version' -CargoArgs @('fmt','--version')
    Invoke-GateStep -Name 'clippy-version' -CargoArgs @('clippy','--version')
    if (-not (Test-Path Cargo.lock)) {
        if ($Bootstrap) { Invoke-GateStep -Name 'lockfile' -CargoArgs @('generate-lockfile') }
        else { $status = 'BLOCKED'; $gateExit = 2; Write-Step 'lockfile' 'BLOCKED' '2'; throw 'Missing Cargo.lock. Run -Baseline -Bootstrap once, review and commit Cargo.lock.' }
    }
    if (-not (Test-Path Cargo.lock) -or (Get-Item Cargo.lock).Length -eq 0) { $status = 'BLOCKED'; $gateExit = 2; Write-Step 'lockfile' 'BLOCKED' '2'; throw 'Cargo.lock is empty or missing.' }
    Copy-Item Cargo.lock (Join-Path $report 'Cargo.lock')
    Invoke-GateStep -Name 'metadata' -CargoArgs @('metadata','--locked','--no-deps','--format-version','1')
    Invoke-GateStep -Name 'format' -CargoArgs @('fmt','--all','--','--check') -Advisory:$Baseline
    Invoke-GateStep -Name 'check' -CargoArgs @('check','--locked','--workspace','--all-targets')
    Invoke-GateStep -Name 'test' -CargoArgs @('test','--locked','--workspace','--all-targets')
    $clippy = @('clippy','--locked','--workspace','--all-targets')
    if (-not $Baseline) { $clippy += @('--','-D','warnings') }
    Invoke-GateStep -Name 'clippy' -CargoArgs $clippy
    if ($Extended) {
        Invoke-GateStep -Name 'synthetic-storage-stress' -CargoArgs @('test','--locked','-p','caro-selfplay','--release','synthetic_storage_1000','--','--ignored','--nocapture')
        Invoke-GateStep -Name 'parallel-regression' -CargoArgs @('test','--locked','-p','caro-selfplay','--release','parallel_matches_sequential','--','--ignored')
        Invoke-GateStep -Name 'engine-benchmark' -CargoArgs @('run','--locked','--quiet','-p','caro-engine','--example','benchmark','--release') -Csv
        Invoke-GateStep -Name 'selfplay-benchmark' -CargoArgs @('run','--locked','--quiet','-p','caro-selfplay','--example','benchmark','--release','--','2') -Csv
    } else {
        foreach ($name in @('synthetic-storage-stress','parallel-regression','engine-benchmark','selfplay-benchmark')) { Write-Step $name 'SKIPPED' '-' }
    }
    $status = if ($Baseline) { 'BASELINE_ONLY' } else { 'AUTOMATED_PASS' }
    $gateExit = 0
} catch { Write-Host $_ -ForegroundColor Red }
finally {
    $mode = if ($Baseline) { 'baseline' } else { 'strict' }
    @("mode=$mode", "status=$status", "exit_code=$gateExit", "extended=$($Extended.IsPresent)") | Set-Content -Encoding utf8 (Join-Path $report 'result.txt')
    Write-Host "Quality gate: $status. Evidence: $report"
}
exit $gateExit
