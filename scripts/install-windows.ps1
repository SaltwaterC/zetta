[CmdletBinding()]
param(
    [ValidateSet(
        "Install",
        "InstallBinary",
        "InstallShortcut",
        "Uninstall",
        "UninstallBinary",
        "UninstallShortcut"
    )]
    [string]$Action = "Install",
    [string]$SourceBinary,
    [string]$SourceGuiBinary,
    [string]$SourceMuxBinary,
    [string]$SourcePtyBinary,
    [string]$SourceZoshBinary,
    [string]$SourceZoshServerBinary,
    [string]$SourceZwtBinary,
    [string]$SourcePagerBinary,
    [string]$SourceNotifyBinary,
    [string]$SourceTftpBinary,
    [string]$SourceHttpBinary,
    [string]$SourceCopyBinary,
    [string]$SourcePasteBinary,
    [string]$SourceWslxBinary,
    [switch]$WorktreeEnabled,
    [switch]$MuxDisabled,
    [switch]$UpgradeMux,
    [switch]$ZoshEnabled,
    [switch]$ZoshServerEnabled,
    [switch]$NotifyEnabled,
    # The marker of the release package this installs. Its presence in the
    # installation is what lets `zetta update` replace it, so an installation
    # made without one, from a checkout, has it removed.
    [string]$SourceReleaseMarker,
    [string]$InstallDirectory,
    [string]$ShortcutPath
)

$ErrorActionPreference = "Stop"

if (-not $env:LOCALAPPDATA) {
    throw "LOCALAPPDATA is not set"
}
if (-not $env:APPDATA) {
    throw "APPDATA is not set"
}

$zoshSourceProvided = [bool]$SourceZoshBinary
$zoshServerSourceProvided = [bool]$SourceZoshServerBinary
$notifySourceProvided = [bool]$SourceNotifyBinary
$clipboardEnabled = [bool]$SourceCopyBinary -and [bool]$SourcePasteBinary
if ([bool]$SourceCopyBinary -ne [bool]$SourcePasteBinary) {
    throw "Provide both clipboard helper paths or neither"
}

$repositoryRoot = Split-Path -Parent $PSScriptRoot
$muxEnabled = -not $MuxDisabled
if (-not $SourceBinary) {
    $SourceBinary = Join-Path $repositoryRoot "target\debug\zetta.exe"
}
if (-not $SourceGuiBinary) {
    $SourceGuiBinary = Join-Path (Split-Path -Parent $SourceBinary) "zetta-gui.exe"
}
# wslx.exe is part of every build rather than a feature, so it is always
# installed and always expected beside zetta.exe.
if (-not $SourceWslxBinary) {
    $SourceWslxBinary = Join-Path (Split-Path -Parent $SourceBinary) "wslx.exe"
}
if ($muxEnabled -and -not $SourceMuxBinary) {
    $SourceMuxBinary = Join-Path (Split-Path -Parent $SourceBinary) "zmux.exe"
}
if ($muxEnabled -and -not $SourcePtyBinary) {
    $SourcePtyBinary = Join-Path (Split-Path -Parent $SourceBinary) "zmux-pty.exe"
}
if (-not $SourceZoshBinary) {
    $SourceZoshBinary = Join-Path (Split-Path -Parent $SourceBinary) "zosh.exe"
}
if (-not $SourceZoshServerBinary) {
    $SourceZoshServerBinary = Join-Path (Split-Path -Parent $SourceBinary) "zosh-server.exe"
}
if ($SourceZwtBinary) {
    $WorktreeEnabled = $true
}
if ($zoshSourceProvided) {
    $ZoshEnabled = $true
}
if ($zoshServerSourceProvided) {
    $ZoshServerEnabled = $true
}
if ($notifySourceProvided) {
    $NotifyEnabled = $true
}
if ($WorktreeEnabled -and -not $SourceZwtBinary) {
    $SourceZwtBinary = Join-Path (Split-Path -Parent $SourceBinary) "zwt.exe"
}
if ($NotifyEnabled -and -not $SourceNotifyBinary) {
    $SourceNotifyBinary = Join-Path (Split-Path -Parent $SourceBinary) "zntfy.exe"
}
if (-not $InstallDirectory) {
    $InstallDirectory = Join-Path $env:LOCALAPPDATA "Programs\Zetta"
}
if (-not $ShortcutPath) {
    $ShortcutPath = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Zetta.lnk"
}

