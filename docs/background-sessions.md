# Background sessions

Detach a tab and its programs keep running, even after you close Zetta. Bring it
back later with its panes, layout and scrollback as they were.

| Press | To |
| --- | --- |
| `Ctrl-Shift-D` | Detach the tab |
| `Ctrl-Shift-A` | Bring it back; with several, pick one |
| `Ctrl-Shift-B` | Share the tab with other windows |

Closing a tab normally still ends it. Only detached and shared tabs are kept.

Sessions are held by `zmux`, a small program Zetta starts for you. They survive
Zetta closing or crashing, but not a restart of the computer, unless you
[save them to disk](#keeping-sessions-across-a-restart).

## Protecting a session

Detaching and sharing both ask for a secret. Enter one, and it's needed to
reconnect; leave it empty for none.

Use one for anything privileged. A shell where you've run `sudo` is still
privileged for whoever reconnects to it.

To use your SSH or age key instead of typing a secret each time, see
[`auto_protect`](configuration.md#sessions).

> **Check this first on Linux.** Protection relies on other programs not being able
> to read Zetta's memory. `sysctl kernel.yama.ptrace_scope` should print `1` or
> higher. On Windows, it only protects against other accounts, not against programs
> running as you.

[Session security](internals/session-security.md) explains exactly what is and
isn't covered.

## Sharing a tab

A detached session belongs to the Zetta that detached it. To open it elsewhere,
share it:

1. Press `Ctrl-Shift-B`, and choose a secret or none. The tab stays where it is.
2. In another Zetta process, press `Ctrl-Shift-A` and choose it. Or attach from
   [another machine](remote.md#remote-sessions).

Everyone sees the same panes and can type in them. Each pane shrinks to fit the
smallest window showing it.

Press `Ctrl-Shift-B` again to stop sharing, once yours is the only window left.

A second window of the *same* Zetta can't join its own tab. To get a separate
process, start Zetta with `--profile NAME`.

## From the command line

```sh
zmux list                 # what's running
zmux reconnect SESSION    # open one in a window
zmux share SESSION        # let other windows open it
zmux unshare SESSION
zmux kill SESSION         # end it, and everything in it
```

`SESSION` is the ID shown by `zmux list`; the short number works if only one
session has it. `zetta mux` is the same command. `zmux list --json` is for scripts.

If the window that detached a session is gone, `share` it first, then `reconnect`.

To start a session without a window:

```sh
zmux create --profile System
```

### Upgrading and stopping

```sh
zmux --upgrade   # switch to the installed version, keeping every session
zmux stop        # stop it; refuses while sessions are running
```

Updating Zetta runs the upgrade for you. `zmux stop --force` ends the sessions too.
Prefer it to `pkill zmux`, which can hit other copies as well.

## Keeping sessions across a restart

Set `sessions.retention` to `"disk"` and give it a key to encrypt to:

```sh
zetta mux keygen --output ~/.config/zetta/age-identity.txt
```

That prints a recipient starting with `age1pq1`. Put it in your configuration:

```json
{
  "sessions": {
    "retention": "disk",
    "persistence": {
      "recipients": ["age1pq1..."],
      "identity": "~/.config/zetta/age-identity.txt"
    }
  }
}
```

**Back up the identity file.** Without it, saved sessions can't be opened.

After a restart, `zmux list` shows what was saved, and `Ctrl-Shift-A` or
`zmux resume SESSION` brings it back. You get the old screens, directories and
layout with *new* shells: the programs themselves aren't restarted. A command that
was interrupted is typed at the prompt for you, but not run.

[Configuration](configuration.md#sessions) covers other kinds of key.

## Without the multiplexer

`zetta --no-mux` keeps sessions inside Zetta itself. You can still detach, and
`Ctrl-Shift-B` becomes **Keep running**, which detaches the tab when you close it.
Nothing can be shared, and everything ends when Zetta exits.

## When something goes wrong

**"Terminal exited unexpectedly".** The shell crashed, or was killed while a
command was running. The pane stays open so you can read what happened.

**"Lost contact with the session multiplexer".** The program may still be running.
Try `zmux list` and reconnect.

**"Starting terminals locally".** `zmux` couldn't start. Terminals work, but can't
be shared and close with Zetta.

**`unknown cipher "aes256-gcm@openssh.com"`.** The key file uses an encryption age
can't read. Convert a copy, and use that as your identity:

```sh
cp -p ~/.ssh/id_ed25519 ~/.ssh/id_ed25519.age
ssh-keygen -p -Z aes256-ctr -f ~/.ssh/id_ed25519.age
```

If your `ssh-keygen` has no `-Z`, use `-m PEM` in its place.

**Logs** are in `daemon.log`, in `~/.config/zetta/sessions/` on Linux. For more
detail, start Zetta with `ZMUX_LOG=debug`.

[The session multiplexer](internals/multiplexer.md) describes how it all works.
