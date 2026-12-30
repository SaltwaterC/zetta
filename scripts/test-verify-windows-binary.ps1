# Exercise the actual mux smoke-test block without starting Zetta or a daemon.
$ErrorActionPreference = 'Stop'
$tokens = $null
$parseErrors = $null
$verifier = Join-Path $PSScriptRoot 'verify-windows-binary.ps1'
$ast = [Management.Automation.Language.Parser]::ParseFile($verifier, [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) { throw "Verifier parse failed: $parseErrors" }
$muxCheck = $ast.Find({
    param($node)
    $node -is [Management.Automation.Language.IfStatementAst] -and
        $node.Extent.Text -match '^if \(\$muxBinary\)' -and
        $node.Extent.Text.Contains('--version')
}, $false)
if (-not $muxCheck) { throw 'Could not find the mux version smoke test' }
$check = [scriptblock]::Create($muxCheck.Extent.Text)

function Invoke-MockMux {
    param([string]$Argument)
    if ($Argument -ne '--version') { throw "Unexpected argument: $Argument" }
    $global:LASTEXITCODE = $script:mockExitCode
    $script:mockOutput
}
$muxBinary = 'Invoke-MockMux'
$banner = 'zmux 0.1.0 (protocol 1)'
foreach ($case in @(
    @{ Name = 'single-line banner'; Output = @($banner); ExitCode = 0; Valid = $true },
    @{ Name = 'compatibility records'; Output = @($banner, 'CONTROL_VERSION=1', 'CATALOG_VERSION=1', 'ZMUX_PROTOCOL_VERSION=1'); ExitCode = 0; Valid = $true },
    @{ Name = 'CRLF output'; Output = @("$banner`r", "CONTROL_VERSION=1`r"); ExitCode = 0; Valid = $true },
    @{ Name = 'missing banner'; Output = @('CONTROL_VERSION=1'); ExitCode = 0; Valid = $false },
    @{ Name = 'invalid protocol'; Output = @('zmux 0.1.0 (protocol unknown)', 'CONTROL_VERSION=1'); ExitCode = 0; Valid = $false },
    @{ Name = 'nonzero exit'; Output = @($banner, 'CONTROL_VERSION=1'); ExitCode = 37; Valid = $false },
    @{ Name = 'empty output'; Output = @(); ExitCode = 0; Valid = $false }
)) {
    $script:mockOutput = $case.Output
    $script:mockExitCode = $case.ExitCode
    $accepted = $true
    try { & $check } catch {
        if ($_.Exception.Message -notlike '*--version failed its CLI smoke test') { throw }
        $accepted = $false
    }
    if ($accepted -ne $case.Valid) { throw "Incorrect smoke-test result for $($case.Name)" }
}
Write-Output 'Windows mux version smoke tests passed.'