$installedBinary = Join-Path $InstallDirectory "zetta.exe"
$installedGuiBinary = Join-Path $InstallDirectory "zetta-gui.exe"
$installedWslxBinary = Join-Path $InstallDirectory "wslx.exe"
$installedMuxBinary = Join-Path $InstallDirectory "zmux.exe"
$installedPtyBinary = Join-Path $InstallDirectory "zmux-pty.exe"
$installedZoshBinary = Join-Path $InstallDirectory "zosh.exe"
$installedZoshServerBinary = Join-Path $InstallDirectory "zosh-server.exe"
$legacyMoshServerBinary = Join-Path $InstallDirectory "mosh-server.exe"
$installedZwtBinary = Join-Path $InstallDirectory "zwt.exe"
$installedPagerBinary = Join-Path $InstallDirectory "zpager.exe"
$installedTftpBinary = Join-Path $InstallDirectory "ztftp.exe"
$installedHttpBinary = Join-Path $InstallDirectory "zhttp.exe"
$installedNotifyBinary = Join-Path $InstallDirectory "zntfy.exe"
$installedCopyBinary = Join-Path $InstallDirectory "zcopy.exe"
$installedPasteBinary = Join-Path $InstallDirectory "zpaste.exe"
$runtimeFileNames = @("conpty.dll", "OpenConsole.exe")
$sourceDirectory = Split-Path -Parent $SourceBinary
$installedReleaseMarker = Join-Path $InstallDirectory ".zetta-release.json"
$pathMarker = Join-Path $InstallDirectory ".zetta-path-managed"
$sourcePtyVersionMarker = Join-Path $repositoryRoot "resources\windows\zmux-pty.version"
$installedPtyVersionMarker = Join-Path $InstallDirectory "zmux-pty.version"
# An installation made before the marker existed contains the revision-1 host.
# Keep this explicit: an unmarked helper must not be treated as compatible after
# the host install revision is deliberately bumped.
$legacyPtyInstallRevision = "1"

function Get-VersionedPath([string]$Path, [string]$Version) {
    $directory = Split-Path -Parent $Path
    $fileName = [System.IO.Path]::GetFileNameWithoutExtension($Path)
    $extension = [System.IO.Path]::GetExtension($Path)
    return Join-Path $directory "$fileName.$Version$extension"
}

# Only installer-owned backup names qualify; do not glob unrelated files.
function Get-RollbackPaths([string]$Path) {
    $oldPath = Get-VersionedPath $Path "old"
    if (Test-Path -LiteralPath $oldPath -PathType Leaf) {
        $oldPath
    }
    $directory = Split-Path -Parent $Path
    if (Test-Path -LiteralPath $directory -PathType Container) {
        $stem = [regex]::Escape([System.IO.Path]::GetFileNameWithoutExtension($Path))
        $extension = [regex]::Escape([System.IO.Path]::GetExtension($Path))
        Get-ChildItem -LiteralPath $directory -File | Where-Object {
            $_.Name -match "^$stem\.old\.[0-9a-f]{32}$extension$"
        } | ForEach-Object { $_.FullName }
    }
}

function Get-AvailableRollbackPath([string]$Path) {
    foreach ($backup in @(Get-RollbackPaths $Path)) {
        try {
            Remove-Item -LiteralPath $backup -Force
        } catch {
            Write-Host "Retained previous version at $backup"
        }
    }
    $oldPath = Get-VersionedPath $Path "old"
    if (Test-Path -LiteralPath $oldPath) {
        return Get-VersionedPath $Path ("old." + [Guid]::NewGuid().ToString("N"))
    }
    return $oldPath
}

