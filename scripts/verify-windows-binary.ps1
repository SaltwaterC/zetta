[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ConsoleBinaryPath,
    [Parameter(Mandatory = $true)]
    [string]$GuiBinaryPath,
    [string]$MuxBinaryPath,
    [string]$PtyBinaryPath,
    [string]$ZoshBinaryPath,
    [string]$ZoshServerBinaryPath,
    [string]$WorktreeBinaryPath,
    [string]$PagerBinaryPath,
    [string]$NotifyBinaryPath,
    [string]$TftpBinaryPath,
    [string]$HttpBinaryPath,
    [string]$CopyBinaryPath,
    [string]$PasteBinaryPath,
    [string]$WslxBinaryPath
)

$ErrorActionPreference = "Stop"
function Get-PeSubsystem([string]$BinaryPath) {
    $binary = (Resolve-Path -LiteralPath $BinaryPath).Path
    $bytes = [System.IO.File]::ReadAllBytes($binary)
    if ($bytes.Length -lt 96 -or $bytes[0] -ne 0x4d -or $bytes[1] -ne 0x5a) {
        throw "$binary is not a valid PE executable"
    }

    $peOffset = [BitConverter]::ToInt32($bytes, 0x3c)
    $subsystemOffset = $peOffset + 92
    if ($peOffset -lt 0 -or $subsystemOffset + 2 -gt $bytes.Length -or
        $bytes[$peOffset] -ne 0x50 -or $bytes[$peOffset + 1] -ne 0x45) {
        throw "$binary has an invalid PE header"
    }
    return [BitConverter]::ToUInt16($bytes, $subsystemOffset)
}

function Invoke-GuiLauncher([string]$BinaryPath, [string]$Argument) {
    $startInfo = New-Object System.Diagnostics.ProcessStartInfo
    $startInfo.FileName = $BinaryPath
    $startInfo.Arguments = $Argument
    $startInfo.UseShellExecute = $false
    $startInfo.CreateNoWindow = $true
    $startInfo.RedirectStandardOutput = $true
    $startInfo.RedirectStandardError = $true
    $process = New-Object System.Diagnostics.Process
    $process.StartInfo = $startInfo
    try {
        $process.Start() | Out-Null
        $stdout = $process.StandardOutput.ReadToEnd()
        $stderr = $process.StandardError.ReadToEnd()
        $process.WaitForExit()
        return [pscustomobject]@{
            ExitCode = $process.ExitCode
            Stdout = $stdout
            Stderr = $stderr
        }
    }
    finally {
        $process.Dispose()
    }
}

$consoleSubsystem = 3
$guiSubsystem = 2
$consoleBinary = (Resolve-Path -LiteralPath $ConsoleBinaryPath).Path
$guiBinary = (Resolve-Path -LiteralPath $GuiBinaryPath).Path
$muxBinary = $null
if ($MuxBinaryPath) {
    $muxBinary = (Resolve-Path -LiteralPath $MuxBinaryPath).Path
}
$ptyBinary = $null
if ($PtyBinaryPath) {
    $ptyBinary = (Resolve-Path -LiteralPath $PtyBinaryPath).Path
}
$zoshBinary = $null
if ($ZoshBinaryPath) {
    $zoshBinary = (Resolve-Path -LiteralPath $ZoshBinaryPath).Path
}
$zoshServerBinary = $null
if ($ZoshServerBinaryPath) {
    $zoshServerBinary = (Resolve-Path -LiteralPath $ZoshServerBinaryPath).Path
}
$worktreeBinary = $null
if ($WorktreeBinaryPath) {
    $worktreeBinary = (Resolve-Path -LiteralPath $WorktreeBinaryPath).Path
}
$notifyBinary = $null
if ($NotifyBinaryPath) {
    $notifyBinary = (Resolve-Path -LiteralPath $NotifyBinaryPath).Path
}
$actualConsoleSubsystem = Get-PeSubsystem $consoleBinary
$actualGuiSubsystem = Get-PeSubsystem $guiBinary
$actualMuxSubsystem = $null
if ($muxBinary) {
    $actualMuxSubsystem = Get-PeSubsystem $muxBinary
}
$actualPtySubsystem = $null
if ($ptyBinary) {
    $actualPtySubsystem = Get-PeSubsystem $ptyBinary
}
$actualZoshSubsystem = $null
if ($zoshBinary) {
    $actualZoshSubsystem = Get-PeSubsystem $zoshBinary
}
$actualZoshServerSubsystem = $null
if ($zoshServerBinary) {
    $actualZoshServerSubsystem = Get-PeSubsystem $zoshServerBinary
}
if ($actualConsoleSubsystem -ne $consoleSubsystem) {
    throw "$consoleBinary uses PE subsystem $actualConsoleSubsystem; expected console subsystem $consoleSubsystem"
}
if ($actualGuiSubsystem -ne $guiSubsystem) {
    throw "$guiBinary uses PE subsystem $actualGuiSubsystem; expected GUI subsystem $guiSubsystem"
}
if ($muxBinary -and $actualMuxSubsystem -ne $consoleSubsystem) {
    throw "$muxBinary uses PE subsystem $actualMuxSubsystem; expected console subsystem $consoleSubsystem"
}
if ($ptyBinary -and $actualPtySubsystem -ne $consoleSubsystem) {
    throw "$ptyBinary uses PE subsystem $actualPtySubsystem; expected console subsystem $consoleSubsystem"
}
if ($zoshBinary -and ($actualZoshSubsystem -ne $consoleSubsystem)) {
    throw "$zoshBinary uses PE subsystem $actualZoshSubsystem; expected console subsystem $consoleSubsystem"
}
if ($zoshServerBinary -and ($actualZoshServerSubsystem -ne $consoleSubsystem)) {
    throw "$zoshServerBinary uses PE subsystem $actualZoshServerSubsystem; expected console subsystem $consoleSubsystem"
}
if ($worktreeBinary) {
    $actualWorktreeSubsystem = Get-PeSubsystem $worktreeBinary
    if ($actualWorktreeSubsystem -ne $consoleSubsystem) {
        throw "$worktreeBinary uses PE subsystem $actualWorktreeSubsystem; expected console subsystem $consoleSubsystem"
    }
}
$pagerBinary = $null
if ($PagerBinaryPath) {
    $pagerBinary = (Resolve-Path -LiteralPath $PagerBinaryPath).Path
    if ((Get-PeSubsystem $pagerBinary) -ne $consoleSubsystem) {
        throw "$pagerBinary does not use the console subsystem"
    }
}
if ($notifyBinary) {
    $actualNotifySubsystem = Get-PeSubsystem $notifyBinary
    if ($actualNotifySubsystem -ne $consoleSubsystem) {
        throw "$notifyBinary uses PE subsystem $actualNotifySubsystem; expected console subsystem $consoleSubsystem"
    }
}

