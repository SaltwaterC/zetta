# Zetta

A fast terminal emulator for Linux, macOS and Windows, with tabs, panes and
sessions that keep running after you close the window. It is written in Rust and
draws with [Zed](https://zed.dev)'s GPU renderer.

## What you get

- **Tabs and panes** you can split, move, resize, minimize and label, with
  reusable layouts and input broadcasting.
- **Sessions that outlive the window.** Detach a tab and pick it up later, share
  it between windows, or attach to it from another machine.
- **Remote shells that survive bad networks.** The bundled `zosh` roams like
  Mosh, and keeps the scrollback Mosh loses.
- **Projects**, each with its own theme, profiles, layout and commands, and a
  sidebar that groups tabs by project and Git worktree.
- **Your shells, found for you**, including Homebrew, WSL, MSYS2 and Cygwin.
- **Tools for the job:** a side-by-side Git diff pager, a serial console, HTTP
  and TFTP servers, desktop notifications, and a small `vi`.

## Install

Get a package from the [releases page](https://github.com/SaltwaterC/zetta/releases).
Releases are currently betas.

| System | Package |
| --- | --- |
| Debian 12, Ubuntu 22.04 or newer (x86-64) | `.deb`: `sudo apt install ./zetta-*.deb` |
| Other Linux (x86-64, glibc 2.35 or newer) | `install.sh`: `sh install.sh`, no root needed |
| macOS (Apple Silicon) | `.dmg`: drag Zetta to Applications |
| Windows 10 1809 or newer (x64) | `-setup.exe`, no administrator needed |

macOS and Windows warn the first time you open Zetta, because it isn't signed
with an Apple or Windows certificate.
[Installing Zetta](docs/installation.md) says how to allow it.

Later, `zetta update` installs the newest version.

## First steps

| Press | To |
| --- | --- |
| `Ctrl-Shift-T` | Open a tab |
| `Ctrl-Shift-E` / `Ctrl-Shift-O` | Split right / down |
| `Alt-Arrow` (`Cmd-Arrow` on macOS) | Move between panes |
| `Ctrl-Shift-D` / `Ctrl-Shift-A` | Detach a tab / bring it back |
| `Ctrl-Shift-P` | Find any command |
| `Ctrl-,` | Open settings |

Then run `zetta init` once, to get completion and shell shortcuts.

## Documentation

**Using Zetta**

- [Tabs, panes and search](docs/usage.md)
- [Keyboard shortcuts](docs/shortcuts.md)
- [Background and shared sessions](docs/background-sessions.md)
- [Remote work](docs/remote.md): `zosh`, remote sessions, WSL
- [Git worktrees](docs/worktrees.md)
- [Controlling Zetta from the command line](docs/command-line.md)
- [Bundled tools](docs/tools.md): diff pager, serial, HTTP, TFTP, notifications,
  clipboard

**Setting it up**

- [Installing and updating](docs/installation.md)
- [Configuration](docs/configuration.md): profiles, themes, keys, all settings
- [Projects](docs/projects.md)
- [Pane layouts](docs/pane-templates.md)
- [Shell integration](docs/shell-integration.md)

**Working on Zetta**

- [Building from source](docs/building.md)
- [Architecture](docs/ARCHITECTURE.md) and [internals](docs/internals/README.md)
- [Performance](docs/performance.md) and
  [terminal conformance](docs/terminal-conformance.md)
- [Versions](docs/versioning.md) and [releasing](docs/releasing.md)

## Security

- **The HTTP and TFTP servers are open to your network.** They have no password
  or encryption, by design: they hand files to other devices. Check
  [which directory you are serving](docs/tools.md#http-server).
- **A protected session is only as safe as your user account's memory.** On
  Linux, check that `kernel.yama.ptrace_scope` is 1 or higher. On Windows, other
  programs running as you can get around the protection.
  [Session security](docs/internals/session-security.md) has the details.

## License

GPL-3.0-or-later, with parts under Apache-2.0 where marked, matching Zed:
[LICENSE-GPL](LICENSE-GPL), [LICENSE-APACHE](LICENSE-APACHE).

Copyright 2026 Ștefan Rusu. Portions derived from Zed are copyright 2022–2025
Zed Industries, Inc. Zetta is independent of Zed Industries. The Bash and Zsh
icons are those projects' logos;
[their licenses and credits](assets/icons/profile/README.md) are listed
separately.
