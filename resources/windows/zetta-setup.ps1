# What the Windows installer runs: scripts/install-windows.ps1 with the
# arguments for a release package, whose programs are all in one directory.
# A program the package was built without is not there, and is not installed.
#
# Installing: PAYLOAD holds bin\, scripts\ and resources\ as laid out by
# scripts/package-windows.ps1. Uninstalling needs only scripts\.
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateSet("Install", "Uninstall")] [string]$Action,
    [Parameter(Mandatory)] [string]$InstallDirectory
)

$ErrorActionPreference = "Stop"
$payload = $PSScriptRoot
$arguments = @{
    Action = $Action
    InstallDirectory = $InstallDirectory
}
if ($Action -eq "Install") {
    $binaries = Join-Path $payload "bin"
    $arguments.SourceBinary = Join-Path $binaries "zetta.exe"
    $arguments.SourceReleaseMarker = Join-Path $payload "zetta-release.json"
    $optional = @{
        SourceZoshBinary = "zosh.exe"
        SourceZoshServerBinary = "zosh-server.exe"
        SourceZwtBinary = "zwt.exe"
        SourcePagerBinary = "zpager.exe"
        SourceNotifyBinary = "zntfy.exe"
        SourceTftpBinary = "ztftp.exe"
        SourceHttpBinary = "zhttp.exe"
        SourceCopyBinary = "zcopy.exe"
        SourcePasteBinary = "zpaste.exe"
    }
    foreach ($entry in $optional.GetEnumerator()) {
        $path = Join-Path $binaries $entry.Value
        if (Test-Path -LiteralPath $path -PathType Leaf) {
            $arguments[$entry.Key] = $path
        }
    }
    if (Test-Path -LiteralPath (Join-Path $binaries "zmux.exe") -PathType Leaf) {
        $arguments.UpgradeMux = $true
    } else {
        $arguments.MuxDisabled = $true
    }
}
& (Join-Path $payload "scripts\install-windows.ps1") @arguments
