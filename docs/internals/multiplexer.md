# The session multiplexer

How `zmux` holds sessions, shares them and is replaced. For how to use it, see
[Background sessions](../background-sessions.md).

## Handing terminals over

attached again.

Remote `zcopy` and `zpaste` requests are delivered only to the window viewing
the pane. In a shared pane, `zmux` forwards a request when exactly one viewer
is attached; with multiple viewers it returns an ambiguity error. Requests are
removed before output is retained, so reattaching never replays a clipboard
operation. Each viewer controls its own **Allow Remote Clipboard Paste** and
**Allow Remote Clipboard Copy** switches; another viewer never inherits them,
and detaching resets them (paste off, copy on).

When a tab is shared while it remains on screen, Zetta also checkpoints each
exclusive pane when the offer is published. With disk retention this means a
daemon restart before the tab is detached still has the last shared screen to
restore; output produced after that checkpoint is captured once the pane is
being read by `zmux`.

`zmux` is also reachable as `zetta mux`, and takes the same arguments either
way. Remote attach/list commands use numeric IDs because the SSH destination
already selects the catalog:


## The daemon on each platform

and `zetta mux reconnect`.

If the multiplexer cannot be started or reached, new local terminals start in
Zetta itself, with a notice: they work, but close when Zetta exits and cannot
be shared. Later launches try the multiplexer again. Reconnecting and resuming
sessions need it.
Use `zetta --no-mux` only when the explicit compatibility path is wanted; it
keeps the legacy in-process runner for that launch, so those sessions end with
the Zetta process and are not held by the daemon. The in-process runner still
supports **Detach** and **Keep running**: closing a window moves those tabs into
the dormant Zetta process, and reopening a window in that same process can
reconnect them. `Keep running` does not imply sharing in this mode, and Zetta
does not inspect, connect to, or stop an already-running multiplexer. On
Windows the daemon is accompanied by `zmux-pty.exe`, a small helper that owns
the pseudoconsole handles so the daemon can be replaced without ending the
shells it holds.

On macOS, a packaged daemon runs as `Zetta.app/Contents/MacOS/zetta mux
--daemon` with its own application responsibility. Its shells therefore retain
Zetta's privacy identity after a GUI exits or is updated. The installed `zmux`
command remains the CLI entry point, and an older standalone daemon migrates
in place during upgrade without changing its PID or ending its panes. An
unbundled `zmux` installation still uses the standalone daemon.

An existing shell retains the macOS responsibility assigned when it started.
After migrating an affected installation, open a new pane to use the corrected
identity; the upgrade deliberately preserves the older shells and their work.

Debug builds use a protocol-scoped `sessions-debug-vN` directory. This lets a
`target/debug/zetta` and its adjacent `target/debug/zmux` run alongside an
installed release without sending development requests to the release daemon;
debug `zmux` commands operate on that same debug daemon.

## Stopping the multiplexer

`zmux stop` ends the multiplexer itself. It refuses while it is holding a
session, naming how many, because the daemon owns those terminals and stopping
it ends every process running in them; `zmux stop --force` says you meant that.
Stopping one that is not running is not an error, so it is safe in a script.

It is the answer to `pkill zmux`, which matches every multiplexer this user is
running — another checkout's, another test's — and takes their sessions with it.
`stop` acts on the multiplexer for one session directory: the one that answered,
whose process id it published for itself.

A multiplexer left over from an earlier build speaks a protocol this one cannot,
and `--upgrade` is the only request that crosses that boundary — so it cannot be
*asked* to leave. That is the other case `--force` covers: it is signalled,
`SIGTERM` first and `SIGKILL` only if that is ignored. `zmux --upgrade && zmux
stop` is the gentler route, and the one to prefer when it is holding sessions:
after the upgrade both ends agree about the protocol, so the stop is an ordinary
request again. Either way `stop` waits for its socket to go quiet before reporting
success, because a reply says the request arrived, not that the process left.

## Replacing the multiplexer

`zmux --upgrade` replaces the running multiplexer without ending anything it is
holding. On Unix it re-executes itself, so the process, its terminals and its
parent/child relationship with every shell all survive. On Windows the daemon
is started side by side from the same executable path, while `zmux-pty.exe`
continues to own the pseudoconsole handles and child processes; the new daemon
adopts the session state and reconnects to those consoles. In both cases a
session's protection and failed-attempt backoff survive. The replacement is
checked before the old daemon is stopped, so a candidate that cannot take over
keeps the running sessions safe.