$version = ((& $consoleBinary --version | Out-String).Trim() -replace "`r", "")
$versionExitCode = $LASTEXITCODE
if ($versionExitCode -ne 0 -or $version -notmatch '(?m)^Zetta \S+$' -or
    $version -notmatch '(?m)^CONTROL_VERSION=\d+$' -or
    ($muxBinary -and ($version -notmatch '(?m)^CATALOG_VERSION=\d+$' -or
        $version -notmatch '(?m)^ZMUX_PROTOCOL_VERSION=\d+$'))) {
    throw "$consoleBinary --version failed its CLI smoke test"
}
$guiVersion = Invoke-GuiLauncher $guiBinary "--version"
$guiInvalidArgument = Invoke-GuiLauncher $guiBinary "--definitely-invalid"
$guiVersionText = $guiVersion.Stdout.Trim() -replace "`r", ""
if ($guiVersion.ExitCode -ne 0 -or $guiVersionText -ne $version) {
    throw "$guiBinary failed to forward its CLI arguments and output to $consoleBinary"
}
if ($guiInvalidArgument.ExitCode -eq 0 -or
    $guiInvalidArgument.Stderr -notmatch 'unknown argument') {
    throw "$guiBinary failed to propagate errors from $consoleBinary"
}
$muxVersion = $null
if ($muxBinary) {
    $muxVersion = ((& $muxBinary --version | Out-String).Trim() -replace "`r", "")
    if ($LASTEXITCODE -ne 0 -or $muxVersion -notmatch '(?m)^zmux \S+ \(protocol \d+\)$') {
        throw "$muxBinary --version failed its CLI smoke test"
    }
}
$zoshVersion = $null
if ($zoshBinary) {
    $zoshVersion = & $zoshBinary --version
    if ($LASTEXITCODE -ne 0 -or $zoshVersion -notmatch '^zosh \S+$') {
        throw "$zoshBinary --version failed its CLI smoke test"
    }
}
$zoshServerVersion = $null
if ($zoshServerBinary) {
    $zoshServerVersion = ((& $zoshServerBinary --version | Out-String).Trim() -replace "`r", "")
    if ($LASTEXITCODE -ne 0 -or $zoshServerVersion -notmatch '^zosh-server-rs \S+ \(Mosh protocol 2\)$') {
        throw "$zoshServerBinary --version failed its CLI smoke test"
    }
}
$worktreeHelp = $null
if ($worktreeBinary) {
    $worktreeHelp = ((& $worktreeBinary --help | Out-String).Trim() -replace "`r", "")
    if ($LASTEXITCODE -ne 0 -or $worktreeHelp -notmatch '(?m)^Usage: zwt <COMMAND>$') {
        throw "$worktreeBinary --help failed its CLI smoke test"
    }
}
$notifyHelp = $null
if ($notifyBinary) {
    $notifyHelp = ((& $notifyBinary --help | Out-String).Trim() -replace "`r", "")
    if ($LASTEXITCODE -ne 0 -or $notifyHelp -notmatch '(?m)^Usage: zntfy \[OPTIONS\] \[--\] SUMMARY \[BODY\]$') {
        throw "$notifyBinary --help failed its CLI smoke test"
    }
}

