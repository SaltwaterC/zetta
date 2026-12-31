# Remote work

There are two ways to work on another machine:

- **`zosh HOST`** opens a remote shell that survives changing networks, sleep and
  bad Wi-Fi. Use it where you'd use `ssh`.
- **A remote session** opens tabs and panes that live on the other machine, and
  are still there when you come back.

Both sign in with your normal `ssh`, so your aliases, keys and agent work.

## Remote shells with zosh

```sh
zosh user@host
```

`zosh` works like [Mosh](https://mosh.org), and also keeps output that scrolls off
the screen, which Mosh loses. For that, `zosh-server` has to be on the remote
machine; it comes with Zetta. Without it, `zosh` uses the machine's `mosh-server`,
and failing that plain `ssh`.

It needs a UDP port open between the two machines, by default one from 60000 to
61000.

| Option | Use it when |
| --- | --- |
| `--forward-agent` | You need your SSH agent on the remote machine |
| `--keep-alive` | Wi-Fi power saving makes an idle session stall |
| `--init` | You want Mosh's separate screen rather than the current one |

`zosh --help` has the rest. `zetta mosh` is the same command, and so is `mosh` if
you have shell integration and no other Mosh installed.

## Remote sessions

Install Zetta, or just its [command-line tools](building.md#tools-without-the-application),
on the other machine. Then list and open its sessions:

```sh
zmux list -H HOST
zmux attach HOST 42
```

To start one from here:

```sh
zmux create -H HOST --profile System
```

A session created there in a Zetta window has to be
[shared](background-sessions.md#sharing-a-tab) before you can attach to it.

A remote tab has a stripe along its bottom edge and shows the host in its tooltip.
Closing it disconnects you, and leaves the session running.

### Over bad networks

Remote panes use `ssh` by default. To give them the same resilience as `zosh`:

```sh
zmux attach HOST 42 --protocol zosh
```

To make that the default, set `sessions.remote.protocol` to `"zosh"` in your
[configuration](configuration.md#remote-sessions). A pane that can't connect that
way falls back to `ssh`, and shows an **SSH** label you can hover over for the
reason.

### If it doesn't connect

- The remote `zmux` has to be a version compatible with yours. Compare
  `zmux --version` on both.
- The SSH server must allow `AllowStreamLocalForwarding`, unless it's on Windows.

## Images and the clipboard

**Images.** Paste one as usual. In an `ssh`, `zosh` or remote session pane, Zetta
uploads it to a private temporary directory there and pastes the path. In a WSL
pane it does the same inside the distribution. The files are removed when the pane
or session closes.

**Text.** `zcopy` and `zpaste` on a remote machine use the clipboard of the Zetta
window you're looking at:

```sh
cat log.txt | zcopy
```

Copying is allowed by default. Pasting isn't, because it lets the remote machine
read your clipboard: turn on **Allow Remote Clipboard Paste** in the tab's
right-click menu. The setting goes back to off when the tab closes or detaches.

If the command runs without a terminal, add `-t` to `ssh`.

## Your SSH agent in WSL

A WSL2 distribution can't reach the Windows SSH agent by itself. Use `wslx` instead
of `wsl` to bring it along:

```powershell
wslx
wslx -d Ubuntu -u root
```

It takes the same arguments as `wsl`, and needs nothing installed in the
distribution. It carries across the agent pipe named by `SSH_AUTH_SOCK`; if that
isn't set, it behaves exactly like `wsl`.

If your shell's startup file starts its own agent, make it keep one it was given:

```sh
[ -S "$SSH_AUTH_SOCK" ] || eval "$(ssh-agent)"
```

## More detail

[Remote sessions and Zosh](internals/remote-sessions.md) covers connections,
fallbacks and limits.