The state handed over includes each protected session's verifier and retained
output, and it is never written to disk. Unix passes it in an anonymous memory
file (or an unlinked one) across the `execv`. Windows writes it into an
anonymous pipe whose read end exists only in the replacement process: the old
daemon duplicates that end into the process it started and closes its own, so no
other process — including another one running as you — is handed anything to
open, and an interrupted upgrade leaves nothing behind. That narrows the
exposure to the two daemons' own memory, which on Windows is still readable by
any process running as you (see below). Each pane's SSH-agent pipe is handed
over the same way, as an open instance, so its name is held throughout and no
other account can create it while the daemons change places.

Panes that are on screen at the time are unaffected, whether or not they were
ever detached. Zetta holds their terminals itself, so they keep displaying output
and accepting input straight through the replacement. What does not survive is
the control connection each window keeps for events such as a pane's process
ending: an `execv` cannot carry a socket. The multiplexer announces the
replacement first, each window reconnects through the same socket path and token,
and on reconnecting asks what it missed — so an exit that happened during the
changeover is still reported, with its real status.

A window only reports losing the multiplexer once it has failed to reach one for
a full minute. Until then the panes are simply running, because nothing about
their terminals has changed.

`--upgrade` is also the one command that works across a protocol version
boundary, because crossing one is exactly what it is for. Rebuilding Zetta leaves
a new client and an old multiplexer; every other request between the two is
refused with a version error, but the upgrade goes through, and after it both
speak the new protocol. That takes agreement at both ends: the multiplexer exempts
the request from the version check it applies to everything else, and the client
connects without insisting on a version it is about to change. Missing either half
makes the command report the mismatch it exists to resolve — which is what it did
until the client's half was there. The replacement is still the image the
multiplexer resolved for itself at startup — never one a client names — so this is
no more privileged than any other upgrade.

On Windows the small `zmux-pty.exe` host is deliberately not replaced during
this operation. It is a versioned, additive protocol boundary: a newly built
daemon must continue to drive the host that created the existing consoles.
The Windows installer records the helper install revision in
`resources/windows/zmux-pty.version` and compares the installed marker instead of
comparing helper bytes. Rebuilt helpers with the same marker are left in place.
Bump the marker alongside `HOST_INSTALL_REVISION` when a host behavior fix or
protocol change needs deployment. The wire protocol has its own compatibility
version. Installation archives a running helper image and activates the new one
without stopping its host or panes. Future pane bootstraps use the active helper;
already-running pane bootstraps continue until those panes close. Locked archived
images are retained across repeated upgrades.

## How much output is kept



`none` is for hosts where memory matters more than scrollback. The
`scrollback-buffer` feature compiles the buffer out altogether. Disk mode
keeps the normal in-memory grid for immediate detach/reattach and writes
age-v1 metadata and 64-KiB-stream scrollback segments only while the pane is
detached or shared. Attached panes stay on the direct descriptor path. If disk
has no recipients, it behaves like the in-memory screen and creates no
persistence files.

Recipients are chosen per window, and the multiplexer is shared, so a protected
session is sealed to the recipients *its own* window configured — the one that
owns or holds it, as the kernel (or, on Windows, an attestation) identifies it.
Another window, or any other process holding the endpoint token, reconfiguring
the multiplexer changes what unprotected sessions are written to, never a
protected one's. Not even its own window's reconfiguring moves it — a reload can
be requested through the control socket, by whoever can also edit the
configuration file — so changing recipients reaches an existing protected
session the next time it is protected (detached or shared with a secret). A
protected session whose window has not configured any recipients is kept in
memory only rather than written under somebody else's key, and anything written
for it before it was protected is removed.

What is kept is a bounded *terminal grid*, rather than raw bytes: the multiplexer runs an off-screen
terminal for every pane it reads, feeds it the same output the pane produces, and
serializes the screen from it when a window asks for the session. Keeping bytes
instead could not work for a full-screen program, whose output repaints parts of a
screen — a bounded buffer of its recent output is a pile of fragments describing a
screen the buffer has already dropped to make room for them, which is why a
reattached `htop` came back as pieces of itself over a blank terminal. A grid is
what a terminal keeps for the same reason, and it holds the screen however long
the session runs.

`sessions.ring_bytes` is therefore a scrollback budget: the screen
plus a bounded history above it, with the oldest lines going first, exactly as a
terminal's own scrollback does. Reading every byte costs the multiplexer roughly
what it costs a terminal — a pane producing output at full tilt while nobody is
showing it drains about a third slower than one whose output is discarded — and it
costs nothing for a pane a window is reading itself, which the multiplexer does
not read at all.

## Unreachable GitHub recipients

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

## Whose a session is

A backgrounded session belongs to the Zetta process that backgrounded it. No
other window lists it in its reconnect picker, and the multiplexer refuses an
attach from anywhere else — which is what backgrounding meant before the
multiplexer held these sessions at all. `Ctrl-Shift-D` is not a way to hand a
tab to another window; in normal daemon mode, `Ctrl-Shift-B` is.