# wslx.exe only forwards to wsl.exe, which a build machine need not have, so it
# is not run. What can go wrong in its build is the embedded Linux relays, one
# per WSL architecture; check both are there.
$wslxBinary = $null
if ($WslxBinaryPath) {
    $wslxBinary = (Resolve-Path -LiteralPath $WslxBinaryPath).Path
    if ((Get-PeSubsystem $wslxBinary) -ne $consoleSubsystem) {
        throw "$wslxBinary does not use the console subsystem"
    }
    $wslxBytes = [System.IO.File]::ReadAllBytes($wslxBinary)
    # Latin-1 maps every byte to one char, so string search finds byte offsets.
    $wslxText = [System.Text.Encoding]::GetEncoding(28591).GetString($wslxBytes)
    $elfMagic = [string][char]0x7f + "ELF"
    $elfHeaders = @{}
    $offset = $wslxText.IndexOf($elfMagic, [StringComparison]::Ordinal)
    while ($offset -ge 0 -and $offset -le $wslxBytes.Length - 20) {
        if ($wslxBytes[$offset + 4] -eq 2) {
            $elfHeaders[[BitConverter]::ToUInt16($wslxBytes, $offset + 18)] = $true
        }
        $offset = $wslxText.IndexOf($elfMagic, $offset + 1, [StringComparison]::Ordinal)
    }
    # e_machine: 0x3e is x86-64, 0xb7 is AArch64.
    if (-not ($elfHeaders.ContainsKey([uint16]0x3e) -and $elfHeaders.ContainsKey([uint16]0xb7))) {
        throw "$wslxBinary does not embed the x86_64 and aarch64 WSL relays"
    }
}

foreach ($clipboardTool in @(
    @{ Path = $CopyBinaryPath; Name = "zcopy" },
    @{ Path = $PasteBinaryPath; Name = "zpaste" }
)) {
    if (-not $clipboardTool.Path) { continue }
    if ((Get-PeSubsystem $clipboardTool.Path) -ne $consoleSubsystem) {
        throw "$($clipboardTool.Path) does not use the console subsystem"
    }
    $helpText = ((& $clipboardTool.Path --help | Out-String).Trim() -replace "`r", "")
    if ($LASTEXITCODE -ne 0 -or $helpText -notmatch "Usage: $($clipboardTool.Name) \[OPTIONS\]") {
        throw "$($clipboardTool.Path) --help failed its CLI smoke test"
    }
}

Write-Host "Verified Windows console executable: $consoleBinary ($version)"
Write-Host "Verified Windows GUI launcher: $guiBinary"
if ($muxBinary) {
    Write-Host "Verified Windows multiplexer executable: $muxBinary ($muxVersion)"
}
if ($ptyBinary) {
    Write-Host "Verified Windows pseudoconsole host: $ptyBinary"
}
if ($zoshBinary) {
    Write-Host "Verified Zosh client executable: $zoshBinary ($zoshVersion)"
}
if ($zoshServerBinary) {
    Write-Host "Verified Zosh server executable: $zoshServerBinary ($zoshServerVersion)"
}
if ($worktreeBinary) {
    Write-Host "Verified standalone worktree executable: $worktreeBinary"
}
if ($pagerBinary) {
    $diffHelp = ((& $pagerBinary --help | Out-String).Trim() -replace "`r", "")
    if ($LASTEXITCODE -ne 0 -or $diffHelp -notmatch '(?m)^Usage: zpager \[OPTIONS\]$') {
        throw "$pagerBinary --help failed its CLI smoke test"
    }
    Write-Host "Verified standalone diff pager executable: $pagerBinary"
}
if ($notifyBinary) {
    Write-Host "Verified standalone notification executable: $notifyBinary"
}
if ($wslxBinary) {
    Write-Host "Verified WSL agent wrapper: $wslxBinary"
}

if ($TftpBinaryPath) {
    if ((Get-PeSubsystem $TftpBinaryPath) -ne 3) { throw "ztftp must use the console subsystem" }
    $tftpHelp = @(& $TftpBinaryPath --help 2>&1) -join "`n"
    if ($LASTEXITCODE -ne 0 -or $tftpHelp -notmatch 'ztftp get' -or $tftpHelp -notmatch 'ztftp server') {
        throw "ztftp --help did not describe client and server commands"
    }
}

if ($HttpBinaryPath) {
    if ((Get-PeSubsystem $HttpBinaryPath) -ne 3) { throw "zhttp must use the console subsystem" }
    $httpHelp = @(& $HttpBinaryPath --help 2>&1) -join "`n"
    if ($LASTEXITCODE -ne 0 -or $httpHelp -notmatch 'zhttp server' -or $httpHelp -notmatch '--allow-host') {
        throw "zhttp --help did not describe server options"
    }
}
