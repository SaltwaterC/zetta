# Configuring Zetta

Use [`config.example.json`](../config.example.json) and
[`keymap.example.json`](../keymap.example.json) as starting points. A repository
can use [`project.config.example.json`](../project.config.example.json) as a
starting point for `.zetta/config.json`. These examples are not loaded
automatically.

## File locations and reloads

Zetta loads configuration from:

- Linux and macOS: `~/.config/zetta/config.json`
- Windows: `%APPDATA%\Zetta\config.json`

The keymap is `keymap.json` in the same platform-specific directory. Use
`--config PATH` and `--keymap PATH` to override these locations.

## Projects

A Zetta project is a registered directory with a `.zetta/config.json` file.
The registry is kept separately in `projects.json` beside Zetta's normal
configuration (`~/.config/zetta/projects.json` on Linux and macOS, or
`%APPDATA%\Zetta\projects.json` on Windows). Manage it from the **Projects**
tab in Settings or from the CLI:

```sh
zetta project add [PATH]
zetta project list
zetta project open [PATH]
zetta project remove [PATH]
```

`project add` creates `{}` at `.zetta/config.json` when the file is absent,
validates it, and records the canonical root. With no path it uses the nearest
native Git repository root, falling back to the current directory. `open` and
`remove` accept either a project root or a path inside one; `remove` never
deletes the repository's configuration. Plain `zetta` launched inside a
registered project opens that project, and `project open` opens a new active
tab in an existing Zetta process when possible. The deepest registered
ancestor wins for nested projects.

Zetta-managed `wt/*` linked worktrees remain aliases for their registered main
repository for project identity, but Zetta loads the worktree's own
`.zetta/config.json` when it exists and falls back to the main project's file
when it does not. The worktree is not offered as a second project import, and
launching plain `zetta` or using `project open` from inside it starts there.
This association requires the main repository to be registered already;
ordinary, detached, and unregistered worktrees retain normal directory
matching and import offers.

Project configuration is an overlay on the normal configuration and supports
these deliberately scoped fields:

- `theme` (light appearance), `dark_theme` (dark appearance), `default_profile`,
  `profiles`, and `default_tab_icon`
- `working_directory`, as an existing project-relative directory that cannot
  escape the project root, defaulting to the project root itself
- `env`, an object of string environment variables; reserved `ZETTA_*` names
  cannot be replaced
- `commands`, an object of named project commands. A command can be a shell
  string (`"build": "cargo build"`) or an object with `command` and an
  optional `env` object; command-specific environment values override the
  project's `env` only for that invocation
- `inactive_pane_opacity`
- `pane_split_templates`
- `initial_split`, naming a built-in or project-defined pane template

A tab opened for a project starts in that project's working directory,
regardless of `working_directory_scope`: opening a project is a move into it,
not a continuation of wherever the session happened to be. This covers `zetta`
launched inside a project, `project open`, **Open** in the Settings
**Projects** tab, and the command palette's `Zetta: Open Project: NAME (PATH)`
entry, which the palette lists for every registered project.

The active pane's current directory selects its project. The active tab then
controls the window theme. Moving outside the project immediately restores the
normal configuration and removes project-only templates from the command
palette; moving back restores them. Project environment values are inherited
by spawned terminals, with template and individual-pane values taking
precedence. `initial_split` replaces the active pane subtree once when a tab
first enters the project. An explicit `zetta --split NAME` takes precedence at
startup.

Zetta detects `.zetta/config.json` at native Git repository roots in a
background task and offers to register the project. This discovery does not
block startup or terminal input. WSL directories are not scanned; register a
WSL project explicitly and its reported UNC path is matched lexically.

Registration records a project location. Approval applies only to the project's
`commands` section, including each command's own `env`. When commands loaded
from disk do not match the approved version, Zetta shows a **Review and trust**
banner and withholds those commands. The review dialog displays the file and
command definitions being approved. **Trust commands** permits that
version; **Continue without** leaves those commands disabled and keeps the
banner available for later review. Tab chooses an action, Enter activates it,
and Escape continues without approval. The default keyboard choice is
**Continue without**.

Changing commands through the Settings **Projects** configuration builder
approves the submitted command definitions as part of Save. It does not
require a second confirmation. The fingerprint comes from the submitted form,
so another process replacing the file during the save cannot acquire approval
for its replacement commands. Changes made through an external editor, Git,
or other filesystem writes require renewed approval when loaded. Saving an
unrelated field in the builder does not approve unchanged commands imported
from disk.