Sharing is the separate, explicit request, and it works on a session in the
background as well as one on screen:

```sh
zmux share 12345:7:3      # make it joinable, with its secret
zmux reconnect 12345:7:3  # open it in a Zetta window
zmux unshare 12345:7:3   # the window that last held it owns it again
```

`Ctrl-Shift-B` asks for the secret a joining window will have to present, exactly
as detaching asks for the one that will reattach a session — and, exactly as
there, an empty dialog leaves the session unprotected. The terminal form has
the same behavior: typed characters are masked with `*`, and Ctrl-C cancels
either prompt. It is worth choosing one:
a window joining a session can do everything that session's terminals can
already do, and that may be more than the joining process could do on its own,
since a shell that has answered `sudo` stays answered. `zmux share` offers the
same choice at the terminal.

A tab that already carries a secret — one configured for keeping it running — is
shared with that secret rather than being asked for another, and a session the
multiplexer has already protected keeps the secret it has. Scoping a session back
needs no secret and leaves the one it has in place.

`unshare` scopes a session back to the process that last held it, not to the
command that asked — a CLI is a process that exits a moment later. It therefore
needs that window to still be running, and it refuses a session that is on
screen, because a session several windows are driving may only be scoped back
from the one showing it, which is what `Ctrl-Shift-B` does there.

The scope outlives the window in normal daemon mode. A session detached with
`Ctrl-Shift-D` whose Zetta has exited — closed or crashed — stays that process's,
and no other window may attach it: ordinary detaching is not a slow way of
sharing it. In normal daemon mode, `Ctrl-Shift-B` is **Share Tab**, which makes
the session joinable while it remains on screen and hands it back to the
multiplexer when its last viewer closes the tab or its window. In `--no-mux`
mode, the same shortcut is **Keep running** and retains the tab in the current
Zetta process; sharing is unavailable. `zmux list` says which process each
still-scoped session belongs to. If that process is gone, run `zmux share
SESSION` to change the scope, then `zmux reconnect SESSION` to open it. It can
also be ended with
`zmux kill SESSION` by the session owner or current holder, like any other
protected administrative action.

With `zetta --no-mux`, the same **Detach** and **Keep running** actions retain
the tab in the current Zetta process. Closing its last window leaves that
process dormant while the session exists; open a new window in that process to
reconnect it. There is no shared live-pane attach or daemon reconnect path, and
ending the Zetta process ends the locally owned sessions.

## How sharing works

of the same Zetta as the holder re-attaching and hands the pane straight back
exclusively. Plain `zetta` hands off to the window that is already running; pass
`--profile NAME` or `--config PATH` to get an independent process against the
same multiplexer. Attempting it in the window that shared the tab is refused with
a message rather than silently opening a second tab onto the same terminal.

The screen handed over in step 2 is what every window that joins later starts
from, however long after the share it arrives — the multiplexer keeps it, along
with what the pane has printed since, rather than spending it on the first window
to join. The initial live-share checkpoint also protects disk restore if the
daemon goes away before a handover. The window that handed it over is the
exception: it never stopped showing that screen, so it is sent only what arrived
afterwards. A full-screen program repaints just what it thinks has changed, so a
window sent the wrong one
of those two would keep whatever it never repainted — htop's F-key bar drawn
across the top of the window, or a screen with its static text missing.

While a pane is shared, every viewer shows it at the smallest size any of them
reports, per axis, so a small window shrinks the pane for everyone. A pane's exit
also records whether any viewer typed into it, which only the multiplexer can
know once input is arriving from more than one place.

When the viewers come back down to one, the multiplexer hands the terminal back:
the remaining window reads the pane directly again and nothing is relayed. That
happens by itself, keeps the pane's screen and scrollback exactly as they are, and
restores full throughput — a relayed pane runs at about a quarter less than one its
window reads itself. Sharing the tab again, or a third window joining, hands it the
other way, so a session can move between the two modes as often as its viewers
change.

Sharing does change how a pane's output reaches you. An exclusive pane is read
straight from its terminal by the window showing it; a shared one is read by the
multiplexer and relayed to each viewer over its socket, so a keystroke's echo
makes two extra hops. That costs tens of microseconds, not milliseconds — the
multiplexer waits on the terminal rather than polling it on a timer, which is
what keeps the difference below what anyone can perceive.

`Ctrl-Shift-B` is a toggle, and switching it off scopes the session back to this
window: it stops being listed and attachable, and its panes stop being relayed —
this window reads its own terminals again.

