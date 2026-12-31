# Finding shells

How Zetta finds the shells it offers as profiles, and where a new pane starts.
For how to configure them, see [Configuration](../configuration.md#profiles).

Zetta detects common shells. On macOS and Linux, shells installed by Homebrew
are also detected as separate profiles (for example, `Bash (Homebrew)`), even
when the graphical application was not launched with Homebrew's `bin`
directory in its `PATH` or with `HOMEBREW_PREFIX` set. Besides
`HOMEBREW_PREFIX` and any `brew` on `PATH`, Zetta looks in `~/.brew` (and
`~/.linuxbrew` on Linux) and the default system prefix, so a dock-launched
Zetta lists the same shells as one started from a terminal. Use the exact name shown, such as
`Fish (Homebrew)`, in configuration.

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

## Icons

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

## Working directories

Detected WSL profiles start in the selected distribution's Linux home. Zetta
tracks the Linux directory for bash, fish, and zsh, with a fallback for other
shells, so same-profile tabs and splits inherit it even though `wsl.exe` exposes
only a Windows-side directory. On Windows, prompt integration similarly tracks
the active filesystem directory for Windows PowerShell, PowerShell 7, and
Command Prompt without replacing the user's prompt. Cygwin Bash, Zsh, Fish,
and Nushell profiles report their Cygwin directory after `cd`; `/cygdrive` and
root-relative paths are converted before native project, worktree, and pane
inheritance decisions are made.

For WSL profiles, a shell-reported working directory takes precedence. Legacy
tracking files are observed in the background; new tabs, splits and commands
use the latest completed observation, falling back to the launch directory
until the first observation arrives.

## Keyboard layouts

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
follows the active [project](../projects.md): a project that adds a profile gets the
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

## Windows console backend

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
