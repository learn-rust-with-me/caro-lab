[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('Smoke', 'Migration', 'Stress100OneWorker', 'Stress100TwoWorkers', 'Stress1000')]
    [string] $Mode,
    [Parameter(Mandatory = $true)] [string] $ReportDir,
    [string] $PackageDir,
    [string] $VerificationJson,
    [switch] $AllowNonTargetHardware
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$script = Join-Path $PSScriptRoot 'uat_v14_37.py'
$destination = [IO.Path]::GetFullPath($ReportDir)
$argsForUat = @()
switch ($Mode) {
    'Smoke' {
        if (-not $PackageDir -or -not $VerificationJson) {
            throw 'Smoke requires PackageDir and VerificationJson from verified CI artifacts.'
        }
        $argsForUat = @('windows', '--package', [IO.Path]::GetFullPath($PackageDir),
            '--verification', [IO.Path]::GetFullPath($VerificationJson), '--gui')
    }
    'Migration' { $argsForUat = @('migration') }
    'Stress100OneWorker' { $argsForUat = @('stress','--games','100','--workers','1','--deadline','3600') }
    'Stress100TwoWorkers' { $argsForUat = @('stress','--games','100','--workers','2','--deadline','3600') }
    'Stress1000' { $argsForUat = @('stress','--games','1000','--workers','2','--deadline','14400') }
}
if ($Mode.StartsWith('Stress') -and -not $AllowNonTargetHardware) {
    $argsForUat += '--require-target-8g'
}
$argsForUat += @('--out', $destination)
Push-Location $repo
try {
    & python $script @argsForUat
    if ($LASTEXITCODE -ne 0) { throw "UAT failed: exit $LASTEXITCODE; inspect $destination\evidence" }
} finally {
    Pop-Location
}
