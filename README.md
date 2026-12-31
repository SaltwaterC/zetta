# Zetta

Zetta is a standalone, cross-platform terminal emulator built with Rust,
GPUI, and Zed's terminal engine (alacritty_terminal). It combines a
GPU-rendered terminal with the tabs, panes, profiles, and configurable
shortcuts expected from a complete terminal application.

Zetta currently supports Linux, Windows, and macOS. All platforms are targets
for active development.

Windows code can also be checked from Linux/WSL2 with `make check-windows`;
see the [cross-check prerequisites](docs/installation.md#windows).

HTTP builds ship standalone `zhttp server`. `zetta http` forwards to the sibling
executable, and the **Start HTTP Server** action still opens a server log pane.

TFTP builds ship standalone `ztftp` client and server commands. `zetta tftp`
forwards to the sibling executable, and the **Start TFTP Server** action still
opens a server log pane.

Git builds also ship `zpager`, a pager for Git output that shows diffs side by
side and everything else Git pages (`blame`, `log`, `grep`, word and combined
diffs) full width in Git's own colours. Like `less -F`, it prints output that
fits on one screen directly, and opens its scrollable view while Git is still
writing anything longer. Zetta's shell integration sets `GIT_PAGER=zpager` in
integrated shells; select it for one command elsewhere with
`GIT_PAGER=zpager git --paginate diff`, or pipe diff output to it. Set `ZPAGER_COLUMNS` or pass `zpager -c N` to choose
the minimum terminal width per side before the view stacks old and new lines.
The panes expand to use available width; set `ZPAGER_WIDTH` or pass `-w N` to
cap each pane's displayed width.

Clipboard builds also ship standalone `zcopy` and `zpaste` commands. `zetta copy` and `zetta paste` forward to these sibling executables.
In an interactive SSH or zosh pane, the helpers use the clipboard of the
displaying Zetta window. Remote paste needs **Allow Remote Clipboard Paste**
enabled in that tab's menu; it is off by default. **Allow Remote Clipboard
Copy**, on by default, can be turned off there to stop a tab's panes writing
the clipboard, through `zcopy` or OSC 52.
Applications that manage their own selections can also copy through OSC 52
in local PTY, shared SSH, and Zosh panes. Zosh copying requires the updated
bundled client and `zosh-server` on the remote host.
Panes created through the remote picker inherit the actual SSH login's
`SSH_CONNECTION`, including when their daemon was started locally. This lets
applications such as Codex forward copies to the viewing window even when the
remote machine has a working native clipboard. Existing processes keep the
environment they started with; create a new remote pane to apply this context.

## Highlights

- Tabs with renameable titles, selectable icons, session-only pinned tabs, and tab reordering, recursive pane splits and
  pane rotation, pane templates, pane minimization, input broadcasting, and
  modal keyboard or mouse pane resizing and moving
- Automatically detected shells, including Homebrew-installed shells on
  macOS and Linux, plus first-class WSL/MSYS2/Cygwin profiles with working
  directory tracking
- Image paste into Windows WSL profiles stages a PNG inside the selected
  distribution and pastes its Linux path for applications such as Codex
- `wslx.exe`, a drop-in `wsl.exe` that carries a Windows pane's SSH agent —
  including one Zosh forwarded — into the WSL2 distribution it starts
- Detachable background sessions, held by the `zmux` multiplexer so they
  outlive Zetta itself,
  with retained diagnostics for unexpected terminal exits
- A no-`zmux` build mode that keeps background sessions local to the owning
  Zetta process and removes the multiplexer-only CLI surface
- Shareable tabs: offer a tab that is still on screen and join it from another
  Zetta window, with both driving the same panes; Windows shared output and
  input now wake the daemon through readiness notifications instead of a 20 ms tick
- Remote shared sessions over OpenSSH: `zetta mux attach HOST SESSION_ID`, with
  SSH-config target completion and stream-only remote panes
- Optional compact mode moves tabs into the title bar, keeps Menu, Profile,
  Broadcast, and Silent available, and preserves responsive tab sizing
- Open paths or the complete pane scrollback in `$EDITOR`, with built-in vi as
  the fallback
- Ctrl-click file paths across terminal wraps and indented continuation rows
  drawn by applications such as Codex. Application-drawn wraps are inferred
  when matching text styles reach the right edge with at most two blank columns.
  Names with spaces in them are clickable from any fragment: the link widens to
  the longest space-joined reading that exists on disk. In a WSL pane, paths are
  looked up and revealed through `\\wsl.localhost\<distribution>`.
- Native command, path, and SSH-alias completion in a multi-command prompt
- Stacked command panes that retain each command's PTY, output, and exit status
- Typed settings and keymap editor, system-aware light/dark per-profile themes
  and icons, and
  installable Zed themes
- Registered projects with repository-local themes, environment, profiles,
  pane templates, initial layouts, package-style shell commands, live
  command-palette scoping, and a
  command-palette entry that opens each registered project
- Serial consoles plus built-in HTTP and TFTP tools, usable from panes or the
  CLI
- `zpager`, an interactive pager for Git diff output
- Git worktree workflow with the standalone `zwt` command (also available as
  `zetta wt`), status, and conflict-resolution helpers; shell integration adds
  the `zwt` directory wrapper
- A project sidebar (`Ctrl-Shift-Z`) that groups tabs into Main, tab groups
  you name, each registered project, and each project's worktrees. From it you can create,
  sync, integrate and discard worktrees without `zwt`. See
  [Using Zetta](docs/usage.md#project-sidebar-and-tab-groups).
  Move existing tabs between groups from their context menu or the command palette.
  Reattached tabs return to a project or worktree group only when every pane's
  directory belongs to it; subdirectories count, and mixed directories stay in Main.
  Opening or restoring into a project or worktree automatically opens the sidebar.
- In-memory tab attention badges from `zetta attention`, with optional
  cross-platform desktop notifications that click back to the issuing visible
  tab
- Transient process-wide and tab-scoped Silent modes that suppress terminal
  bells and notification sounds while preserving notification content,
  actions, and attention badges; process-wide silence also follows system Do
  Not Disturb when available
- A small syntax-highlighted built-in [vi editor](https://github.com/SaltwaterC/busy-v),
  available as `zetta vi`, unconditionally as `zvi`, and conditionally as `vi`
  through shell integration;
  see the [supported grammars](docs/usage.md#built-in-vi-syntax-highlighting)

## Quick start

On Windows, installs retain locked executable and runtime backups while older
windows or background sessions still use them. Opening a new window does not
stop those sessions. Later installs remove the backups once they are released;
`zmux --upgrade` preserves sessions and can leave their console runtime in use.
New Windows shells accept `Ctrl-C` even when the process that launched Zetta
had disabled console interrupts.
PowerShell integration also restores Ctrl-C at new command prompts if an earlier
program left console interrupts disabled, while preserving PSReadLine's raw input
during command editing.

The build also produces `zosh`, Zetta's standalone cross-platform client,
and the bundled Rust `zosh-server`. Run either zosh USER@HOST or zetta mosh
USER@HOST for interactive remote shells; zetta mosh is a transparent proxy to
zosh. The launcher prefers `zosh-server` through SSH, falls back to the stock
`mosh-server` when it is unavailable, and uses plain SSH only when neither
remote server is clearly usable.

If the local machine rejects Zosh's UDP sends before the server first replies,
Zosh reports the destination and original socket error. Established sessions
keep retrying through temporary network failures so roaming still works.

The packaged macOS multiplexer runs through `Zetta.app` with its own application
responsibility, so surviving terminals retain Zetta's Local Network identity
after the GUI exits or is updated. Standalone remote installations still run
the small `zmux` executable.

If the session multiplexer cannot start, new local terminals start directly in
Zetta with a notice. They remain usable, but close when Zetta exits and cannot
be shared. Later terminal launches retry the multiplexer. Reconnecting existing
sessions and restoring disk sessions still require it.

The Windows client follows the remote shell's application cursor mode for
arrows, Home, and End, including Zsh/Prezto history substring search bindings.

`zosh --forward-agent USER@HOST` forwards the selected local SSH agent through
the bundled server. On Windows the client can use the OpenSSH service pipe even
when `SSH_AUTH_SOCK` is unset, and a Windows host can run `zosh-server.exe`
through either cmd or PowerShell as its SSH default shell. On Windows, Zosh
starts the configured OpenSSH `DefaultShell` for interactive sessions.

A remote zmux session can carry its panes the same way. Its control traffic —
listing, attaching, spawning panes, layout and exit reports — is framed JSON
and stays on SSH, but each attached pane is a terminal, so choosing Zosh in the
remote-session picker (or `zmux attach HOST ID --protocol zosh`) gives every
pane a Mosh link of its own and the roaming and keep-alive that come with it.
Zetta falls back to the SSH byte stream when a pane's Mosh link cannot be
brought up, and marks that pane with an **SSH** chip whose tooltip says why. Native background sessions on this machine are local and
need no transport at all.

If an established Zosh pane connection fails, its terminal shows the connection
error after the last received output. Abnormal pane process exits are recorded
in `daemon.log` in the server's Zetta session directory, with the session, pane,
process ID and raw exit status. Set `ZMUX_LOG=info` before starting the daemon
to record clean process exits as well.

Without Zosh agent forwarding, each remote host costs one SSH login, however
many panes and requests follow.
On Linux and macOS, Zetta keeps a private OpenSSH control connection to the
host and runs everything else — the endpoint query, the socket forward, Zosh
pane startup — as sessions on it. Zosh agent forwarding requires a separate
SSH login per pane to capture its forwarding credentials; an agent such as
1Password may need to authorize that login even when the existing connection
works. A failed login leaves the pane on SSH and explains the authentication
failure. Windows OpenSSH can neither share a
connection nor forward a local Unix socket, so there Zetta runs one remote
`zmux proxy-mux` through the system SSH client and carries every connection
over it; install a `zmux` build with that command on the remote host before
connecting from Windows. A Windows *host* refuses socket forwarding too, so
every client reaches one through the same bridge — from Linux and macOS as a
session on the control connection — and is sent PowerShell rather than POSIX
shell commands; its Zosh panes run `zosh-server.exe` and relay through the
Windows console. Each shell there is given its own agent pipe, which the
daemon relays to the agent a Zosh pane forwarded, or to the host's own agent
when none is attached. Forwarding over a native SSH pane is not linked there
yet. SSH host aliases, authentication, and the optional agent-forwarding setting still use OpenSSH.
Remote connections start the deployed `zmux` daemon automatically when none is
reachable, including when loading the picker or attaching from the CLI. A
stale endpoint left by a crashed daemon does not prevent startup.

New panes in a remote session inherit the source pane's working directory.
On Windows, interactive PowerShell panes synchronize that directory at each
prompt, including Windows PowerShell 5.1 without profile integration.

Shared panes carried over SSH use the daemon's common terminal grid. Maximizing
a pane can leave spare space until every viewer has room for a larger grid.
During resizing, a smaller pane clips the existing grid until the daemon
announces the new size, keeping TUI cursor movements consistent across viewers.

Pass `-k`/`--keep-alive` when a link's WiFi power management stalls an idle
session: it holds the connection to a packet in each direction every 500 ms
(`--keep-alive=MS` to choose another interval) instead of Mosh's three-second
heartbeat, and costs nothing while the session is busy. It works against an
unmodified `mosh-server`, which answers each keep-alive within 100 ms; with the
bundled server the remote side also holds up its own half on the same interval,
which is what is needed when the machine with unreliable power management is the
remote one. [The protocol note](crates/zosh/PROTOCOL.md) covers the wire format
and how to prove it is working on a real link.
The Zosh client and bundled Rust server support repeated-character (REP)
updates, including repeated spaces used to align full-screen applications.

Local panes reflow normal-screen text when splitting, resizing, maximizing, or
restoring panes, including Windows PowerShell panes. As with window resizing,
large scrollback buffers reflow on a background worker while the visible grid
continues drawing and accepting output. Text beyond a narrower pane's right edge
is wrapped and retained rather than discarded. History remains scrollable during
reflow; the requested viewport wraps immediately while the worker streams the
remaining compact history. Shell cursor and screen queries use the live screen
without waiting for scrollback.
Search reads compact reflowed history directly and counts older matches without
building highlight coordinates after the navigation limit is reached.
Search-field edits display immediately while history reflow and matching continue
in the background.
In narrow panes, the match counter wraps below the search query to keep the input
visible.
Pane and tab searches can search, navigate, and copy the retained history while
background reflow is still running. Results refresh against the completed layout
when it is published.
Both scopes use the same search session backend; output or layout changes refresh
only the affected terminal's results.

The bundled server reflows normal-screen text when a window or remote-session
pane becomes narrower, and carries rows displaced by a smaller pane into local
scrollback. This applies to plain Zosh and Zosh session panes on every host
platform. Update both the local client and the remote `zosh-server` for this
resize behavior; a client update alone cannot recover cells an older server
discarded. Alternate-screen applications keep their fixed-grid resize behavior.

Output that scrolls off the screen is kept, which Mosh alone cannot do. Mosh
synchronizes a screen, so anything that scrolled past between two of its
updates is in neither of them: `cat` a long file over stock Mosh and you are
left with its last screenful and nothing above it to scroll back to or copy
out of. With the bundled server, `zosh-server` keeps the rows that leave the
top of the screen and carries them to the client, which writes them into the
local terminal's history. A 100 000-line burst arrives complete; the same burst
over stock Mosh leaves 23 lines. It is on by default and needs no flag. What is
bounded is how much may be in flight — 1 MiB, `--scrollback=KIB` to change it
— and a client that falls behind slows the remote program down rather than
losing its output, the way an SSH session does. `--no-scrollback` turns it off.
An unmodified `mosh-server` never sends the rows and an unmodified
`mosh-client` never asks for them, so either pairing is an ordinary Mosh
session; [the protocol note](crates/zosh/PROTOCOL.md) specifies the wire
format and what each pairing does.

Zosh intentionally defaults to `--no-init`, unlike stock `mosh`: it keeps the
current terminal screen and its scrollback instead of entering an alternate
screen. Use `zosh --init USER@HOST` when the stock Mosh terminal behavior is
required. With the bundled Rust server or the
[upstream server patch](crates/zosh/server/README.md), Zosh honors a shell's
explicit clear-scrollback request (`CSI 3 J`) and redraws the current screen.
Existing shell widgets work unchanged, regardless of their bindings. This is
an extension to stock Mosh: the unmodified server discards the request, so
this feature requires a server carrying the extension on the remote host as
well as the updated local client.

## Install

Packages for Debian and Ubuntu (x86-64), macOS (Apple Silicon) and Windows (x64)
are on the [releases page](https://github.com/SaltwaterC/zetta/releases). On
Linux, `install.sh` installs a release for the current user, without root; see
[installing a release](docs/installation.md#installing-a-release). An
installation made from one updates itself with `zetta update`.

## Build from source

Initialize the Zed submodule, then run Zetta with the pinned Rust toolchain:

```sh
git submodule update --init
cargo run
```

On a new machine, `./scripts/init` (also the project's `zetta cmd init`)
installs the system packages, rustup with the pinned toolchain, and the
submodules for Linux, macOS or Windows; see
[bootstrapping a development machine](docs/installation.md#bootstrapping-a-development-machine).

Zetta's version is maintained only in `[package].version` in the root
`Cargo.toml`; rebuild after changing it. Fork crate versions are independent.
See [versioning](docs/versioning.md) for the application and compatibility markers.

Linux defaults to Wayland. Use `make build X11=1` to include the X11 backend
as well. Linux system dependencies and platform-specific build and desktop
installation instructions are in the [installation guide](docs/installation.md).
`make build` uses an incremental development build; use `RELEASE=1` for an
optimized release build.
Build the same profile and capability flags before a system install, for example
`make build RELEASE=1` followed by `sudo make install RELEASE=1`. The sudo
installer checks that every enabled executable exists before copying files.

`make test` runs at reduced CPU priority so interactive applications stay
responsive: BelowNormal on Windows and niceness 10 on Unix. The Windows Cargo
wrapper also applies BelowNormal to lint and build commands; the validation stop
hook starts Make and its shell processes at the same priority.
Tests default to two crate suites at once, four compiler jobs per Cargo process,
and eight test threads per suite. Override `TEST_CRATE_JOBS`, `TEST_BUILD_JOBS`,
or `TEST_THREADS` on the Make command line when needed.

On Windows, run several validation targets through one MSVC-initialized Make
process with `make validate-windows` to avoid repeating Visual Studio
environment setup for every Cargo command.

Run imported terminal conformance checks with `make test-shitty`. This builds a
headless adapter against Zetta's terminal engine and runs shell-relevant tests
and recorded Bash, Zsh, and Vim sessions from the `shitty` submodule. Failures
remain visible; unsupported harness operations are reported as skips. See the
[conformance runner guide](docs/terminal-conformance.md) for selecting tests,
JSON reports, and coverage limits.

Run the terminal's opt-in long-line scrolling benchmark with `make test-scroll`.
It uses an optimized build and the same reduced priority and resource limits.
The default suite retains a short scrolling regression and tests shell exit
policy without repeatedly starting native shells. The standalone `zmux` test
profile optimizes cryptographic dependencies while retaining production costs.
Its pre-test daemon build uses that same profile and `test-support` feature set
to reuse the binaries built by `cargo test`.

The default build also produces the standalone `zwt` Git worktree command. Set
`WORKTREE=0` on `make build` and `make install` to omit the in-process
`zetta wt` route and the root-produced `zwt` binary. Set `ZOSH=0` to omit the
bundled Zosh client and server executables and the `zetta mosh` route. Set
`ZOSH_CLIENT=0` or `ZOSH_SERVER=0` to omit either component independently.

The default build also produces `zpager`. Set `ZPAGER=0` on `make build` and
`make install` to omit the binary and its shell completion entries.

Headless hosts (a Raspberry Pi, say) can build and install only the
command-line tools, without compiling the GUI: `make install-tools RELEASE=1
TOOLS_BINDIR=$HOME/bin`. `TOOLS` selects the subset from `zmux`, `zosh`,
`zosh-server`, `zcopy`, `zpaste`, `ztftp`, `zhttp`, `zpager`, `zwt` and `zntfy`
(default: all except `zwt` and `zntfy`; Windows also gets `zmux-pty` with `zmux`),
so `make build-tools TOOLS="zmux zosh"` builds two of them. `TOOLS_BINDIR`
defaults to `BINDIR`. They build into `target/tools`, and `zmux` there is the
standalone daemon from `crates/zmux`.

Corporate or otherwise restricted deployments can omit the serial console,
network tools, and desktop notification support at build time. For example, `make
build SERIAL=0 HTTP=0 TFTP=0 NOTIFY=0` produces a terminal-only build.
`TFTP_SERVER=0` and `TFTP_CLIENT=0` control the two TFTP components
independently. Set `SYNTAX_HIGHLIGHTING=0` to omit the optional bundled
Tree-sitter grammar set from the vi editor. The flags also accept `false`,
`no`, or `off`.

The tools are available directly when enabled: `zetta serial console --device
PATH`, `zetta http server`, `zetta tftp server`, and `zetta notify`. From a
Zetta terminal, `zetta attention [OPTIONS] [SUMMARY] [BODY]` marks the
originating tab with a badge; it works in badge-only builds, defaults to
`Attention required`, and adds a desktop notification when `--notify` is used.
The standalone `zntfy` command sends the same notifications from other terminal
emulators; a notifications-enabled `zetta notify` proxies to it.
Notifications issued from a Zetta terminal can be clicked to activate their
issuing window and visible tab; closed, dormant, or background-only tabs are
left alone. Plain `zetta notify` outside Zetta remains fire-and-forget.
Text after `--` is never read as an option, so `zetta notify -- "$message"` is
safe whatever the message begins with. Programs can also show notifications
themselves with kitty's OSC 99 escape sequence; see
[Using Zetta](docs/usage.md#notifications-from-programs).
On macOS, `zntfy` in a packaged Zetta app submits through the app's main
executable so notifications retain Zetta's icon and click-to-tab routing.
An unbundled development build uses the script host and cannot route clicks.
From a Zetta pane, `zetta tabicon ICON` sets a per-tab icon override on the
originating tab, even when another tab is active (`none` explicitly hides its
icon); `zetta tabicon --reset` (or `-r`) clears that override so the tab's
project's effective icon, or the configured
application default outside a project and in remote sessions, is used. The choice is kept with the
logical tab but is not written to user or project configuration.
Add `-q` or `--queue` to either tab icon change to return as soon as Zetta
accepts it into the application queue; by default the CLI waits for the change
to be applied.
`zetta theme pane THEME`
sets a session-scoped theme on the active pane, while `zetta theme tab THEME`
sets one for the whole tab. Pane themes take precedence over tab themes, and
`--reset` restores the next configured theme in the chain; remote sessions fall
back directly to the local application's theme. **Reset Pane Theme**
and **Reset Tab Theme** are also available from the command palette. These overrides
follow their pane or tab through backgrounding, reconnect, and encrypted disk
resume, but are cleared when the pane or tab closes or configuration reloads.
Running `ssh`, `zosh`, or `mosh` suspends the pane's local project theme until
the client exits, even when the remote shell has no Zetta integration. The tab
stays in its current sidebar group.
Local reconnect restores each pane's project context from its saved working
directory and loads the current project configuration before showing the terminal,
so a running TUI keeps its project theme before new shell metadata arrives.
Remote session paths are never matched against local registered projects.
`zetta overlay TEXT` non-persistently shows text over the active pane's
terminal content, with `--size`, `--opacity`, and `--color` options
(`--color` accepts the named presets `black`, `white`, `gray`, `red`,
`orange`, `yellow`, `green`, `cyan`, `blue`, `purple`, `magenta`, and `pink`,
as well as the existing hex formats; `zetta overlay --reset` clears it).
**Change Pane Theme** and **Set Pane Overlay** are also available from a pane's
right-click context menu; reset actions remain command-palette-only.
Shell integration completes the current serial-device, tab-icon, pane/tab-theme,
and command-pane label lists dynamically. See [Serial and network tools](docs/tools.md)
for flags and safety notes.

Shell integration loads completion code once on the first completion request.
Existing `zetta init SHELL` startup commands continue to work.
PowerShell checks optional shortcuts without importing unrelated modules.
`zetta init SHELL --completions` (`-c`) emits just the completion implementation.
The first request includes generation and evaluation, plus automatic `compinit`
for Zsh when needed. Later requests reuse the code and refresh dynamic catalogs.
See [shell integration](docs/shell-integration.md) for details.

Use `zetta --replace-pane --split NAME` or
`zetta --replace-pane --profile PROFILE` to replace the active pane in a
running process; the command falls back to the normal new-window launch when
no process accepts it. See [Using Zetta](docs/usage.md) for details.

Launch a command in the first tab with `zetta --command COMMAND [ARGUMENT ...]`
or `zetta -e COMMAND [ARGUMENT ...]`. The command option consumes the rest of
the command line literally, preserves the caller's working directory, and
opens a new tab in an existing Zetta process when one accepts the request.
Use `zetta --new-window` (or `zetta -w`) to always create a separate OS window;
plain `zetta` retains its activate-or-reopen behavior. The Linux desktop
entry's **New Window** action uses this explicit mode, while its normal launch
command retains ordinary activate-or-reopen behavior so Ubuntu Dock can recover
from a stale window association without creating an extra window.
Choose **Set as Default Terminal** from the application menu or command palette
to register Zetta as the preferred terminal for the current desktop. Linux
registers Zetta with `xdg-terminal-exec` and also updates the supported desktop's
legacy settings where available; macOS associates shell-script files and asks
before running one that is opened;
Windows uses its default-terminal delegation and does not require
administrator privileges.

Run an exact command in an existing or new pane with `zetta pane`:

```sh
zetta pane --direction right --label api -- npm run dev
zetta pane --direction right --label api --overlay API -- npm run dev
zetta pane --pane api -- make test
zetta pane --pane api --stack -- tail -f server.log
zetta pane --list
```

`--direction` creates a split relative to the active pane (`up`/`down` are
horizontal and `left`/`right` are vertical). Without it, the command targets
the active pane or the exact, case-sensitive label supplied by `--pane`;
`--stack` uses a task-backed PTY. Arguments after `--` are preserved as
individual argv values. This command requires an accepting Zetta process and
reports an error instead of opening a new window when none is available.
New split panes can show an overlay with `--overlay TEXT`; use
`--overlay-size`, `--overlay-opacity`, and `--overlay-color` to style it.

Wait for labeled base panes before running an external command from a Zetta
pane:

```sh
zetta pane wait api,db -- npm run integration
```

The child inherits the pane's standard streams, environment, and working
directory. Use `--allow-failure` when a known nonzero dependency is acceptable.
An idle dependency waits for its next command; its previous result is not
reused.

Manage persistent profiles without opening the settings UI with
`zetta profile list`, `zetta profile themes`, and the profile mutation
commands documented in the [configuration guide](docs/configuration.md).
Changes are validated before being saved and request a best-effort live reload
for a Zetta process using the same configuration file.

Live reloads run serially. Requests received during preparation are combined
into one follow-up; the running reload commits first so the window and daemon
stay consistent. The command waits for the actual reload result, including
slow preparation. If a window cannot apply it, that window keeps its previous
configuration and reports the error.

Register repository-local configuration with `zetta project add`, then place
project settings in `.zetta/config.json`. `zetta project open`, `list`, and
`remove` manage the separate project registry; removal preserves the repository
file. Native repositories with an unregistered `.zetta/config.json` are
detected asynchronously and offered in the UI. The Settings **Projects** tab
builds a project's configuration with typed controls, pane-template editor
included, and leaves anything set to *Inherit* out of the file. See
[Projects](docs/configuration.md#projects) for supported fields, WSL behavior,
registered commands, and the template/command trust boundary.

For WSL profiles, a shell-reported working directory takes precedence. Legacy
tracking files are observed in the background; new tabs, splits and commands
use the latest completed observation, falling back to the launch directory
until the first observation arrives.

Pasting into text overlays keeps subsequent typing in order while the clipboard
owner responds. Closing or replacing the field discards a pending paste. On
X11, replacing the selection owner during conversion cancels that paste.
Closing a tab or window during a session handover lets the transfer finish
asynchronously; the process stays alive until closing windows finish handing
off their sessions.

Project commands use the shell of the active profile and run in the existing
active pane:

```sh
zetta cmd --list
zetta cmd build -- --release
```

Command strings may contain shell syntax and command environments are scoped to
the invocation. Changes to the project's `commands` section loaded from disk
require approval through Zetta's **Review and trust** dialog. Commands changed
and saved through the Settings project editor are approved as part of Save. Other project
settings apply without this approval step. Approval covers command definitions,
not the contents of referenced scripts or executables.

Zetta-managed `wt/*` linked worktrees keep their already-registered main
repository as the project identity, but use the worktree's own
`.zetta/config.json` when it exists; otherwise they fall back to the main
project's file. No separate worktree registration or import offer is created,
and moving within the worktree keeps the same project context. Launching plain
`zetta` from such a worktree still starts the first terminal in the worktree's
current directory. Ordinary, detached, and unregistered worktrees keep the
normal discovery and trust flow.

Use `zwt new NAME`, `zwt done`, `zwt abort`, `zwt status`, `zwt sync [COMMIT]`, and
`zwt config` for the Git worktree workflow; the same operations are available as
`zetta wt ...` in a full Zetta build. The direct commands never change the caller's directory;
generated shell integration provides the `zwt new`, `zwt done`, and
`zwt abort` wrappers that enter the corresponding worktree, including paths with spaces
and nested names.
`zwt abort` discards the current managed worktree, its temporary branch, and metadata
without changing the recorded source branch; the source worktree may be dirty.
`zwt new` also recursively initializes source
submodules at their pinned commits, reusing initialized source checkouts as
local object references and falling back to configured submodule remotes when a
source checkout is unavailable. Failed initialization cleans up the partial
worktree, branch, and metadata. Repeatable `--copy PATH` (or `-c PATH`) options
copy relative files, directories, and symlinks from the source worktree into the
same locations in the new worktree. Copy-on-write cloning is used when supported,
with a regular-copy fallback; invalid, overlapping, or already-existing paths are
rejected. Failed initialization or copying cleans up the partial worktree, branch,
and metadata. See [Using Zetta](docs/usage.md#git-worktrees) for configuration
and safety details. Zetta detects linked worktrees from each pane's
interactive-shell directory, preserving nested names such as `feature/api`;
the active pane supplies the automatic title. A successful `new NAME` records
the originating tab's worktree title, and only a successful `done` or `abort`
clears that record. Terminal-side title requests remain available for ordinary tabs, but
are masked while a worktree title is active. A live detected worktree name can
replace the seed when the shell reports a different linked worktree. Manual
renames take precedence over the worktree title, and an empty manual rename
reveals it again.
The Git operations and `--path-only` output do not depend on Zetta being
available. `zwt status` also reports whether the current `HEAD` contains
submodules, lists detected nested submodule paths, and reports native
copy-on-write availability for the current worktree and resolved `wt.root`.
`zwt new` emits phase progress on stderr while preserving its normal and
`--path-only` stdout.
`zwt sync` rebases the current managed worktree onto the latest recorded source-branch
tip, or onto an intermediary commit selected from the inclusive range between the
current merge-base and that tip. It uses pinned commit IDs with Git's
`--autostash`; dirty edits in the current worktree are preserved when Git can reapply
the stash, while a dirty source worktree remains unchanged. A rebase conflict is
continued after resolving and staging files and rerunning `zwt sync`; a conflict while
Git reapplies the completed rebase's autostash must be resolved manually. An active
rebase can be continued with no target, or with the same target recorded by Git.
`zwt config` idempotently installs the global `pull.rebase`, `rebase.autoStash`,
`alias.up`, `rerere.enabled`, and `rerere.autoupdate` settings while preserving
unrelated configuration.

## Multi-command prompt

Press `Ctrl-Shift-M` and enter a command such as:

```sh
ssh {{dev,prod}}-{{eu,us}}.example.com
```

Zetta expands the Cartesian product, tiles the active pane, and runs one
command in each new pane. The prompt completes executables from `PATH`, paths
relative to the active pane, and SSH aliases from `~/.ssh/config`; use `Tab`
and `Shift-Tab` to cycle completions.

## Stacked command panes

Press `Alt-Shift-N` (or `Cmd-Shift-N` on macOS) to run one command in a
stacked entry inside the active pane. The command inherits that pane's
profile and current working directory. Its PTY remains available for
interactive input, including `Ctrl-C`, while compact rows above the selected
terminal show every other command and its running or completed status.

Use `Alt-Shift-[` / `Alt-Shift-]` (or the corresponding `Cmd` shortcuts on
macOS) to cycle through the host terminal and stacked commands. Linux also
accepts the normalized `Alt-{` / `Alt-}` events generated by shifted bracket
keys. Completed commands remain selectable with their output and numeric exit
code until the row's close control or the close shortcut is used. Opening
another command while one is selected adds it to the same host pane; the host
pane controls are hidden while stacking is enabled.

Press `Shift-F9` to send the next key to the focused terminal even when Zetta
normally binds it. A bottom-right indicator stays visible until that key is
pressed; `Escape` cancels. The shortcut can be changed in the keymap.

## Documentation

- [Installation](docs/installation.md): build requirements and platform
  integration
- [Using Zetta](docs/usage.md): tabs, panes, search, shortcuts, pane templates,
  and Git worktrees
- [Configuration](docs/configuration.md): settings, projects, profiles,
  keymaps, fonts, and themes
- [Background sessions](docs/background-sessions.md): detach, share, protect,
  inspect, reconnect, and attach remote sessions, and where their logs go
- [Compatibility versioning](docs/versioning.md): `zetta -v` reports executable, protocol, and
  persisted-format version markers
- [Shell integration](docs/shell-integration.md): command completion and the
  `zvi`/`zwt`/`ztftp`/`zntfy`/`vi` shortcuts
- [Serial and network tools](docs/tools.md): serial consoles, HTTP and TFTP
  servers, the TFTP client, and desktop notifications
- [Performance profiling](docs/performance.md): overlays, automated reports,
  stress workloads, and diagnostics
- [Windows console server](crates/console-server/README.md): the default
  Windows console backend, its measurements and compatibility

Use [`config.example.json`](config.example.json) and
[`keymap.example.json`](keymap.example.json) as starting points for local
customization.

When `sessions.persistence.identity` is unset, Zetta also tries an existing
`~/.ssh/id_ed25519` as the default age identity for protected session resume.

## Security notes

Two areas are worth knowing about before you rely on them.

The built-in HTTP and TFTP servers listen on `0.0.0.0` and have no
authentication or encryption, so every host that can route to the port can read
the served directory. That is deliberate — their purpose is handing files to
another device — but it means the GUI **Start HTTP server** and **Start TFTP
server** actions expose the active pane's working directory to the network in
one step. TFTP uploads are refused unless you pass `zetta tftp server
--writable`, and the GUI action is always read only. Writable uploads never
overwrite and refuse dot-prefixed names, but can still create ordinary files
anywhere under the root, so serve a dedicated directory. The HTTP server
refuses dot-prefixed names such as `.git` and `.env` unless you pass
`--serve-dotfiles`, answers only requests whose `Host` names this machine (add
names with `--allow-host`, or disable the check with `--allow-any-host`), and
disconnects clients that send a request or read a response too slowly.
Restrict access with a firewall on untrusted networks; see
[Serial and network tools](docs/tools.md#http-server).

Background-session protection stores a salted Argon2id verifier in memory while
the session is live. Disk-retained sessions keep that verifier, their commands,
titles, and directories only inside age-encrypted records; the cleartext
catalog contains no protected session details. Protected sessions remain
unreachable over the process control socket — the endpoint token cannot
reattach one, modify one, or confirm one exists.

It rests on one assumption: that other processes running as your user cannot
read Zetta's memory. On Linux that means `kernel.yama.ptrace_scope` must be `1`
or higher, since a detached session's terminals are PTYs whose file descriptors
belong to the Zetta process. Verify this before relying on protection for a
session running a privileged shell. See
[Background sessions](docs/background-sessions.md#the-prerequisite-process-memory-must-be-protected).

## Design philosophy

Zetta favors useful conventions and a consistent experience across platforms,
while retaining configuration where users' established terminal muscle memory
differs. It aims to work out of the box, even when that means bundling assets
such as the MesloLGS NF font family.

The project's terminal-view fork retains Zed's GPU renderer and terminal
interaction without bringing along the rest of the editor.

The name combines Zeta and tty—though it also happens to describe the size of
some Rust binaries.

## Licensing

Zetta source code is licensed primarily under GPL-3.0-or-later, with
Apache-2.0 components where marked, matching Zed's licensing model:

- [GNU General Public License v3.0](LICENSE-GPL)
- [Apache License 2.0](LICENSE-APACHE)

Copyright 2026 Ștefan Rusu. Portions derived from Zed are copyright
2022–2025 Zed Industries, Inc.

The bundled Bash and Zsh profile icons are the projects' official logos,
distributed under the Free Art License 1.3 and CC BY-SA 4.0 respectively; see
[`assets/icons/profile/README.md`](assets/icons/profile/README.md) for
attribution and why Fish keeps original artwork.

Zetta is an independent project and is not affiliated with Zed Industries,
Inc.

### Matching benchmark geometry

Use `zetta --geometry 80x24 --cell-size 14x28 -e COMMAND [ARGS...]` to
match a benchmark's grid and physical cell dimensions. `-g` and `-C` are the
short forms. Cell width and height are positive integers in **backing pixels**:
on a Retina display at scale 2, `14x28` gives a `7x14` logical-point cell;
on Linux and Windows the current window scale is applied in the same way.
The override lasts for this process, opens its own window, and does not change
saved configuration. The selected font is sized to fit the explicit cell.

Tools can verify the grid with CSI 18 t, the backing-pixel cell dimensions
with CSI 16 t (reply CSI 6;HEIGHT;WIDTH t), and the grid's backing-pixel area
with CSI 14 t (reply CSI 4;HEIGHT;WIDTH t). These reports exclude pane chrome
and the terminal gutter. Prefer these replies over PTY pixel metadata for
cross-platform comparisons: Windows consoles only expose the row/column grid.
Keep benchmark windows visible throughout each run.