A SHA-256 fingerprint of `commands` is stored locally in the project registry
for each canonical configuration root and owning registration. JSON whitespace
and object key order do not affect it. Changes to profiles, project-wide `env`,
working directories, pane templates, `initial_split`, or appearance do not
require command approval and continue to apply while commands await approval.
`zetta cmd` refuses an unapproved command section and explains how to approve
it in the GUI.

Existing registrations without fingerprints need approval before their commands
loaded from disk can be used. A worktree's own command definitions need their
own approval; falling back to the main repository's file uses that file's
approval. Removing a registration revokes its associated approvals.

Approval permits execution; it does not audit the commands or fingerprint the
contents of scripts or executables they reference. Trust only command
definitions you have reviewed.

The Settings **Projects** tab can add, open, edit, and unregister projects.
**Edit config** opens a typed builder for every supported field, including the
same pane-template editor as the **Templates** tab: the application's templates
appear there as read-only presets, and overriding one or adding a new one
applies only inside the project. Controls left as *Inherit* stay absent from the
file, so the project keeps following the application configuration. **Save
project** validates the result the way loading it would — including that
`working_directory` still exists inside the project — and replaces the file
atomically, so a rejected edit never damages a working configuration. **Open in
editor** is still available for hand-editing through Zetta's normal
`$EDITOR`/built-in vi flow.

Registered commands run in the existing active pane with the active profile's
shell. From a directory inside a registered project, use `zetta cmd --list` to
list its command names or `zetta cmd NAME -- ARGUMENT ...` to run one. The
command string is evaluated by the shell, so expansions such as `$PROJECT_ENV`
work as written; appended arguments are shell-quoted and command-specific
environment values are scoped to that invocation. Listing does not require a
running Zetta process, while running a command requires an active window and
pane and never opens a fallback one.

If configuration cannot be parsed, Zetta starts with safe defaults and shows
the error in the window. Correct the file and press `Ctrl-Cmd-R` on macOS or
`Ctrl-Alt-R` on Windows/Linux to reload configuration, keymaps, and user themes
without restarting. Existing sessions
and their scrollback are retained.

After a successful reload started from Zetta, a green `Configuration reloaded`
banner appears for three seconds. This also happens when saving configuration
from the Settings UI or installing and removing theme extensions. Failed
reloads continue to show the existing error banner, while reloads requested by
the CLI through process control remain silent.

## Settings editor

Press `Ctrl-,` or use the tab-bar settings button to open typed controls for
the active configuration and keymap files.

The Configuration page is grouped into **New tabs**, **Terminal**, **Window
and title bar**, **Background sessions**, **Remote sessions**, **Network
services** and **Profiles**. Rows appear only where the build and platform can
use them: the network ports need the `http-server` or `tftp-server` feature,
the remote-session rows need `zmux` (and the protocol and keep-alive rows
`zosh-client`), the disk-retention rows need `session-persistence`, and the
title-bar menus and Focus status rows are macOS-only. A setting that is not
offered still parses, and is kept when the file is saved.

Every switch reads as what it turns on: **Show pane size**, **Show title bar
labels** and the like are on when the thing is shown, even though the file's
keys are the `hide_…` ones.

Font size and scrollback accept typed values and press-and-hold steppers.
Scrollback also takes `Max`, and an empty font size follows the theme's buffer
size rather than pinning one. Inactive-pane opacity uses a percentage slider,
where 100% does not dim at all. Each profile argument is its own field, so an
argument can contain a comma or a space; **Add argument** adds one. New
profiles are created in their own modal, and key bindings are grouped by
context with action dropdowns.

All configuration dropdowns support fuzzy type-to-search. Open a dropdown and
type letters to filter its entries; matching is case-insensitive and supports
subsequences, so `ond` can find `One Dark`. The query stays visible above the
scrollable results, while the selected match is scrolled into view. Use
Backspace to revise the query, the arrow keys to move among matches, and
Enter or Space to select an entry. Escape or Tab closes the dropdown, and a
query with no matches leaves the current value unchanged. An entry named like
the dropdown's **Inherit**, **None** or **Automatic** option is still that
entry: the option is told apart by its place at the top of the list.

**Save** writes whatever has unsaved changes. On the Projects page with a
project's builder open it writes that project's `.zetta/config.json`;
otherwise it writes the configuration and the keymap, then applies them
without restarting, closes the dialog, and returns focus to the terminal. Both
files are checked before either is written, and each is replaced atomically,
so a failure leaves the old files in place; a symlinked file is written where
the link points. An invalid value is reported in the dialog, and when it is a
field on the Configuration page the dialog moves focus to that field. A
Configuration field is also checked as focus leaves it, and the reason shows
under the field until it is edited. Save is unavailable while there is nothing
to save.

