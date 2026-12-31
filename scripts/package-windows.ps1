# Builds the Windows release package: an installer for the current user, which
# is also what `zetta update` runs to replace an installation.
#
# Needs Inno Setup 6.4 or newer (`winget install JRSoftware.InnoSetup`). The
# installer is not signed with a certificate Windows knows, so SmartScreen asks
# about it when it was downloaded with a browser.
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string]$BuildDirectory,
    [Parameter(Mandatory)] [string]$Target,
    [Parameter(Mandatory)] [string]$Version,
    [Parameter(Mandatory)] [string]$OutputDirectory
)

$ErrorActionPreference = "Stop"
$repository = Split-Path -Parent $PSScriptRoot

function Find-InnoSetupCompiler {
    $onPath = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
    if ($onPath) {
        return $onPath.Source
    }
    foreach ($directory in @(${env:ProgramFiles(x86)}, $env:ProgramFiles, "$env:LOCALAPPDATA\Programs")) {
        $path = Join-Path $directory "Inno Setup 6\ISCC.exe"
        if (Test-Path -LiteralPath $path -PathType Leaf) {
            return $path
        }
    }
    throw "Inno Setup 6 was not found; install it with: winget install JRSoftware.InnoSetup"
}

if ($Target -notlike "x86_64-pc-windows-*") {
    throw "$Target is not a target the installer is built for"
}
$compiler = Find-InnoSetupCompiler
$payload = Join-Path ([System.IO.Path]::GetTempPath()) ("zetta-package-" + [Guid]::NewGuid().ToString("N"))
try {
    $binaries = Join-Path $payload "bin"
    New-Item -ItemType Directory -Force -Path $binaries, "$payload\scripts", "$payload\resources\windows", $OutputDirectory | Out-Null

    foreach ($name in @("zetta.exe", "zetta-gui.exe", "wslx.exe", "conpty.dll", "OpenConsole.exe")) {
        Copy-Item -LiteralPath (Join-Path $BuildDirectory $name) -Destination $binaries
    }
    foreach ($name in @(
        "zmux.exe", "zmux-pty.exe", "zosh.exe", "zosh-server.exe", "zwt.exe", "zpager.exe",
        "zntfy.exe", "ztftp.exe", "zhttp.exe", "zcopy.exe", "zpaste.exe"
    )) {
        $path = Join-Path $BuildDirectory $name
        if (Test-Path -LiteralPath $path -PathType Leaf) {
            Copy-Item -LiteralPath $path -Destination $binaries
        }
    }
    Copy-Item -LiteralPath "$repository\resources\windows\zetta-setup.ps1" -Destination $payload
    Copy-Item -LiteralPath "$repository\scripts\install-windows.ps1" -Destination "$payload\scripts"
    Copy-Item -LiteralPath "$repository\resources\windows\zmux-pty.version" -Destination "$payload\resources\windows"

    # `PackageFormat::WindowsSetup` in crates/zetta_release; the channel
    # follows from the version, as it does there.
    $marker = [ordered]@{
        layout = 4
        channel = $(if ($Version.Contains("-")) { "beta" } else { "stable" })
        target = $Target
        version = $Version
    } | ConvertTo-Json -Compress
    [System.IO.File]::WriteAllText("$payload\zetta-release.json", "$marker`n")

    $name = "zetta-$Version-$Target-setup"
    & $compiler /Qp `
        "/DVersion=$Version" `
        "/DNumericVersion=$(($Version -split '[-+]')[0]).0" `
        "/DRepository=$repository" `
        "/DPayload=$payload" `
        "/DOutputDirectory=$((Resolve-Path -LiteralPath $OutputDirectory).Path)" `
        "/DOutputName=$name" `
        "$repository\resources\windows\zetta.iss"
    if ($LASTEXITCODE -ne 0) {
        throw "Inno Setup failed (exit code $LASTEXITCODE)"
    }
    Write-Host (Join-Path $OutputDirectory "$name.exe")
} finally {
    if (Test-Path -LiteralPath $payload) {
        Remove-Item -LiteralPath $payload -Recurse -Force
    }
}
