# Installing Zetta

## Installing a release

Packages are on the [releases page](https://github.com/SaltwaterC/zetta/releases).
To build Zetta yourself instead, start at
[Bootstrapping a development machine](#bootstrapping-a-development-machine).

- **Debian and Ubuntu, x86-64** (Ubuntu 22.04, Debian 12 or newer): download
  the `.deb` and install it with apt, which also installs the libraries it
  needs. The `./` matters; without it apt looks for a package of that name.

  ```sh
  sudo apt install ./zetta-VERSION-x86_64-unknown-linux-gnu.deb
  ```

- **Linux, for the current user** (x86-64, glibc 2.35 or newer): run the
  release's `install.sh`. It needs no root, neither now nor to update.

  ```sh
  curl -fsSL https://github.com/SaltwaterC/zetta/releases/latest/download/install.sh | sh
  ```

  For a beta, or any other particular release, use that release's own script:
  `https://github.com/SaltwaterC/zetta/releases/download/vVERSION/install.sh`.

  It leaves what a user-local `make install` leaves: `~/.local/zetta.app`, links
  to its programs in `~/.local/bin`, a menu entry, and `~/.local/bin` on `PATH`
  (see [User-local shell PATH setup](#user-local-shell-path-setup)). A program
  of yours that has the name of one of Zetta's in `~/.local/bin` is left alone.
  An installation that is already there is replaced and kept in
  `~/.local/.zetta.app.previous`, including one made with `make install`.

  The libraries Zetta needs are not installed for you: fontconfig, ALSA,
  libxkbcommon with its X11 library, the Wayland client library, and the Vulkan
  loader with a driver. The script says what is missing.

  To install without downloading twice or without a network, get the `.tar.gz`
  of the same release too and pass it with `--package FILE` (`-p`). To remove
  Zetta, pass `--uninstall` (`-u`), after `sh -s --` if you pipe the script; your
  configuration stays.
- **macOS, Apple Silicon**: open the `.dmg` and drag Zetta to Applications. The
  application is not signed with an Apple Developer ID, so macOS refuses to open
  it the first time. Allow it in System Settings > Privacy & Security, with
  **Open Anyway**, or run
  `xattr -dr com.apple.quarantine /Applications/Zetta.app`. The command-line
  tools are inside the bundle, in `Zetta.app/Contents/MacOS`.
- **Windows, x64** (Windows 10 1809 or newer): run the `-setup.exe`. It installs
  for the current user, needs no administrator, and adds a Start menu entry and
  the command-line tools to `PATH`. It is not signed with a certificate Windows
  knows, so SmartScreen may stop it: choose **More info**, then **Run anyway**.
  Uninstall it from Settings > Apps.

## Bootstrapping a development machine

`./scripts/init` installs what a development build needs and skips anything
already present, so it is safe to run again. It is also the project's `init`
command (`zetta cmd init`), which runs it in the active pane. Use `--check`
(`-c`) to report what is missing without installing anything, and `--yes`
(`-y`) to skip the package manager's confirmation.

- **Linux** (apt, dnf, pacman or zypper): a C/C++ compiler, `make`,
  `pkg-config`, `curl`, `git`, and the fontconfig, xkbcommon, xkbcommon-x11 and
  ALSA development packages listed under
  [Linux build requirements](#linux-build-requirements). It asks for `sudo` (or
  `doas`) only when something is missing. On Arch it installs with
  `pacman -Syu`, since Arch does not support partial upgrades. WSL is
  bootstrapped as the Linux distribution it is.
- **macOS**: selects a full Xcode installation if the Command Line Tools are
  selected, opens the Xcode license for you to accept, downloads the Metal
  toolchain, and installs `cmake` with Homebrew, installing Homebrew first if
  it is missing. Xcode itself has to come from the App Store. A shell running
  under Rosetta is refused, because rustup would install an Intel toolchain.
- **Windows**: from PowerShell, `./scripts/init` runs `scripts\init.cmd`, which
  starts `scripts\init-windows.ps1` whatever the execution policy is; Git Bash
  hands over to the same script. It installs Git, GNU Make
  (`ezwinports.make`, or Chocolatey's `make` from an elevated shell) and the
  Visual Studio 2022 Build Tools C++ workload with winget. A Visual Studio
  installation without the C++ tools is reported, not modified. The build
  scripts use the x64 MSVC environment, so on an ARM64 machine rustup is set to
  the `x86_64-pc-windows-msvc` host and Zetta runs under emulation.

On every platform it then installs rustup if needed, the toolchain and targets
pinned in `rust-toolchain.toml`, and any Git submodule that has never been
initialized. A submodule checked out at a different commit is left alone. Once
it finishes, open a new shell if it installed rustup or changed `PATH`.

## Build and run

Zetta uses the Rust toolchain pinned in `rust-toolchain.toml`. Initialize the
Zed submodule before the first build:

```sh
git submodule update --init
cargo run
```

Use `cargo check` for the fastest feedback while editing. `make build` uses an
incremental development build to reduce rebuild time. To build and install an
optimized release binary, set `RELEASE=1` on both commands:

```sh
make build RELEASE=1
make install RELEASE=1
```

GNU Make reserves options beginning with `--`, so `RELEASE=1` is the portable
Makefile equivalent of Cargo's `--release` flag.

The default build includes the standalone `zwt` Git worktree command, the
`zpager` Git diff pager, and the `zetta wt` compatibility route, plus the
bundled Zosh client (`zosh`) and `zosh-server`. Set `WORKTREE=0` on both build
and install commands to omit the worktree command. Set `ZPAGER=0` to omit
`zpager`, or `ZOSH=0` to omit the bundled Zosh client and server executables and
the `zetta mosh` compatibility route. `ZOSH_CLIENT=0` and `ZOSH_SERVER=0`
omit either Zosh component independently.

The `zmux` session multiplexer is enabled by default. Set `ZMUX=0` on both
build and install commands, or omit the Cargo `zmux` feature, to build a
Zetta that keeps background sessions in its owning process and uses ordinary
local PTYs. That build does not produce or install the standalone `zmux`
executables, and `zetta -h` omits the multiplexer commands and the
`-n`/`--no-mux` option. Encrypted session persistence depends on `zmux`, so it
is omitted automatically when `ZMUX=0`.

## User-local shell PATH setup

On Linux and macOS, a user-local `make install` adds the installed executable
directory to the startup files appropriate for the configured login shell:

- Zsh: `${ZDOTDIR:-$HOME}/.zshenv`, which is read by noninteractive commands as
  well as interactive shells. Any older installer entry in `~/.zshrc` is
  migrated, while `zetta init` remains in `~/.zshrc`.
- Bash: `~/.bashrc` before its interactive-shell guard, plus the first existing
  login file among `~/.bash_profile`, `~/.bash_login`, and `~/.profile`.
- Fish: `${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish`, using
  `fish_add_path --path`.
- Other POSIX shells: `~/.profile`.

The PATH blocks are marked and idempotent, and uninstall removes only those
managed blocks while preserving the rest of each file. Explicit startup-file
bypasses such as `zsh -f`, `bash --norc`, and `fish --no-config` do not read
these entries.

## Linux build requirements

Linux defaults to Wayland. Build with `make build X11=1` to include the X11
backend as well. GPUI currently links both xkbcommon libraries on Linux, so
Debian and Ubuntu builds require these packages even for the default Wayland
build:

```sh
sudo apt install libfontconfig-dev libxkbcommon-dev libxkbcommon-x11-dev
```

The `notifications` feature (enabled by default; see
[Serial and network tools](tools.md#desktop-notifications)) plays its built-in
notification tones through ALSA, which requires the ALSA development package
at build time:

```sh
sudo apt install libasound2-dev
```

Building with `NOTIFY=0` (or `--no-default-features` without re-enabling
`notifications`) omits this requirement and desktop notifications. The
badge-only `zetta attention` command remains available in that build; its
`--notify` option is rejected.

The `clipboard` feature (enabled by default; see
[Serial and network tools](tools.md#clipboard)) needs no extra system
packages to build. Building with `CLIPBOARD=0` (or `--no-default-features`
without re-enabling `clipboard`) omits `zetta copy`, `zetta paste`, and the
`zcopy` and `zpaste` executables and `pbcopy`/`pbpaste` shell integration aliases.
For a headless SSH or zosh host, the standalone helpers can be installed from
the same checkout with `cargo install --path crates/zclip --no-default-features
--locked`. That build uses the displaying Zetta window's clipboard when its
interactive terminal channel answers and has no machine-local fallback.

The built-in vi editor's syntax highlighting is enabled by default. Build
with `SYNTAX_HIGHLIGHTING=0` (or `--no-default-features` without re-enabling
`syntax-highlighting`) to use the plain editor without the bundled
Tree-sitter grammars. See [the supported grammar list](usage.md#built-in-vi-syntax-highlighting).

## macOS build and runtime requirements

Install Rust tooling via:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

The tooling from Homebrew raises some challenges.

macOS builds require CMake and the full Xcode installation. Install CMake with
Homebrew or otherwise ensure that `cmake` is available on `PATH`:

```sh
brew install cmake
```

Select the full Xcode developer directory rather than the standalone Command
Line Tools directory, then accept the Xcode license if prompted:

```sh
sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -license
```

GPUI requires Xcode's Metal compiler. Confirm that the selected developer
directory provides it before building:

```sh
xcrun --find metal
```

Note:

Metal needs to be installed if the Xcode version is not the full version or
it was not installed during initial setup:

```sh
xcodebuild -downloadComponent MetalToolchain
```

The graphical application also requires a Metal-capable GPU at runtime. This
is separate from the Metal compiler requirement above: installing Xcode makes
the compiler available but does not provide a Metal device. Virtual machines
must expose a Metal-compatible GPU to the guest; otherwise Zetta's CLI
commands work, but the graphical application exits during GPUI startup. Check
the reported display and Metal support with:

```sh
system_profiler SPDisplaysDataType
```

Install the application bundle and its command-line entry point with:

```sh
make build
make install
```

This installs `~/Applications/Zetta.app`, including the Zetta icon and the
development binaries, and creates `~/.local/bin/zetta`, `~/.local/bin/zmux`,
`~/.local/bin/zosh`, `~/.local/bin/zosh-server`, `~/.local/bin/zwt`,
`~/.local/bin/zpager`, and `~/.local/bin/zntfy` as command-line launchers or
binaries for the bundled tools.
It also adds `~/.local/bin` to the installing user's shell startup file so new
shells can invoke them directly. See [user-local shell PATH setup](#user-local-shell-path-setup)
for the shell-specific startup files. Native panes prepend the running
executable's directory to `PATH` as before. `make uninstall` removes the
application bundle, CLI entry points, and managed PATH blocks.

For a system-wide installation, run `sudo make install PREFIX=/usr/local
MAC_APPLICATIONS_DIR=/Applications`.

## Windows

The Windows build includes zosh.exe and zosh-server.exe beside the Zetta and
zmux executables. The installer copies them into the application directory so
zetta mosh can find the standalone Zosh client and the local Zosh server can be
run directly.

Build a development executable from PowerShell with Chocolatey's GNU Make:

```powershell
make build
```

The build target locates the Visual Studio C++ toolchain with `vswhere.exe` and
initializes its x64 build environment automatically. The **Desktop development
with C++** workload must be installed.

`wslx.exe` carries a static Linux relay for each WSL architecture, which the
build compiles for the `x86_64-unknown-linux-musl` and
`aarch64-unknown-linux-musl` targets and links with the `rust-lld` that ships
with Rust; no Linux C toolchain is needed. `rust-toolchain.toml` lists both
targets, so rustup normally installs them with the pinned toolchain. If the
build reports one missing, install them with:

```sh
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
```

To check the Windows GNU target from Linux, including WSL2, install the Rust
target and Linux-hosted MinGW-w64 tools. On Debian/Ubuntu:

```sh
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64 curl unzip coreutils
make check-windows
```

The build script downloads the pinned ConPTY package, verifies its SHA-256,
and stages `conpty.dll` and `OpenConsole.exe` beside the target executables.
Native Windows uses PowerShell and certutil; Linux/WSL uses curl, unzip and
sha256sum (or shasum). Windows executables and WSL interoperability are not
required for this cross-check. The initial download requires network access;
later builds reuse the versioned ConPTY cache in the Cargo target directory.
`make check-windows` compiles Windows code and tests but does not run them.

The build produces the following runtime files in `target\debug`:

- `zetta.exe`, the console executable
- `zetta-gui.exe`, the no-console launcher used by the Start Menu shortcut
- `wslx.exe`, `wsl.exe` with the shell's SSH agent carried into the
  distribution (see [SSH agents inside WSL](usage.md#ssh-agents-inside-wsl));
  built and installed whatever features are enabled
- `zmux.exe`, the standalone background-session multiplexer
- `zosh.exe`, the bundled standalone Zosh client
- `zosh-server.exe`, the bundled Rust Zosh server
- `zwt.exe`, the standalone Git worktree executable
- `zpager.exe`, the Git diff pager
- `zntfy.exe`, the standalone desktop notification executable when enabled
- `conpty.dll`
- `OpenConsole.exe`

The executable and runtime files required by the installed features must stay
together. Both application executables contain the application icon.

Install Zetta for the current user without administrator privileges:

```powershell
make install
```

For an optimized release build, use `make build RELEASE=1` and
`make install RELEASE=1`; those commands use `target\release`.

This copies the runtime to `%LOCALAPPDATA%\Programs\Zetta`, adds that directory
to the per-user Windows `PATH`, and creates a Start Menu shortcut. The PATH
change is inherited by new processes, so open a new console (or restart a
process that was already running) before invoking `zetta`, `wslx`, `zmux`,
`zosh`, `zosh-server`, `zwt`, or `zntfy`. The shortcut launches `zetta-gui.exe`, which starts
the console-native executable without opening an extra console window. Windows panes use
`zmux` by default with either console backend; `zetta --no-mux` explicitly
selects process-local sessions.

Zetta can be reinstalled while it is running. Windows keeps the previous
runtime under names such as `zetta.old.exe` until its processes exit. Repeating
an identical install preserves that rollback generation; the next changed
install of those hash-checked application files removes it before activating
the new one.

The Windows `zmux-pty.exe` helper is tracked by the installed
`zmux-pty.version` install-revision marker rather than by its build bytes. A
rebuild with the same install revision preserves the helper and its locked
generations, so it does not block an ordinary install. Bump the marker only
when a host behavior fix or protocol change needs deployment; the installer
then activates the new helper and retains any running previous image.

Revision 2 deploys the Ctrl+C bootstrap fix. Upgrading a revision-1 installation
works while Zetta and its multiplexer sessions are running. Existing hosts keep
their consoles and their old image; future pane bootstraps use the active helper.
An already-running pane keeps its original bootstrap until that pane is closed.
The wire protocol remains compatible.

Revision 6 fixes console-server pane startup when the inherited Windows
environment contains internal variables such as `=C:` or `=ExitCode`. Rebuild
and reinstall the helper to deploy this fix. A host already running keeps its
existing image until it exits; restart Zetta and its multiplexer after closing
the existing sessions when it is safe to end them.

If installation reports `Could not upgrade the installed multiplexer: zmux:
invalid host token`, the new files were copied but the running daemon could
not complete its handover. Older daemons can cache a stale host token during
startup. Close Zetta and, once its sessions can safely end, run `zmux stop
--force`, then repeat the installation. The forced stop ends any remaining
sessions. New daemons authenticate the host before caching its endpoint.

The shortcut exposes available profiles in its Windows Jump List, including
when Zetta appears in Start Menu search. Zetta refreshes the entries after
startup and configuration reloads.

Additional installation targets are:

- `make install-binary` updates only the installed executables.
- `make install-assets` recreates only the Start Menu shortcut and requires an
  installed binary.
- `make uninstall` removes the installed runtime, managed `PATH` entry, and
  shortcut.

## Linux desktop integration

Linux installs zosh and zosh-server beside zetta and zmux, and also creates a
user-local zosh symlink when using the user-local install. The standalone Zosh
client is therefore available directly as zosh and is also resolved
automatically by zetta mosh; the server is available as zosh-server for local
sessions and for copying to remote hosts. On a remote host, zetta mosh tries
zosh-server before falling back to stock mosh-server.

Zetta uses `Zetta` as its Wayland application ID and X11 `WM_CLASS`. Build and
install the development binary, desktop entry, and icons for the current user with:

```sh
make build
make install
```

The Linux user-local install stores the application in `~/.local/zetta.app`,
links `~/.local/bin/zetta`, `~/.local/bin/zmux`, `~/.local/bin/zwt`,
`~/.local/bin/zpager`, and `~/.local/bin/zntfy` to their
binaries, and installs the desktop entry under
`~/.local/share/applications`. The desktop entry uses the installed binary and
icon paths directly, so it works even when the desktop session does not have
`~/.local/bin` in its `PATH`. The installer uses the shell-specific startup
files described in [user-local shell PATH setup](#user-local-shell-path-setup),
and `make uninstall` removes its managed PATH blocks. The desktop entry's
**New Window** action invokes
`zetta --new-window`; visible profiles are added as additional actions while
Zetta is running. Only the installed binary the entry launches updates those
actions, so a development build run from the same account never rewrites them,
and `make install-assets` repoints every command in the entry, actions
included, at the installed binary. The primary launch keeps normal
activate-or-reopen behavior.

For a system-wide installation, run `sudo make install PREFIX=/usr`.

Installing the desktop entry makes Zetta available to the desktop; it does not
silently change the preferred terminal. To select Zetta, use **Set as Default
Terminal** from the application menu or command palette. GNOME, Budgie,
Cinnamon, and MATE use `xdg-terminal-exec` plus their legacy GSettings terminal
preference; KDE Plasma and Xfce use `xdg-terminal-exec` plus their per-user
configuration files. The XDG preference is stored in the active desktop's
`~/.config/<desktop>-xdg-terminals.list` file and keeps unrelated entries. If
`update-alternatives` is available, Zetta changes it only when the action is
already running with the required privileges and never invokes `sudo`
automatically. Unsupported or unrecognised desktop sessions still use the XDG
preference when it can be configured.

To build a restricted binary, pass build flags to both the build and install
steps. `SERIAL`, `HTTP`, `TFTP`, `TFTP_SERVER`, `TFTP_CLIENT`, `NOTIFY`,
`CLIPBOARD`, `WORKTREE`, `ZPAGER`, `ZOSH`, `ZOSH_CLIENT`, `ZOSH_SERVER`, and `SELF_UPDATE`
accept `0`, `false`, `no`, and `off`.
`TFTP=0`
disables both TFTP components; the server and client switches can be used
independently:

```sh
make build SERIAL=0 HTTP=0 TFTP=0 NOTIFY=0 CLIPBOARD=0
make install SERIAL=0 HTTP=0 TFTP=0 NOTIFY=0 CLIPBOARD=0

# Keep only the TFTP client.
make build TFTP_SERVER=0

# Include X11 support alongside the default Wayland backend.
make build X11=1

# Omit both the in-process route and the standalone zwt binary.
make build WORKTREE=0
make install WORKTREE=0

# Omit the Git diff pager.
make build ZPAGER=0
make install ZPAGER=0

# Omit the bundled Zosh client/server executables and the zetta mosh route.
make build ZOSH=0
make install ZOSH=0

# Keep only the bundled Zosh client.
make build ZOSH_SERVER=0
make install ZOSH_SERVER=0
# Keep only the bundled Zosh server.
make build ZOSH_CLIENT=0
make install ZOSH_CLIENT=0
```

Disabled tools are omitted from the command palette, default keybindings, and
their implementation is not compiled into the binary. A build without the
TFTP server does not request `cap_net_bind_service` during installation.

When invoked through `sudo`, `make install` uses the existing build artifacts
and does not run Cargo again. Build with the same profile and capability flags
first: for example, `make build RELEASE=1` followed by
`sudo make install RELEASE=1 PREFIX=/usr`. The installer checks every enabled
executable before copying files, so an incomplete build fails before replacing
installed binaries. Plain `make` builds debug executables; it does not refresh
`target/release`.

The TFTP servers need the `cap_net_bind_service` capability to bind UDP port
69: `zetta` for server panes, and `ztftp` for `zetta tftp server`. Installing
replaces both files, which drops a capability granted earlier, so it has to be
granted again after each install. `zetta tftp setcap` does that: it checks
both binaries and does nothing when they already have the capability, or when
`net.ipv4.ip_unprivileged_port_start` already lets every user bind port 69.
Otherwise it runs `sudo setcap cap_net_bind_service=+ep` on exactly those two
files.

A user-local `make install` never asks for a password: it only checks, and if
the capability is missing it says so and leaves the TFTP server unable to bind
port 69 until you grant it. A root install grants it, since root needs no
`sudo` for it. The `SETCAP` variable changes that: `SETCAP=1` grants it on a
user-local install too, through `sudo`, and `SETCAP=0` skips the step on
either. A user-local install that cannot grant it, because there is no
terminal to ask on or the grant is declined, still succeeds and prints the
command to run later.

```sh
make install RELEASE=1             # user-local; reports a missing capability
make install RELEASE=1 SETCAP=1    # user-local; grants it through sudo
zetta tftp setcap                  # grant it later, if missing
zetta tftp setcap --check          # report only; exit 1 when it is missing
```

`setcap` comes from `libcap2-bin` on Debian and Ubuntu, `libcap` on Fedora and
Arch, and `libcap-progs` on openSUSE. Linux ignores file capabilities on a
`nosuid` filesystem, which `zetta tftp setcap` reports instead of granting.
A binary with a file capability runs in the kernel's secure-execution mode, so
`LD_PRELOAD` and `LD_LIBRARY_PATH` do not apply to Zetta once it is granted.

Other supported installation forms are:

- `make install-assets` reinstalls only the desktop entry and icons.
- `make uninstall-assets` removes only those assets.
- `make uninstall` removes the binary, assets, and managed `PATH` entry.
- `sudo make install PREFIX=/usr` selects a traditional system prefix.
- `PREFIX="$HOME/.local/zetta.app"` selects a custom user-local application
  directory.
- `DESTDIR` stages a package build.

Staged installs do not receive filesystem capabilities; packages must apply
`cap_net_bind_service` through their install or post-install metadata. Desktop
and icon caches are refreshed when their utilities are available and `DESTDIR`
is not set.

### WSLg

WSLg exports only applications discovered in system desktop-entry directories,
so use the default `/usr` prefix. Zetta installs 128 px and 512 px hicolor
icons; WSLg requires the 128 px icon for application lookup.

After installing or upgrading under WSL2, close all Zetta windows and run the
following from Windows if the old taskbar icon remains cached:

```powershell
wsl --shutdown
```

## Updating a release installation

An installation made from a release package updates itself:

```sh
zetta update --check   # report whether a newer release exists
zetta update           # download, verify and install it
```

Zetta also looks for a newer release while it runs, shortly after it starts and
every six hours, and offers one in a banner. **Update** runs `zetta update` in a
new tab; nothing is downloaded or installed until then. Set
`"check_for_updates": false` in `config.json`, or turn off **Check for updates**
in Settings > Configuration, to stop looking. `zetta update` still works.

A prerelease such as `0.2.0-beta1` is updated to newer prereleases and to the
release they lead to. Any other version is only ever updated to releases.

How the new version is installed depends on how this one was:

- **Debian package**: `apt-get install`, run as root through `sudo` in a
  terminal or `pkexec` without one. The command is printed first.
- **Linux user installation and macOS**: `~/.local/zetta.app` or `Zetta.app` is
  replaced in a single directory swap, so links to it and the desktop entry keep
  working throughout. If the new `zetta` does not start and report the expected
  version, the swap is undone. The replaced version is kept beside it, in
  `.zetta.app.previous` or `.Zetta.app.previous`, until the next update.
- **Windows**: the release's installer, without its windows. It renames
  programs that are running out of the way, and puts them back if it fails.

Background sessions are handed to the new multiplexer, as `make install` does;
open windows keep running the old version until they are reopened. On Linux,
file capabilities do not carry over to new binaries. The Debian package grants
them again; in a user installation, run `zetta tftp setcap` again if you use the
TFTP server on port 69.

`zetta update` leaves an installation made with `make install` alone, because
it would replace your own build with the published one. To switch such an
installation to release packages, run `zetta update --migrate` once.

### What an update trusts

Which release is the newest comes from a `zetta-update.json` manifest on
<https://zetta.saltwaterc.net>, and the packages it names from GitHub. Neither
place is trusted by itself. The manifest is signed with a release key that
official builds embed. Each release key is a pair, Ed25519 and ML-DSA-87 (the
post-quantum FIPS 204 scheme), and the manifest carries a signature from each
half; `zetta update` requires both to verify before it reads anything else from
the manifest, and checks the package it downloads against the size and SHA-512
the manifest signs. It never installs an older release and, except for the
Debian package, refuses a manifest older than the last it installed from.

A check sends nothing about you or your machine beyond the request itself and a
user agent naming Zetta's version.

### Building without the updater

Builds without release signing keys, which includes every build made from
source unless `ZETTA_RELEASE_PUBLIC_KEYS` is set when it is compiled, cannot
verify a release and so never look for one.

To leave the updater out altogether, for example in a distribution's package,
build with `SELF_UPDATE=0`, or without the Cargo `self-update` feature:

```sh
make build RELEASE=1 SELF_UPDATE=0
```

`zetta update`, the background check and its setting are then not part of the
build. `check_for_updates` is still accepted in `config.json`, and ignored.

### Publishing a release

1. Set the new version in the root `Cargo.toml`, build once so that `Cargo.lock`
   follows, and commit both. A version with a suffix, like `0.2.0-beta1`, is
   released on the beta channel. Suffixes are compared as text, so `beta10`
   would be older than `beta2`; from the tenth on, write `beta.10`.
2. Tag the commit `vVERSION` and push the tag. `main` is the branch stable
   releases are made from, so a version without a suffix is refused unless its
   commit is on `main`. A beta can be tagged on any branch.

`.github/workflows/release.yml` does the rest. It builds the Linux, macOS and
Windows packages and installs each on its own system, signs the manifest, and
publishes everything as a GitHub release, together with an `install.sh` that
installs that release's Linux package. It then deploys the manifest to the
update site, which is what makes `zetta update` see the release, and finally
has the previous release update itself to the new one on every system. A
version that is not newer than what its channel offers is refused before
anything is published.

The workflow's header lists the variable and secrets it needs.
Started by hand from the Actions tab on a branch, it only builds and tries the
packages.

`make package` builds the host's packages into `target/package/`; add
`RELEASE=1` for an optimized build. On Windows it needs
[Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install JRSoftware.InnoSetup`).

The update site is static files on [ShipStatic](https://shipstatic.com):
`stable/zetta-update.json`, `beta/zetta-update.json`, and an unsigned
`latest.json` for scripts. A deployment replaces the whole site, so
`zetta-release site` carries the other channel's manifest forward.
`scripts/update-site.sh` fetches the live manifests and deploys the new ones.
A manifest expires 180 days after it was signed. If a channel goes that long
without a release, `zetta update` reports that until the next one.

### Signing keys

Official builds trust a list of release keys, `ZETTA_RELEASE_PUBLIC_KEYS`
(`KEY_ID=ed25519+ml-dsa-87:BASE64,...`), and accept a manifest signed by any of
them. A key is an Ed25519 key and an ML-DSA-87 key used together, and a
manifest verifies only if both of its signatures do: forging one takes breaking
both schemes, so it stays safe against a quantum attacker as long as ML-DSA
holds, and against a flaw in ML-DSA as long as Ed25519 holds. No key in the list is special: the one the release workflow holds is the
one in use, and the rest are spares kept offline. The build refuses a list of
fewer than two keys, or any key the updater could not verify with, so there is
always a usable spare every installed build already trusts.

Set up with two keys, made with the signing tool in `crates/zetta_release`:

```sh
cargo build --release --manifest-path crates/zetta_release/Cargo.toml
zetta_release=crates/zetta_release/target/release/zetta-release
"$zetta_release" keygen --key-id release-1 --out release-1.json
"$zetta_release" keygen --key-id release-2 --out release-2.json
```

Each key file holds both private keys and is created readable by its owner
alone. Join the two printed lines with a comma into the
`ZETTA_RELEASE_PUBLIC_KEYS` variable of the repository's `release` environment,
store the contents of `release-1.json` as that environment's
`ZETTA_RELEASE_SIGNING_KEY` secret, and move
`release-2.json` to cold storage. Delete both key files from the machine they
were made on once they are stored.

To rotate, because the key in use was compromised or on a schedule:

1. Make a new spare, `release-3`, offline, and put it in cold storage.
2. Change the variable to the spare and the new key, dropping the old one:
   `release-2=...,release-3=...`.
3. Store `release-2.json` as `ZETTA_RELEASE_SIGNING_KEY`, then destroy
   `release-1.json`.
4. Tag and publish a release. It is signed with `release-2`, which every
   installed build trusts; installing it leaves a build trusting `release-2`
   and `release-3`, and no longer the old key.

`sign` names the signing key by finding it in `--public-keys`, so a key the
builds do not trust is refused before anything is published.

What this does not do:

- **A build that skipped every release since a rotation** still updates as long
  as it trusts the key now in use. That holds across one rotation. After two,
  the key in use is one it never saw, and it has to be reinstalled by hand.
  Keeping more spares in the list stretches that.
- **A compromised key stays trusted** by every build that has not yet
  installed the release that drops it. Signing a manifest is not enough on its
  own to push an update to those builds; an attacker would also have to
  publish that manifest on the update site. Rotate as soon as a
  compromise is known all the same.

To try a release before publishing it, serve its manifest and packages from
this machine and point the updater at them:

```sh
"$zetta_release" sign --key KEY.json --public-keys "$ZETTA_RELEASE_PUBLIC_KEYS" \
  --version VERSION --tag vVERSION --base-url http://127.0.0.1:8000 \
  --output target/package/zetta-update.json target/package/zetta-VERSION-*
(cd target/package && python3 -m http.server 8000) &
ZETTA_UPDATE_URL=http://127.0.0.1:8000/zetta-update.json zetta update --check
```

## Next steps

See [Using Zetta](usage.md) for the main controls and
[Configuration](configuration.md) for platform-specific configuration paths,
profiles, themes, and key bindings.