Closing the dialog, pressing Escape, or leaving the project builder with
unsaved changes asks whether to keep editing or discard them, and offers to
save first where Save can do so. Removing a theme extension or a registered
project takes effect immediately, so it takes a second press of the button to
confirm. Custom `--config` and `--keymap` paths remain CLI-only settings.

The HTTP and TFTP server ports are typed settings backed by
`http_server_port` and `tftp_server_port` in `config.json`. They default to
8000 and 69 respectively and accept integers from 1 through 65535.

## Background-session retention

Background sessions are owned by the separate `zmux` daemon. Configure the
screen retained while a pane is detached or shared with:

```json
{
  "sessions": {
    "retention": "disk",
    "ring_bytes": 262144,
    "persistence": {
      "recipients": [
        "age1example...",
        "github:example-user"
      ],
      "identity": "~/.config/age/zetta-identity.txt",
      "auto_protect": false
    }
  }
}
```

`sessions.retention` accepts `"memory"` (the default), `"none"`, or `"disk"`.
`memory` keeps a bounded terminal grid and scrollback; `ring_bytes` is the
budget used to derive that bound and must be between 4096 and 67108864 bytes.
`none` keeps the processes alive but does not request or retain a detach
snapshot. `disk` keeps the same in-memory screen while detached and
additionally writes encrypted age v1 metadata and scrollback when
`persistence.recipients` is non-empty. Recipients may be native age X25519,
ML-KEM-768/X25519, SSH Ed25519, SSH RSA, or `github:USER`; post-quantum
recipients cannot be mixed with classical or SSH recipients. `identity` is
the client-side age identity for resuming a disk record; it is never sent to
the daemon. When this field is absent or blank, an existing
`~/.ssh/id_ed25519` is tried as the default age identity. With disk selected
and no recipients, no persistence files are written.

**Prefer a post-quantum recipient.** Everything else on that list is
classical: age X25519, SSH keys, and `github:USER`, which stands for that
account's SSH keys. Scrollback written to disk, and the session keys automatic
protection seals, can be copied today and decrypted once a large enough
quantum computer exists. An ML-KEM-768/X25519 recipient is a hybrid that holds
as long as either half does. Make one with `zetta mux keygen` (or `zmux
keygen`, the same command), and point `identity` at the file it writes:

```sh
zetta mux keygen --output ~/.config/zetta/age-identity.txt   # prints its age1pq1... recipient
```

It creates the file, and any missing directories above it, private to you
(mode `0600` on Unix; on Windows, readable by your account and SYSTEM only).
It refuses to replace an existing file, because records sealed to the old
identity could then no longer be read. The key itself is never printed; the
recipient is, and is also kept in a `# public key:` comment in the file. The
file is the one `age-keygen -pq` from age 1.3.0 or later writes, so either
tool's identity works with Zetta and with `age`, and `age-keygen -y FILE`
reads the recipient back out of either.

```json
"persistence": {
  "recipients": ["age1pq1..."],
  "identity": "~/.config/zetta/age-identity.txt"
}
```

Zetta warns when disk retention or `auto_protect` seals sessions to classical
recipients only: once, as a notice, when that configuration takes effect, and
for as long as it holds, under the recipients on the settings page. Recipients
nothing seals to — memory retention without `auto_protect` — are not warned
about.

When disk retention includes a `github:USER` recipient and GitHub is temporarily
unreachable, Zetta keeps the requested disk setting but configures the daemon
with the configured `ring_bytes` memory budget until the lookup succeeds. This
is a temporary durability tradeoff: new detached or shared sessions remain
daemon-owned and attachable from another Zetta process, but no new encrypted
disk records are written during the fallback. Existing persistence files are
left untouched. Zetta retries in the background after 5, 10, 20, 40, and then
60 seconds (repeating at most every 60 seconds), and switches back to disk
without restarting the daemon or terminating running shells. Encrypted disk
resume is unavailable while the setting is degraded. Invalid usernames,
malformed keys, invalid direct recipients, and non-retryable GitHub responses
remain configuration errors.

The setting is global to the daemon and is applied when a Zetta process
connects or reloads configuration; an already-running daemon does not need to
be restarted. Use `zmux list` to see opaque restorable records and
`zmux resume SESSION -i PATH` to decrypt one;
`-i/--identity` may be repeated. If no identity is configured, command-line
`zmux` commands also try `~/.ssh/id_ed25519` when that private SSH key exists;
an explicit `sessions.persistence.identity` takes precedence, while `-i` adds
another identity to try. `"persist"` is rejected with a migration
hint to `"disk"`.

