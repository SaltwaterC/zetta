# Building and installing, in depth

What `make install` changes on each system. For the steps, see
[Building from source](../building.md).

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

## Linux desktop integration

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

## Installing through sudo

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

## Windows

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
  distribution (see [SSH agents inside WSL](../remote.md#your-ssh-agent-in-wsl));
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

On Windows, installs retain locked executable and runtime backups while older
windows or background sessions still use them. Opening a new window does not
stop those sessions. Later installs remove the backups once they are released;
`zmux --upgrade` preserves sessions and can leave their console runtime in use.
New Windows shells accept `Ctrl-C` even when the process that launched Zetta
had disabled console interrupts.
PowerShell integration also restores Ctrl-C at new command prompts if an earlier
program left console interrupts disabled, while preserving PSReadLine's raw input
during command editing.