That is only possible while **one** window has the session, so unsharing is
refused while another window is still viewing it, saying how many are. There is no
way to take a pane away from a chosen viewer: the multiplexer hands one back to the
*last* one left, so the others have to close their tab first. The tab stays shared
until then, which is what the context menu's checkmark shows.

A viewer slower than the program it is showing is waited for, not dropped: the
program is throttled to the rate the slowest viewer can render, exactly as it is
throttled by a single window reading its own terminal. That includes a viewer that
pauses for a moment — a window laying out a full-screen redraw stops reading as a
matter of course, and it is waited for too.

What releases a pane is a viewer *going*: closing its tab, or its process ending.
There is also a last-resort timeout of half a minute for a window that has hung with
a pane still attached, so one frozen window cannot hold a session for ever.

In normal daemon mode, **Share Tab** is the lifecycle control exposed by
default. A shared tab remains joinable while it is visible and is handed back
to the multiplexer when its last viewer closes the tab or its window, so it can
be reconnected later. In `--no-mux` mode, **Keep running** is the lifecycle
control exposed by default; it requests the process-local background owner
because sharing is unavailable. An explicit user keymap can still invoke
either action, and the authentication dialog covers whichever lifecycle action
is used: a tab that already carries a secret reuses it, and a tab without one
is asked.
Worth answering rather than skipping — "running as you" is not the boundary that
matters here, because a session's terminals may hold privileges the process
joining them does not.

## Resuming from disk

Resuming a disk record is a fresh-shell restore, not a process checkpoint. A
Zetta window creates new PTY-backed shells in the original zmux session ID,
replays each saved screen and flushed scrollback into the matching pane, and
restores the saved working directory, profile, layout, and environment. If a
command was interrupted, its saved pending input (or the shell-reported active
command) is placed at the new prompt without pressing Enter. The old process is
never reattached or rerun. Stacked task entries remain in the tab; entries that
were starting or running when the record was written are marked failed because
their task terminals are not recreated.

When no Zetta window is available, standalone `zmux resume` only decrypts and
acknowledges the record; it does not start a shell. A later restore needs a
Zetta window to own the fresh PTY handoff.

## Unexpected terminal exits

Zetta closes an interactive pane automatically when its shell reports an
ordinary user-initiated exit. A clean exit status of zero is always treated
as an ordinary close, even when process metadata is stale or missing: the
foreground check only flags a command that is still running, and a pid that
no longer exists counts as unknown rather than a failure. If the exit status
cannot be obtained, the child watcher or terminal backend disconnects, the
shell exits before receiving user input, or process metadata shows a command
such as `htop` still in the foreground, Zetta treats the exit as unexpected.

Unexpected exits are retained instead of silently removing the pane. The pane
shows a **Terminal exited unexpectedly** message and keeps its tab and split
layout, so the failure can be inspected or the other panes can continue to be
used. The same pane is marked `failed` in a detached session's catalog.

Losing contact with the multiplexer is retained the same way but reads
differently — **Lost contact with the session multiplexer** — because it is not
the same thing. The pane's process may well still be running, and the session may
still be attachable from another window; what has been lost is Zetta's ability to
be told how that process ends. Only the multiplexer is the process's parent, so
no other route exists. This is deliberately not the message a replaced
multiplexer produces: see [Replacing the multiplexer](#replacing-the-multiplexer).

A pane whose terminal has hung up with no report from the multiplexer within a
few seconds is reported as having exited with an unavailable status, rather than
waiting indefinitely. Without that bound such a pane could not be closed at all.

Reconnecting a failed session restores the tab and displays the diagnostic pane;
healthy panes in the same split remain available. Closing that tab dismisses the
retained failed session rather than moving it into another background session.
The retained `exit` metadata and failure log context contain only structured
exit metadata and a sanitized command name. They do not copy terminal output,
environment values, or a full command line. The catalog's existing foreground
`command line` field remains separate and may still be present when that
metadata was available.

## What a detached tab keeps

A detached tab comes back with its layout, labels, overlays, icon, pinning and
per-pane configuration, and each pane's screen as it was.

Commands *stacked* on a pane — run in front of its shell rather than in it — come
back listed with their recorded outcome. A command that was still running is
stopped before detach, its daemon pane is closed, and it is restored as a failed
task rather than shown as running: a stacked command's terminal cannot yet be
reattached, so restoring it as running would leave something that never finishes.

## Closing a pane

Closing a pane whose program is still running tells the multiplexer to take the
terminal back. That matters because Zetta dropping its own descriptor says
nothing: the multiplexer holds one too, so without being told it would keep the
pane marked as taken, read nothing from it, and the program would block as soon
as the terminal's buffer filled. If the pane was the last one in a session nobody
asked to keep, the session ends with it.