function Get-InstallFiles {
    $files = @(
        [pscustomobject]@{ Source = $SourceBinary; Destination = $installedBinary },
        [pscustomobject]@{ Source = $SourceGuiBinary; Destination = $installedGuiBinary },
        [pscustomobject]@{ Source = $SourceWslxBinary; Destination = $installedWslxBinary }
    )
    if ($muxEnabled) {
        $files += [pscustomobject]@{ Source = $SourceMuxBinary; Destination = $installedMuxBinary }
    }
    if ($ZoshEnabled) {
        $files += [pscustomobject]@{ Source = $SourceZoshBinary; Destination = $installedZoshBinary }
    }
    if ($ZoshServerEnabled) {
        $files += [pscustomobject]@{ Source = $SourceZoshServerBinary; Destination = $installedZoshServerBinary }
    }
    if ($WorktreeEnabled) {
        $files += [pscustomobject]@{ Source = $SourceZwtBinary; Destination = $installedZwtBinary }
    }
    if ($SourcePagerBinary) {
        $files += [pscustomobject]@{ Source = $SourcePagerBinary; Destination = $installedPagerBinary }
    }
    if ($NotifyEnabled) {
        $files += [pscustomobject]@{ Source = $SourceNotifyBinary; Destination = $installedNotifyBinary }
    }
    if ($SourceTftpBinary) {
        $files += [pscustomobject]@{ Source = $SourceTftpBinary; Destination = $installedTftpBinary }
    }
    if ($SourceHttpBinary) {
        $files += [pscustomobject]@{ Source = $SourceHttpBinary; Destination = $installedHttpBinary }
    }
    if ($clipboardEnabled) {
        $files += [pscustomobject]@{ Source = $SourceCopyBinary; Destination = $installedCopyBinary }
        $files += [pscustomobject]@{ Source = $SourcePasteBinary; Destination = $installedPasteBinary }
    }
    if ($SourceReleaseMarker) {
        $files += [pscustomobject]@{ Source = $SourceReleaseMarker; Destination = $installedReleaseMarker }
    }
    foreach ($fileName in $runtimeFileNames) {
        $files += [pscustomobject]@{
            Source = Join-Path $sourceDirectory $fileName
            Destination = Join-Path $InstallDirectory $fileName
        }
    }
    return $files
}

function Get-PtyInstallFile {
    if (-not $muxEnabled) {
        return $null
    }
    return [pscustomobject]@{ Source = $SourcePtyBinary; Destination = $installedPtyBinary }
}

function Remove-DisabledWorktreeFiles {
    if ($WorktreeEnabled) {
        return
    }
    foreach ($path in @(
        $installedZwtBinary,
        (Get-VersionedPath $installedZwtBinary "new"),
        (Get-VersionedPath $installedZwtBinary "old")
    )) {
        if (Test-Path -LiteralPath $path) {
            try {
                Remove-Item -LiteralPath $path -Force
                Write-Host "Removed $path"
            } catch {
                Write-Warning "Could not remove disabled worktree executable ${path}: $_"
            }
        }
    }
}

function Remove-DisabledPagerFiles {
    if ($SourcePagerBinary) {
        return
    }
    foreach ($path in @(
        $installedPagerBinary,
        (Get-VersionedPath $installedPagerBinary "new"),
        (Get-VersionedPath $installedPagerBinary "old")
    )) {
        if (Test-Path -LiteralPath $path) {
            try {
                Remove-Item -LiteralPath $path -Force
                Write-Host "Removed $path"
            } catch {
                Write-Warning "Could not remove disabled diff pager executable ${path}: $_"
            }
        }
    }
}