If an SSH identity produces an `unknown cipher "aes256-gcm@openssh.com"` error
when it is passed to `age`, see [SSH identity cipher
compatibility](background-sessions.md#ssh-identity-cipher-compatibility).

### Protecting sessions with your key instead of a secret

`persistence.auto_protect` replaces the secret dialog with your age key pair.
Detaching, keeping, or sharing a tab then generates a 256-bit session key,
protects the session with it exactly as a typed secret would, and seals that key
to `persistence.recipients`. Reattaching opens the sealed key with the effective
`persistence.identity`, so no secret is asked for in either direction — in a
window, or from `zmux reconnect` and `zmux resume`. If the setting is absent or
blank, the default `~/.ssh/id_ed25519` identity is used when that file exists.

The session is still protected: attaching requires opening the sealed key, which
requires the private key. The multiplexer is unchanged by this — it stores the
same Argon2id verifier and never sees the identity.

It needs both a recipient and an effective identity, and the settings page only
offers the toggle once both are available, because either one missing would
create sessions that cannot be reattached. It applies under every
`sessions.retention` mode; only the recipients matter, not disk persistence.

**Lose the identity and automatically protected sessions cannot be reattached.**
There is no recovery path by design: the key exists only inside the envelope.
Keep a backup of the identity file, or add a second recipient you control.

Automatically protected sessions are listed as `Protected session` with no pane
details, the same as any other protected session, so the reconnect picker shows
less about them than it does for an unprotected detach.

The `--retention` option is a bootstrap option for an independently launched
`zmux --daemon`; it is not a live-state report. Zetta starts its daemon with
`--daemon` and applies the retention and persistence settings loaded from
`config.json` after the daemon is ready. The daemon's configured state, rather
than an old process command line, is authoritative.

## Remote session protocol

What carries a remote session's panes, and how hard its link is held open:

```json
{
  "sessions": {
    "remote": {
      "protocol": "zosh",
      "keep_alive_ms": 500,
      "forward_agent": false
    }
  }
}
```

`sessions.remote.protocol` accepts `"ssh"` (the default) or `"zosh"`. Finding,
attaching and administering a remote session is OpenSSH either way; `zosh`
gives each attached pane a Mosh link of its own, which survives roaming and
suspend. `keep_alive_ms` is how long such a link may go without sending before
it holds itself open, between 20 and 3000 milliseconds; `null` leaves it on
Mosh's own three-second heartbeat. `forward_agent` opts in to forwarding the
local SSH agent to remote panes; it uses Zosh's authenticated extension for
Zosh panes and native OpenSSH forwarding for SSH panes. It is off by default.
Remote processes that can open the forwarded socket can use the agent, as with
OpenSSH `ForwardAgent`.

These are defaults for the remote-session picker, which can change them before
connecting, and they are overridden by `zmux attach --protocol`,
`--keep-alive`, and `--forward-agent`. See
[Background sessions](background-sessions.md#carrying-panes-over-zosh) for what
moves onto the Mosh link and what stays on SSH.

The command-line equivalent is `zmux attach HOST ID --protocol zosh
--forward-agent`; use `--no-forward-agent` to override a configured default.
The Zosh launcher uses the same `--forward-agent`/`--no-forward-agent` flags.
Forwarding is best-effort: stock or old Mosh/Zosh peers keep the terminal
working and produce a warning, while plain SSH fallback uses native `ssh -A`.

## Git worktree root

The standalone `zwt` command and the compatible `zetta wt` commands use Git's
effective `wt.root` configuration; it is not a Zetta JSON setting. The
recommended repository-local configuration is:

```sh
git config --local wt.root ../project-worktrees
```

Relative values resolve from the repository's main worktree root. Absolute
values are used as written. If the setting is absent, Zetta defaults to the
sibling directory `<repository>-worktrees`. `zetta wt new` creates missing
parent directories and rejects existing destinations and symlink collisions;
`zetta wt status` reports the configured or default path without creating it,
along with current `HEAD` submodule paths and native CoW availability. A
missing root is checked through its nearest existing ancestor.

Run `zetta wt config` to install the global Git settings recommended for this
workflow: `pull.rebase=true`, `rebase.autoStash=true`,
`alias.up=pull --rebase --autostash`, `rerere.enabled=true`, and
`rerere.autoupdate=true`. The operation uses idempotent `--replace-all` writes,
preserves unrelated configuration, and can be run repeatedly.

## Profiles and working directories

Zetta detects common shells. On macOS and Linux, shells installed by Homebrew
are also detected as separate profiles (for example, `Bash (Homebrew)`), even
when the graphical application was not launched with Homebrew's `bin`
directory in its `PATH` or with `HOMEBREW_PREFIX` set. Besides
`HOMEBREW_PREFIX` and any `brew` on `PATH`, Zetta looks in `~/.brew` (and
`~/.linuxbrew` on Linux) and the default system prefix, so a dock-launched
Zetta lists the same shells as one started from a terminal. Use the exact resolved Homebrew name in configuration,
the settings editor, and CLI arguments; for example, configure Fish as
`Fish (Homebrew)`, not `Fish`:

```json
{
  "default_profile": "Fish (Homebrew)",
  "profiles": [
    { "name": "Fish (Homebrew)", "theme": "One Light", "dark_theme": "One Dark" }
  ]
}
```

On Windows this includes Windows PowerShell,
PowerShell 7, Command Prompt, MSYS2, Cygwin, and registered WSL distributions. The
MSYS2 Start Menu shortcut is used to find current custom installation paths;
legacy uninstall registration is also checked, with `C:\msys64` as a fallback.
Zetta launches `msys2_shell.cmd` in the MSYS environment so the normal MSYS2
initialization is retained. The launcher imports the Windows `PATH`, with
Zetta's installation directory placed first, so `zetta init` and other Zetta
commands are immediately available inside the profile. Bash and Zsh profiles
also report their current MSYS2 directory to Zetta, so new tabs, split panes,
multi-command panes, and local server actions inherit the directory after `cd`.

Cygwin is discovered from its per-user or machine-wide installation registry
entries (including 32-bit registry views), Cygwin paths found in `PATH`, and
the conventional `C:\cygwin64` and `C:\cygwin` roots. A custom installation
does not need to be on `PATH` when it is registered. The first root containing
`bin\cygwin1.dll` supplies the stable profiles `Cygwin`, `Cygwin: Zsh`,
`Cygwin: Fish`, and `Cygwin: Nushell`; a profile is omitted when its matching
`bin\*.exe` is not installed. These profiles launch the shell executable
directly from `bin` with `-l`, rather than through `Cygwin.bat`, so each shell
remains distinct. Cygwin's `/cygdrive/c/...` and UNC paths are converted to
native Windows paths for tracked directories and pane inheritance. Cygwin
startup keeps the inherited `PATH`, prepends the installation's `bin`, and
sets `CHERE_INVOKING=1` so configured or inherited native working directories
survive login startup.

The conventional roots `C:\msys64`, `C:\cygwin64` and `C:\cygwin` are a guess
rather than a record, and any account on the machine may create a folder at
the root of `C:\`. Zetta therefore offers an installation found only at one of
them when nobody but your account, SYSTEM, Administrators and TrustedInstaller
can change it: the root, the launcher, runtime DLL and shells the profiles
start, and the folders in between must be owned by one of those and grant
nobody else write, delete, permission or ownership rights; `C:\` itself must
not let anyone else remove the root; and none of them may be a junction or
symbolic link. An installation made by the MSYS2 or Cygwin installer is found
through its Start Menu shortcut or registry entry instead, and is not checked.
A copy unpacked into `C:\msys64` by an ordinary account inherits `C:\`'s grant
of Modify to Authenticated Users, so any other account could replace its
programs, and Zetta does not offer it. To offer it, remove that grant:

```bat
icacls C:\msys64 /inheritance:d
icacls C:\msys64 /remove:g *S-1-5-11
```

Alternatively, add its `bin` directory to `PATH` (Cygwin), or define the
profile yourself in `config.json`.

Each profile also has an icon. When `icon` is omitted, `null`, or `"auto"`,
Zetta infers it from the shell executable on macOS and Linux (`bash`, `zsh`,
and `fish` get their bundled artwork; other programs use the Zetta fallback).
Windows profiles use the executable's native icon when it can be resolved and
extracted. WSL distributions use generic Tux artwork because WSL discovery does
not expose the distribution's default shell, while MSYS2 Bash and Zsh use the
corresponding bundled artwork. Cygwin Bash, Zsh, and Fish use the matching
bundled artwork; Cygwin Nushell uses the Zetta fallback. Set `icon` explicitly to `"zetta"`, `"bash"`,
`"zsh"`, or `"fish"` to override automatic selection. Explicit icons are
shown in the settings editor and profile menu; automatic selections are not
written back to the configuration file.

MSYS2 Bash appears as `MSYS2`. If `usr\bin\zsh.exe` is installed, Zetta also
adds `MSYS2: Zsh` and passes MSYS2's supported `-shell zsh` launcher option.
Select that profile as `default_profile` (or in the settings editor) to use
Zsh without relying on `chsh`:

```json
{
  "default_profile": "MSYS2: Zsh"
}
```

Cygwin profiles use the same stable names on every installation. For example,
select `Cygwin: Fish` as the default without including the installation path:

```json
{
  "default_profile": "Cygwin: Fish"
}
```

Profile 1 is `System`, followed by detected profiles and configured `profiles`
in the order displayed by the profile menu. A configured profile with the same
name as a detected profile overrides it in place. Set `default_profile` to any
displayed name; matching is case-insensitive. Opening a profile from the menu
or a shortcut does not change the profile used by subsequent new tabs by
default. New tabs use `default_profile`; set `new_tab_profile` to `"inherit"`
to use the active tab's profile instead. The same setting is available as
**New Tab profile** under **Default profile** in the Configuration panel:

```json
{
  "default_profile": "System",
  "new_tab_profile": "inherit"
}
```

Missing shortcut slots have no effect.

To keep an individual detected profile out of the Profiles menu, use its
visibility toggle in the settings editor or set `hidden` on that profile. A
hidden profile remains available to `default_profile` and `--profile`; hidden
profiles do not consume the numbered menu shortcuts, so later visible profiles
move into the released shortcut slot:

```json
{
  "profiles": [
    { "name": "PowerShell 7", "hidden": true }
  ]
}
```

The same profile state can be managed without opening the UI:

```sh
zetta profile list
zetta profile themes
zetta profile disable "Bash"
zetta profile enable "Bash"
zetta profile theme "Bash" "One Light"
zetta profile theme "Bash" --reset
zetta profile dark-theme "Bash" "One Dark"
zetta profile dark-theme "Bash" --reset
zetta profile icon "Bash" fish
zetta profile icon "Bash" --reset
zetta profile default "Bash"
zetta profile add "Project Shell" --program bash --arg -l --theme "One Light" --dark-theme "One Dark" --icon bash
zetta profile remove "Project Shell"
```

Use `-c PATH` or `--config PATH` with any profile operation, either after the
`profile` command or before it (`zetta -c PATH profile list`). Names are
matched case-insensitively. `profile list` prints every resolved profile,
including hidden profiles, while `profile themes` prints the sorted bundled
and installed theme names used for validation. Mutations preserve the other
configuration settings and validate the complete candidate before writing it.
Detected profiles and the active default profile cannot be removed.

After a successful mutation, Zetta asks a running process using the same
normalized configuration path to reload. Open and dormant entities are
refreshed, and new tabs use the updated profile state. The file change remains
successful when no matching process is running; the CLI prints a notice in
that case.

The first tab starts in the user's home directory unless `working_directory`
is set. Setting it to `"~"` is equivalent to leaving it unset. Later native
tabs and splits inherit the active pane's current directory by default. Set
`working_directory_scope` to `"none"` to always use the configured directory,
or to `"pane"` to inherit only for new shells in the same tab. The default
`"tab"` scope inherits for both new panes and new tabs. Tabs opened for a
project are the exception and always start in the project's own directory.

Detected WSL profiles start in the selected distribution's Linux home. Zetta
tracks the Linux directory for bash, fish, and zsh, with a fallback for other
shells, so same-profile tabs and splits inherit it even though `wsl.exe` exposes
only a Windows-side directory. On Windows, prompt integration similarly tracks
the active filesystem directory for Windows PowerShell, PowerShell 7, and
Command Prompt without replacing the user's prompt. Cygwin Bash, Zsh, Fish,
and Nushell profiles report their Cygwin directory after `cd`; `/cygdrive` and
root-relative paths are converted before native project, worktree, and pane
inheritance decisions are made.

Profiles may choose separate Zed themes and an icon independently from the
application themes. `theme` is used only for light appearance and `dark_theme`
only for dark appearance; if a dark value is absent, the global `dark_theme`
(or bundled `One Dark`) is used. A detected profile needs only its name, theme, or icon; its detected
command is retained. New profiles require `program`. Each terminal pane uses
its profile's theme, and each tab uses its active pane's theme for its background, text,
icons, border, and active indicator:

```json
{
  "default_profile": "Zsh",
  "profiles": [
    { "name": "Zsh", "theme": "Solarized Light", "dark_theme": "One Dark" },
    {
      "name": "Login Zsh",
      "program": "/bin/zsh",
      "args": ["-l"],
      "theme": "One Light",
      "dark_theme": "One Dark"
    }
  ]
}
```

Launch a specific profile with `zetta --profile "PROFILE"` or
`zetta -p "PROFILE"`. The Windows Jump List uses the same option through the
no-console launcher.

## Key bindings

Keyboard shortcuts use Zed's keymap format. Put overrides in `keymap.json` and
retain the `Zetta > Terminal` context so they take precedence over terminal
defaults. Key names accept both `pageup`/`pagedown` and the common
`page-up`/`page-down` spellings. See [Using Zetta](usage.md) for the complete
default shortcut table.

The Settings > Keymap editor and keymap JSON use physical-key aliases:
`Ctrl+Shift+1` through `Ctrl+Shift+9`, plus `Ctrl+Shift+0` for profile 10, and
`Ctrl+Shift+[` and `Ctrl+Shift+]` for the previous and next tab group. The
recorder produces the aliases too, so the display and examples stay stable
across keyboard layouts. The keymap file is read the same way: an alias you
write there is bound to the key the chord actually sends, so `ctrl-shift-]`
works even though the keyboard reports that chord as `ctrl-}`. Older normalized key names remain accepted for
backward compatibility, but are not written by the editor. Set
`"use_key_equivalents": true` on that keymap section, as demonstrated in
`keymap.example.json`.

These aliases refer to the number-row key position, not the character printed
by the active layout. For example, on a British layout `Ctrl+Shift+3` may type
`£`, while the alias remains `Ctrl+Shift+3` and the shortcut still opens profile
3.

One shortcut exists per *visible* profile, numbered in menu order, and the set
follows the active [project](#projects): a project that adds a profile gets the
next free number, and one that hides an inherited profile releases a number.
Entering or leaving the project rebinds them, so the accelerator shown in the
Profile menu is always the one that works.

Zetta normalizes these physical keys on Linux so the shortcuts work with
layouts whose shifted characters differ. The bracket aliases are the
exception: they follow the typed `{` and `}`, which most layouts that have
the bracket keys share. On Windows and macOS, shortcuts
follow the active keyboard mapping and are rebuilt when the layout changes.
`Ctrl-Alt` number-row fallbacks are not built in because they collide with
AltGr on layouts that use it.

## Appearance and scrollback

Zetta follows the operating system's light/dark appearance. It defaults to the
bundled `One Light` theme in light appearance and `One Dark` in dark appearance,
with MesloLGS NF as the font. Common appearance settings include:

```json
{
  "theme": "One Light",
  "dark_theme": "One Dark",
  "default_tab_icon": "terminal",
  "terminal_font_size": 14,
  "terminal_font_family": "MesloLGS NF",
  "inactive_pane_opacity": 0.8,
  "compact_mode": false,
  "hide_pane_size": true,
  "hide_title_bar_labels": false,
  "hide_title_bar_buttons": false,
  "hide_title_bar_menus": true,
  "hide_project_sidebar": false,
  "pane_controls_position": "right",
  "pane_controls_hidden_by_default": false,
  "max_scroll_history_lines": 2147483647,
  "mouse_clipboard": true,
  "check_for_updates": true
}
```

`terminal_font_size` accepts values from 6 through 100; leave it out to follow
the theme's buffer size. `terminal_font_family` accepts bundled and system-installed fonts.
`default_tab_icon` accepts any built-in icon name, or `null` to hide icons on
new tabs. It can also be changed through Settings > Configuration.
`inactive_pane_opacity` accepts values from 0 through 1 and defaults to 0.8.
`compact_mode` defaults to `false`. When enabled, tabs move into the title bar,
title-bar labels and pane size are hidden, and only Menu, Profile, and
Broadcast remain on the left. If background sessions exist, the reconnect
indicator always appears at the end of the title bar in compact mode.
`hide_pane_size` defaults to `true` and hides the active pane dimensions from
the title bar. `hide_title_bar_labels` and `hide_title_bar_buttons` default to
`false`; they hide title-bar text and controls respectively. The Keep running
control is shown only in `--no-mux` mode; normal daemon mode exposes Share Tab
in tab menus and the command palette instead. `hide_title_bar_menus` is read on
macOS only, where it defaults to `true` and hides the Menu and Profile menus
from the title bar. It is ignored on other platforms and is not shown in their
settings editor.
`hide_project_sidebar` defaults to `false`. Set it to `true` to remove the
project sidebar and its title-bar toggle, and with them tab groups: every tab
is shown in one tab bar and new tabs are not grouped by project. Tabs keep the
group they had, so turning the sidebar back on restores the grouping.
`pane_controls_position` accepts `"left"` or `"right"` and defaults to
`"right"`. It controls the pane overlay buttons independently of the system
window-button layout so they do not move over a left-aligned prompt unless you
choose that placement explicitly. Tab close buttons do follow the system
window-button side.
`pane_controls_hidden_by_default` defaults to `false`. Set it to `true` to
start new panes with the controls hidden. Use the pane controls or command
palette to toggle controls for the active pane or every pane in the active tab.
When this setting changes and configuration reloads, Zetta resets every open
pane to the selected default visibility.

`max_scroll_history_lines` defaults to the Alacritty engine's signed
line-coordinate ceiling of 2,147,483,647 lines, which is effectively unlimited
for typical use. Retained output consumes memory. Set it to 0 to disable
scrollback. Changes apply to newly opened tabs.

`mouse_clipboard` defaults to `true`, which copies a selection to the clipboard
when the drag ends and pastes on a plain right-click. Set it to `false` to keep
the mouse away from the clipboard: selecting still works, `Ctrl-C` and
`Ctrl-Insert` still copy the selection, and right-click opens the context menu.
The change applies to open panes when the configuration reloads.

`check_for_updates` defaults to `true`, which looks for a newer release while
Zetta runs and offers it in a banner. Set it to `false` to stop looking;
`zetta update` works either way. It only matters to an installation made from a
release package, and builds without the updater ignore it. See
[Updating a release installation](installation.md#updating-a-release-installation).

The standard font-size shortcuts apply to all terminals. `Ctrl-Alt` variants
apply only to the active pane, allowing split panes to use independent sizes.
Pane reset removes that pane's override; global reset returns to
`terminal_font_size` when configured, otherwise to the theme's buffer size.

Zetta bundles the Regular, Bold, Italic, and Bold Italic faces of MesloLGS NF,
so Nerd Font prompt glyphs work without a system installation. The files come
from Powerlevel10k at the commit recorded in
[`assets/fonts/meslo-lg-nerd-font/UPSTREAM.md`](../assets/fonts/meslo-lg-nerd-font/UPSTREAM.md)
and retain their Apache-2.0 license.

## User themes

Zetta loads Zed theme-family JSON files from:

- Linux and macOS: `~/.config/zetta/themes`
- Windows: `%APPDATA%\Zetta\themes`

The directory is created on first launch. Place a standalone theme JSON file
there, set `theme` in `config.json` to a theme name declared by that file, and
reload the configuration.

The settings UI also has a **Themes** tab that searches theme-providing
extensions on the official Zed extensions site. Installing an extension
downloads its archive, copies only theme JSON files declared by its manifest,
and immediately reloads the configuration and theme selectors. Themes installed
this way can be removed from the same tab. Manually placed files are never
removed by the UI, and other extension features are not installed or run.

`Solarized Dark` and `Solarized Light` are bundled and do not belong in the
user theme directory. Their files come from the official Zed Solarized
extension at the revision recorded in
[`assets/themes/solarized/UPSTREAM.md`](../assets/themes/solarized/UPSTREAM.md)
and retain their GPL-3.0 license.

## Windows console backend

`windows_console_backend` chooses what hosts a Windows profile's console:
`"console-server"` (the default) or `"conpty"`. At the top level of
`config.json` it is the default for every profile, detected or configured, that
does not set one of its own; the Configuration page offers it as **Windows
console backend** under New tabs. A project file cannot set the top-level
default.

Each profile can also set `windows_console_backend` itself. The **Windows
console backend** dropdown is available for user profiles, detected-profile
overrides, and project profile overrides. On a user profile, **Default (…)**
omits the key and names the backend that the top-level setting currently
gives it. On a project's override, **Inherit** omits the key and keeps the
user profile's choice. Selecting ConPTY explicitly keeps that profile on
ConPTY whatever the default is. Unknown values and null are rejected.

```json
{
  "windows_console_backend": "console-server",
  "profiles": [
    {
      "name": "Windows PowerShell",
      "windows_console_backend": "conpty"
    }
  ]
}
```

Console-server replaces ConPTY's OpenConsole with a console host built into
Zetta, so output reaches the terminal without being parsed and re-encoded
first: about three times ConPTY's throughput for plain text and five times for
random bytes. It implements the console API that cmd, PowerShell, PSReadLine,
WSL and legacy console programs use, including cooked-line editing, command
history and doskey aliases, screen-buffer reads and writes, and control
events. In a local pane it runs inside Zetta; in a session pane, the session's
console host runs it, and the pane survives a multiplexer upgrade like a
ConPTY one. Other platforms continue using their native PTY.
The choice applies to new panes, without restarting existing panes.
Failures never automatically relaunch a child through another backend. A
session whose console host is older than this release refuses console-server
panes until the host is replaced, which happens once it holds no sessions.
