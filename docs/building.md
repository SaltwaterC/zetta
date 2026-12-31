# Building from source

To just use Zetta, [install a release](installation.md) instead.

```sh
git clone https://github.com/SaltwaterC/zetta
cd zetta
./scripts/init   # install what the build needs
cargo run
```

`scripts/init` installs system packages, Rust and the Git submodules. It skips
what you already have, so it's safe to run again. `--check` only reports what's
missing, and `--yes` skips the package manager's questions. If it installed Rust,
open a new shell afterwards.

It handles Linux with apt, dnf, pacman or zypper, macOS, and Windows from
PowerShell.

## Build and install

```sh
make build RELEASE=1
make install RELEASE=1
```

Pass the same options to both. Without `RELEASE=1` you get a slower development
build that compiles faster. `make uninstall` removes it.

| System | Installs to | For everyone |
| --- | --- | --- |
| Linux | `~/.local/zetta.app` | `sudo make install RELEASE=1 PREFIX=/usr` |
| macOS | `~/Applications/Zetta.app` | `sudo make install RELEASE=1 PREFIX=/usr/local MAC_APPLICATIONS_DIR=/Applications` |
| Windows | `%LOCALAPPDATA%\Programs\Zetta` | |

On Linux and macOS the commands are linked into `~/.local/bin`, which is added to
your `PATH`. On Windows the program folder is added to `PATH`. Open a new shell to
pick it up.

You can install over a running Zetta. Background sessions move to the new version,
and open windows keep the old one until reopened.

Installs made this way don't update themselves.

## Leaving things out

Set any of these to `0` on both `make build` and `make install`:

| Option | Leaves out |
| --- | --- |
| `ZMUX` | Background sessions that outlive Zetta |
| `SESSION_PERSISTENCE` | Saving sessions to disk |
| `ZOSH`, or `ZOSH_CLIENT` / `ZOSH_SERVER` | Remote shells with `zosh` |
| `WORKTREE` | `zwt` |
| `ZPAGER` | The Git diff pager |
| `SERIAL` | The serial console |
| `HTTP` | The HTTP server |
| `TFTP`, or `TFTP_SERVER` / `TFTP_CLIENT` | TFTP |
| `NOTIFY` | Desktop notifications |
| `CLIPBOARD` | `zcopy` and `zpaste` |
| `SYNTAX_HIGHLIGHTING` | Colours in the built-in `vi` |
| `SELF_UPDATE` | `zetta update` and the update check |

`X11=1` adds X11 support on Linux, which is Wayland only by default. Releases are
built with it.

For a locked-down build with no serial, network tools or notifications:

```sh
make build RELEASE=1 SERIAL=0 HTTP=0 TFTP=0 NOTIFY=0
```

## Tools without the application

For servers and other machines without a screen:

```sh
make install-tools RELEASE=1 TOOLS_BINDIR=$HOME/bin
make install-tools RELEASE=1 TOOLS_BINDIR=$HOME/bin TOOLS="zmux zosh-server"
```

By default that installs `zmux`, `zosh`, `zosh-server`, `zcopy`, `zpaste`, `ztftp`,
`zhttp` and `zpager`. `zwt` and `zntfy` are also available.

## Linux

If you'd rather not use `scripts/init`, on Debian and Ubuntu you need a C/C++
compiler, `make`, `pkg-config` and:

```sh
sudo apt install libfontconfig-dev libxkbcommon-dev libxkbcommon-x11-dev libasound2-dev
```

**WSL.** Install system-wide (`PREFIX=/usr`), because Windows only finds menu
entries there. If the taskbar icon is wrong after an upgrade, close Zetta and run
`wsl --shutdown` from Windows.

**TFTP on port 69** needs permission. `zetta tftp setcap` grants it, and has to be
run again after each install; `SETCAP=1` makes `make install` do it. A system-wide
install does it anyway.

**Packaging.** `DESTDIR` stages an install. It doesn't grant that permission or
refresh desktop caches, so the package has to.

## macOS

You need the full Xcode, not only its command-line tools, and CMake:

```sh
sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -license
xcodebuild -downloadComponent MetalToolchain
brew install cmake
```

Install Rust with [rustup](https://rustup.rs) rather than Homebrew.

Zetta needs a GPU that supports Metal. In a virtual machine without one, the
command-line tools work but the window doesn't open.

## Windows

You need Git, GNU Make, and Visual Studio 2022 or its Build Tools with **Desktop
development with C++**. Run `make` from PowerShell; it finds the compiler itself.

The first build downloads Microsoft's ConPTY package, so it needs a network
connection.

If a build complains about missing Linux targets, which `wslx` needs:

```sh
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
```

If installing reports `invalid host token`, the running `zmux` couldn't be
replaced. Finish what's in your sessions, run `zmux stop --force`, and install
again.

## Checking your changes

```sh
cargo check             # quickest feedback
make test               # everything
make lint
make check-platforms    # compile for the other systems, where possible
```

GitHub runs the tests and lint on Linux, macOS and Windows for every push to
`main` and every pull request, unless only guides changed.

Tests run at low priority so your computer stays usable. `TEST_CRATE_JOBS`,
`TEST_BUILD_JOBS` and `TEST_THREADS` change how much they use.

To check Windows code from Linux, install `mingw-w64`, `curl` and `unzip`, run
`rustup target add x86_64-pc-windows-gnu`, then `make check-windows`. On Windows,
`make validate-windows` runs the main checks in one go.

[AGENTS.md](../AGENTS.md) has the project's rules, and
[Architecture](ARCHITECTURE.md) shows where code belongs.

## More detail

[Building and installing, in depth](internals/installation.md) covers startup
files, desktop entries, default-terminal settings and how Windows replaces
programs that are running.
