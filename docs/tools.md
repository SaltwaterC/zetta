# Bundled tools

Each of these is a program of its own, and works in any terminal. All take
`--help`.

| Tool | Also | For |
| --- | --- | --- |
| `zpager` | | Reading Git diffs side by side |
| | `zetta serial` | Serial consoles |
| `zhttp` | `zetta http` | Serving files over HTTP |
| `ztftp` | `zetta tftp` | Serving, sending and fetching files over TFTP |
| `zntfy` | `zetta notify` | Desktop notifications |
| `zcopy`, `zpaste` | `zetta copy`, `zetta paste` | The clipboard |

`zosh`, `zmux` and `zwt` have their own guides: [Remote work](remote.md),
[Background sessions](background-sessions.md) and [Git worktrees](worktrees.md).

## Git diff pager

With [shell integration](shell-integration.md) on, Git uses `zpager` by itself.
Otherwise:

```sh
git diff | zpager
GIT_PAGER=zpager git log -p
```

It shows diffs side by side when the terminal is at least 161 columns wide, and
stacked otherwise. Other Git output, such as `blame` and `log`, is shown full width.
Anything that fits on one screen is just printed.

| Key | Action |
| --- | --- |
| `j` / `k`, arrows | Scroll |
| `n` / `p` | Next / previous file |
| `g` / `G` | Top / bottom |
| `q` | Quit |

To go side by side in a narrower terminal, lower the columns each side needs: 80 by
default, set with `--columns` or `ZPAGER_COLUMNS`. `--width` or `ZPAGER_WIDTH` limits
how wide each side gets.

## Serial console

```sh
zetta serial list
zetta serial console --device /dev/ttyUSB0
zetta serial console --device /dev/ttyUSB0 --baud-rate 9600
```

Press `Ctrl-]` to disconnect; `Ctrl-C` goes to the device. The default is 115200 baud,
8N1, with no flow control. **Toggle Serial Console** in the command palette does the
same in a new pane.

## HTTP server

```sh
zhttp server
zhttp server --root firmware --port 8080
```

This serves the current directory on port 8000, read-only, until you press `Ctrl-C`.
**Start HTTP Server** in the command palette serves the current pane's directory.

> **Anyone on your network can read the files.** There is no password or encryption,
> because it's meant for handing files to other devices. Check the directory first,
> and use a firewall on networks you don't trust.

- Hidden files such as `.git` and `.env` are refused. `--serve-dotfiles` allows them.
- It answers only to this machine's own name and addresses. If you reach it by
  another name and get `421 Misdirected Request`, add `--allow-host NAME`.
- Very slow clients are disconnected.

## TFTP

```sh
ztftp get HOST firmware.bin
ztftp put HOST firmware.bin
ztftp server --root firmware --port 1069
```

`get` and `put` take an optional last argument to use another file name.

The server is open to your network, just like the HTTP one, and is read-only unless you
pass `--writable`. Then anyone who can reach it can create files, though not replace
them, so give it a directory with nothing else in it.

The usual port, 69, needs permission on Linux. Grant it once per install:

```sh
zetta tftp setcap
```

Transfers continue on another UDP port, so a firewall has to allow related traffic.

## Desktop notifications

```sh
zntfy "Build finished"
zntfy "Build finished" "All tests passed" --sound zetta-ok
make test; zetta attention --notify "Tests done"
```

`zetta attention` marks the tab it runs in with a badge, which clears when you go to
the tab. Add `--notify` for a desktop notification too. Clicking a notification sent
from a Zetta tab takes you to it.

| Option | |
| --- | --- |
| `--sound` | `zetta-default`, `zetta-ok`, `zetta-alarm`, `zetta-gong`, or one of your system's |
| `--timeout` | Milliseconds, or `never` |
| `--icon` | An image file |

When the text comes from somewhere else, put `--` before it, so a leading `-` isn't read
as an option: `zntfy -- "$message"`.

Programs can also send notifications with kitty's OSC 99 escape sequence:

```sh
printf '\e]99;;Build finished\e\\'
```

**Do Not Disturb.** Zetta mutes its bells and sounds while your system's is on, where the
system lets it tell. On macOS it usually can't, so use
[Silent mode](usage.md#notifications-and-silence).

**On Linux,** if a finished notification leaves a `zntfy` process behind, run
`zntfy cleanup`.

## Clipboard

```sh
make 2>&1 | zcopy
zpaste > notes.txt
```

They work like `pbcopy` and `pbpaste` on macOS, with text only. On a remote machine they
can use [your own clipboard](remote.md#images-and-the-clipboard).

For a server without a desktop, build them without its clipboard support:

```sh
cargo install --path crates/zclip --no-default-features --locked
```