function Remove-DisabledNotifyFiles {
    if ($NotifyEnabled) {
        return
    }
    foreach ($path in @(
        $installedNotifyBinary,
        (Get-VersionedPath $installedNotifyBinary "new"),
        (Get-VersionedPath $installedNotifyBinary "old")
    )) {
        if (Test-Path -LiteralPath $path) {
            try {
                Remove-Item -LiteralPath $path -Force
                Write-Host "Removed $path"
            } catch {
                Write-Warning "Could not remove disabled notification executable ${path}: $_"
            }
        }
    }
}

function Remove-DisabledTftpFiles {
    if ($SourceTftpBinary) { return }
    foreach ($path in @($installedTftpBinary, (Get-VersionedPath $installedTftpBinary "new"), (Get-VersionedPath $installedTftpBinary "old"))) {
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
    }
}

function Remove-DisabledHttpFiles {
    if ($SourceHttpBinary) { return }
    foreach ($path in @($installedHttpBinary, (Get-VersionedPath $installedHttpBinary "new"), (Get-VersionedPath $installedHttpBinary "old"))) {
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
    }
}

function Remove-DisabledClipboardFiles {
    if ($clipboardEnabled) { return }
    foreach ($binary in @($installedCopyBinary, $installedPasteBinary)) {
        foreach ($path in @($binary, (Get-VersionedPath $binary "new"), (Get-VersionedPath $binary "old"))) {
            if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
        }
    }
}

function Remove-DisabledZoshFiles {
    if ($ZoshEnabled) {
        return
    }
    foreach ($path in @(
        $installedZoshBinary,
        (Get-VersionedPath $installedZoshBinary "new"),
        (Get-VersionedPath $installedZoshBinary "old")
    )) {
        if (Test-Path -LiteralPath $path) {
            try {
                Remove-Item -LiteralPath $path -Force
                Write-Host "Removed $path"
            } catch {
                Write-Warning "Could not remove disabled Zosh client executable ${path}: $_"
            }
        }
    }
}

function Remove-DisabledZoshServerFiles {
    if ($ZoshServerEnabled) {
        return
    }
    foreach ($path in @(
        $installedZoshServerBinary,
        (Get-VersionedPath $installedZoshServerBinary "new"),
        (Get-VersionedPath $installedZoshServerBinary "old")
    )) {
        if (Test-Path -LiteralPath $path) {
            try {
                Remove-Item -LiteralPath $path -Force
                Write-Host "Removed $path"
            } catch {
                Write-Warning "Could not remove disabled zosh-server executable ${path}: $_"
            }
        }
    }
}

function Remove-DisabledMuxFiles {
    if ($muxEnabled) {
        return
    }
    foreach ($path in @(
        $installedMuxBinary,
        (Get-VersionedPath $installedMuxBinary "new"),
        (Get-VersionedPath $installedMuxBinary "old"),
        $installedPtyBinary,
        (Get-VersionedPath $installedPtyBinary "new"),
        (Get-VersionedPath $installedPtyBinary "old"),
        $installedPtyVersionMarker
    )) {
        if (Test-Path -LiteralPath $path) {
            try {
                Remove-Item -LiteralPath $path -Force
                Write-Host "Removed $path"
            } catch {
                Write-Warning "Could not remove disabled multiplexer file ${path}: $_"
            }
        }
    }
}

# What `zetta update` keeps in an installation, none of which means anything
# in one it does not update.
function Remove-ReleaseFiles {
    if (Test-Path -LiteralPath $installedReleaseMarker) {
        Remove-Item -LiteralPath $installedReleaseMarker -Force
    }
    if (-not (Test-Path -LiteralPath $InstallDirectory -PathType Container)) {
        return
    }
    $prefix = "." + (Split-Path -Leaf $InstallDirectory)
    foreach ($name in @(".zetta-update.json", "$prefix.lock")) {
        $path = Join-Path $InstallDirectory $name
        if (Test-Path -LiteralPath $path) {
            Remove-Item -LiteralPath $path -Force
        }
    }
    Get-ChildItem -LiteralPath $InstallDirectory -Directory -Force |
        Where-Object { $_.Name.StartsWith("$prefix.update-") } |
        ForEach-Object { Remove-Item -LiteralPath $_.FullName -Recurse -Force }
}

function Remove-LegacyMoshServerFiles {
    foreach ($path in @(
        $legacyMoshServerBinary,
        (Get-VersionedPath $legacyMoshServerBinary "new"),
        (Get-VersionedPath $legacyMoshServerBinary "old")
    )) {
        if (Test-Path -LiteralPath $path) {
            try {
                Remove-Item -LiteralPath $path -Force
                Write-Host "Removed legacy $path"
            } catch {
                # A detached legacy server may still have this image open.
                # Keep the install moving; the renamed server is independent
                # and a later uninstall can clean up the old image.
                Write-Warning "Could not remove legacy Mosh server executable ${path}: $_"
            }
        }
    }
}

function Get-PtyInstallRevision([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "Required Windows file not found at $Path. Run 'make build' first."
    }
    $version = [string]((Get-Content -LiteralPath $Path -Raw -ErrorAction Stop).Trim())
    if ([string]::IsNullOrWhiteSpace($version) -or $version -notmatch "^[0-9]+$") {
        throw "The Windows pseudoconsole host version marker at $Path is not a decimal version."
    }
    return $version
}

function Test-PtyInstallCurrent([string]$SourceVersion) {
    if (-not (Test-Path -LiteralPath $installedPtyBinary -PathType Leaf)) {
        return $false
    }

    if (Test-Path -LiteralPath $installedPtyVersionMarker -PathType Leaf) {
        $installedVersion = [string](
            (Get-Content -LiteralPath $installedPtyVersionMarker -Raw -ErrorAction Stop).Trim()
        )
    } else {
        $installedVersion = $legacyPtyInstallRevision
    }
    return $installedVersion -eq $SourceVersion
}

function Ensure-PtyVersionMarker([string]$SourceVersion) {
    if (Test-Path -LiteralPath $installedPtyVersionMarker -PathType Leaf) {
        return
    }
    Set-Content -LiteralPath $installedPtyVersionMarker -Value $SourceVersion -NoNewline -Encoding ASCII
    Write-Host "Recorded the Windows pseudoconsole host install revision at $installedPtyVersionMarker"
}

function Test-InstallFilesCurrent($InstallFiles) {
    foreach ($file in $InstallFiles) {
        if (-not (Test-Path -LiteralPath $file.Destination -PathType Leaf)) {
            return $false
        }
        $sourceInfo = Get-Item -LiteralPath $file.Source
        $destinationInfo = Get-Item -LiteralPath $file.Destination
        if ($sourceInfo.Length -ne $destinationInfo.Length) {
            return $false
        }
        $sourceHash = (Get-FileHash -LiteralPath $file.Source -Algorithm SHA256).Hash
        $destinationHash = (Get-FileHash -LiteralPath $file.Destination -Algorithm SHA256).Hash
        if ($sourceHash -ne $destinationHash) {
            return $false
        }
    }
    return $true
}

function Normalize-PathEntry([string]$PathEntry) {
    return [System.IO.Path]::GetFullPath($PathEntry).TrimEnd([char[]]@('\', '/'))
}

function Add-InstallDirectoryToUserPath {
    $normalizedInstallDirectory = Normalize-PathEntry $InstallDirectory
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $entries = @($userPath -split ';' | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
    $alreadyPresent = $entries | Where-Object {
        (Normalize-PathEntry $_).Equals(
            $normalizedInstallDirectory,
            [StringComparison]::OrdinalIgnoreCase
        )
    }
    if ($alreadyPresent) {
        return
    }

    $newUserPath = (@($entries) + $normalizedInstallDirectory) -join ';'
    [Environment]::SetEnvironmentVariable("Path", $newUserPath, "User")
    Set-Content -LiteralPath $pathMarker -Value "Managed by the Zetta installer." -NoNewline
    Write-Host "Added $normalizedInstallDirectory to the user PATH (open a new console to use it)"
}

function Remove-InstallDirectoryFromUserPath {
    if (-not (Test-Path -LiteralPath $pathMarker -PathType Leaf)) {
        return
    }
    $normalizedInstallDirectory = Normalize-PathEntry $InstallDirectory
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $entries = @($userPath -split ';' | Where-Object {
        -not [string]::IsNullOrWhiteSpace($_) -and
        -not (Normalize-PathEntry $_).Equals(
            $normalizedInstallDirectory,
            [StringComparison]::OrdinalIgnoreCase
        )
    })
    [Environment]::SetEnvironmentVariable("Path", ($entries -join ';'), "User")
    Remove-Item -LiteralPath $pathMarker -Force
    Write-Host "Removed $normalizedInstallDirectory from the user PATH"
}

function Install-Binary {
    $installFiles = @(Get-InstallFiles)
    $ptyInstallFile = $null
    $ptyInstallFiles = @()
    if ($muxEnabled) {
        $ptyInstallFile = Get-PtyInstallFile
        $ptyInstallFiles = @($ptyInstallFile)
    }
    foreach ($file in @($installFiles) + $ptyInstallFiles) {
        if (-not (Test-Path -LiteralPath $file.Source -PathType Leaf)) {
            throw "Required Windows file not found at $($file.Source). Run 'make build' first."
        }
    }

    $sourcePtyVersion = $null
    $replacePty = $false
    if ($muxEnabled) {
        $sourcePtyVersion = Get-PtyInstallRevision $sourcePtyVersionMarker
        $replacePty = -not (Test-PtyInstallCurrent $sourcePtyVersion)
    }
    Remove-DisabledWorktreeFiles
    Remove-DisabledPagerFiles
    Remove-DisabledNotifyFiles
    Remove-DisabledClipboardFiles
    Remove-DisabledTftpFiles
    Remove-DisabledHttpFiles
    Remove-DisabledMuxFiles
    Remove-DisabledZoshFiles
    Remove-DisabledZoshServerFiles
    Remove-LegacyMoshServerFiles
    if (-not $SourceReleaseMarker) {
        Remove-ReleaseFiles
    }

    if (-not $replacePty -and (Test-InstallFilesCurrent $installFiles)) {
        if ($muxEnabled) {
            Ensure-PtyVersionMarker $sourcePtyVersion
        }
        Add-InstallDirectoryToUserPath
        Write-Host "Zetta and its Windows runtime are already current at $InstallDirectory"
        return
    }

    New-Item -ItemType Directory -Force -Path $InstallDirectory | Out-Null
    if ($muxEnabled -and -not $replacePty) {
        Ensure-PtyVersionMarker $sourcePtyVersion
    }

    $filesToInstall = @($installFiles)
    if ($replacePty) {
        $filesToInstall += $ptyInstallFile
    }

    $previousPtyVersionMarkerExists = Test-Path -LiteralPath $installedPtyVersionMarker -PathType Leaf
    $previousPtyVersionMarker = $null
    if ($replacePty -and $previousPtyVersionMarkerExists) {
        $previousPtyVersionMarker = [System.IO.File]::ReadAllBytes($installedPtyVersionMarker)
    }

    # Running images can survive more than one upgrade. Keep locked backups
    # and reserve a separate rollback path for this transaction.
    $rollbackPaths = @{}
    foreach ($file in $filesToInstall) {
        $stagedPath = Get-VersionedPath $file.Destination "new"
        if (Test-Path -LiteralPath $stagedPath) {
            Remove-Item -LiteralPath $stagedPath -Force
        }
        $rollbackPaths[$file.Destination] = Get-AvailableRollbackPath $file.Destination
    }

    try {
        foreach ($file in $filesToInstall) {
            $stagedPath = Get-VersionedPath $file.Destination "new"
            Copy-Item -LiteralPath $file.Source -Destination $stagedPath
        }
    } catch {
        foreach ($file in $filesToInstall) {
            $stagedPath = Get-VersionedPath $file.Destination "new"
            if (Test-Path -LiteralPath $stagedPath) {
                Remove-Item -LiteralPath $stagedPath -Force
            }
        }
        throw
    }

    $archivedFiles = @()
    $activatedFiles = @()
    try {
        foreach ($file in $filesToInstall) {
            if (Test-Path -LiteralPath $file.Destination) {
                $oldPath = $rollbackPaths[$file.Destination]
                Move-Item -LiteralPath $file.Destination -Destination $oldPath
                $archivedFiles += $file
            }
        }
        foreach ($file in $filesToInstall) {
            $stagedPath = Get-VersionedPath $file.Destination "new"
            Move-Item -LiteralPath $stagedPath -Destination $file.Destination
            $activatedFiles += $file
        }
        if ($replacePty) {
            Set-Content -LiteralPath $installedPtyVersionMarker -Value $sourcePtyVersion -NoNewline -Encoding ASCII
        }
    } catch {
        $installError = $_
        foreach ($file in $activatedFiles) {
            try {
                Remove-Item -LiteralPath $file.Destination -Force
            } catch {
                Write-Warning "Could not remove partially installed $($file.Destination): $_"
            }
        }
        foreach ($file in $archivedFiles) {
            $oldPath = $rollbackPaths[$file.Destination]
            if (Test-Path -LiteralPath $oldPath) {
                try {
                    Move-Item -LiteralPath $oldPath -Destination $file.Destination
                } catch {
                    Write-Warning "Could not restore $($file.Destination): $_"
                }
            }
        }
        foreach ($file in $filesToInstall) {
            $stagedPath = Get-VersionedPath $file.Destination "new"
            if (Test-Path -LiteralPath $stagedPath) {
                Remove-Item -LiteralPath $stagedPath -Force
            }
        }
        if ($replacePty) {
            try {
                if ($previousPtyVersionMarkerExists) {
                    [System.IO.File]::WriteAllBytes(
                        $installedPtyVersionMarker,
                        $previousPtyVersionMarker
                    )
                } elseif (Test-Path -LiteralPath $installedPtyVersionMarker) {
                    Remove-Item -LiteralPath $installedPtyVersionMarker -Force
                }
            } catch {
                Write-Warning "Could not restore ${installedPtyVersionMarker}: $_"
            }
        }
        throw $installError
    }

    foreach ($file in $archivedFiles) {
        $oldPath = $rollbackPaths[$file.Destination]
        try {
            Remove-Item -LiteralPath $oldPath -Force
        } catch {
            Write-Host "Retained running previous version at $oldPath"
        }
    }

    Add-InstallDirectoryToUserPath
    Write-Host "Installed Zetta and its Windows runtime to $InstallDirectory"
}

function Invoke-MuxUpgrade {
    if (-not $UpgradeMux -or -not $muxEnabled) {
        return
    }

    # Windows PowerShell turns redirected native stderr into ErrorRecords.
    # Capture those before deciding whether the exit status is an error.
    $previousErrorActionPreference = $ErrorActionPreference
    try {
        $ErrorActionPreference = "Continue"
        $output = @(& $installedMuxBinary --upgrade 2>&1)
        $exitCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previousErrorActionPreference
    }
    if ($exitCode -eq 0) {
        foreach ($line in $output) {
            Write-Host $line
        }
        return
    }

    $message = $output -join [Environment]::NewLine
    if ($message -match "no multiplexer is running") {
        return
    }
    if ($SourceReleaseMarker) {
        # The new version is installed, which is what a failure of the package's
        # installer would deny. The old multiplexer keeps its sessions.
        Write-Warning "Background sessions are still on the old multiplexer: $message"
        return
    }
    throw "Could not upgrade the installed multiplexer: $message"
}

function Install-Shortcut {
    if (-not (Test-Path -LiteralPath $installedGuiBinary -PathType Leaf)) {
        throw "Installed GUI launcher not found at $installedGuiBinary. Install the binaries first."
    }

    $shortcutDirectory = Split-Path -Parent $ShortcutPath
    New-Item -ItemType Directory -Force -Path $shortcutDirectory | Out-Null

    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($ShortcutPath)
    $shortcut.TargetPath = $installedGuiBinary
    $shortcut.WorkingDirectory = $env:USERPROFILE
    $shortcut.IconLocation = "$installedGuiBinary,0"
    $shortcut.Description = "Zetta terminal emulator"
    $shortcut.Save()
    & $installedBinary --register-windows-shell $ShortcutPath
    if ($LASTEXITCODE -ne 0) {
        throw "Zetta failed to register its Windows shell integration (exit code $LASTEXITCODE)."
    }
    Write-Host "Created Start Menu shortcut at $ShortcutPath"
}

function Uninstall-Shortcut {
    if (Test-Path -LiteralPath $ShortcutPath) {
        Remove-Item -LiteralPath $ShortcutPath -Force
        Write-Host "Removed Start Menu shortcut at $ShortcutPath"
    }
}

function Unregister-WindowsIntegration {
    if (-not (Test-Path -LiteralPath $installedBinary -PathType Leaf)) {
        return
    }
    & $installedBinary --unregister-windows-shell
    if ($LASTEXITCODE -ne 0) {
        throw "Zetta failed to unregister its Windows shell integration (exit code $LASTEXITCODE)."
    }
    Write-Host "Removed Zetta-owned Windows terminal registration"
}

function Uninstall-Binary {
    Unregister-WindowsIntegration
    Remove-InstallDirectoryFromUserPath
    $filesToRemove = @(Get-InstallFiles)
    if ($muxEnabled) {
        $filesToRemove += Get-PtyInstallFile
    } else {
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedMuxBinary }
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedPtyBinary }
    }
    if (-not $WorktreeEnabled) {
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedZwtBinary }
    }
    if (-not $SourcePagerBinary) {
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedPagerBinary }
    }
    if (-not $SourceTftpBinary) {
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedTftpBinary }
    }
    if (-not $SourceHttpBinary) {
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedHttpBinary }
    }
    if (-not $clipboardEnabled) {
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedCopyBinary }
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedPasteBinary }
    }
    if (-not $NotifyEnabled) {
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedNotifyBinary }
    }
    if (-not $ZoshEnabled) {
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedZoshBinary }
    }
    if (-not $ZoshServerEnabled) {
        $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $installedZoshServerBinary }
    }
    $filesToRemove += [pscustomobject]@{ Source = $null; Destination = $legacyMoshServerBinary }
    foreach ($file in $filesToRemove) {
        $installedPaths = @($file.Destination, (Get-VersionedPath $file.Destination "new"))
        $installedPaths += @(Get-RollbackPaths $file.Destination)
        foreach ($installedFile in $installedPaths) {
            if (Test-Path -LiteralPath $installedFile) {
                Remove-Item -LiteralPath $installedFile -Force
                Write-Host "Removed $installedFile"
            }
        }
    }
    if (Test-Path -LiteralPath $installedPtyVersionMarker) {
        Remove-Item -LiteralPath $installedPtyVersionMarker -Force
        Write-Host "Removed $installedPtyVersionMarker"
    }
    Remove-ReleaseFiles
    if ((Test-Path -LiteralPath $InstallDirectory -PathType Container) -and
        -not (Get-ChildItem -LiteralPath $InstallDirectory -Force | Select-Object -First 1)) {
        Remove-Item -LiteralPath $InstallDirectory -Force
    }
}

switch ($Action) {
    "Install" {
        Install-Binary
        Invoke-MuxUpgrade
        Install-Shortcut
    }
    "InstallBinary" { Install-Binary }
    "InstallShortcut" { Install-Shortcut }
    "Uninstall" {
        Uninstall-Shortcut
        Uninstall-Binary
    }
    "UninstallBinary" { Uninstall-Binary }
    "UninstallShortcut" { Uninstall-Shortcut }
}
