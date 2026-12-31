# Remote sessions and Zosh

How remote panes travel, what the bundled Zosh adds to Mosh, and how images and
clipboard text cross. For how to use them, see [Remote work](../remote.md); for
the wire format, [the Zosh protocol note](../../crates/zosh/PROTOCOL.md).

## Session connections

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

`HOST` is passed to OpenSSH unchanged, so aliases, `user@host`, the SSH agent,
`ProxyJump`, and `ControlMaster` settings from `~/.ssh/config` continue to
apply. `ssh -T -N -L` normally keeps one stream-local forward alive for all
panes. With agent forwarding enabled, the same connection also keeps a remote
session channel open and publishes its forwarded agent at the stable socket
name inherited by daemon-owned shells. The remote daemon must expose its Unix
socket to the SSH account and the SSH server must allow stream-local forwarding
(`AllowStreamLocalForwarding`). The remote `zmux` must speak the same mux,
endpoint, and process-control compatibility versions; Zetta queries it with
`zmux endpoint --json` before forwarding.

A tab attached to a remote daemon is marked in the tab bar: it carries a
coloured stripe along its lower edge, its tooltip names the SSH destination
below the tab title, and that destination heads the tab's context menu. A remote
tab that has scrolled into a left or right overflow menu carries a server icon
there instead of the stripe. The marking follows the tab, not the active pane,
because every pane in a tab belongs to the same session.

A remote tab is outside every project registered on the viewing machine. Its
saved and live working directories remain available for titles and for new
remote splits to inherit, but they never select a local project or trigger a
project import offer, initial split, profile, command, environment, or launch
directory. With no session-scoped override, terminal and window chrome use the
viewer's application theme, and the tab uses the viewer's configured default
icon. Explicit pane/tab themes and explicit or hidden tab icons still follow
the shared session. This display-time fallback does not write one viewer's
local theme or default icon into the shared session.

## Panes over Zosh

  continue to travel over the stream-local forward.
- **Each pane gets its own Mosh link.** Mosh carries one terminal, so Zetta
  bootstraps one `zosh-server` per pane — the same way `zosh HOST` does,
  through SSH — running `zmux relay-pane SESSION PANE` on the far side. That
  relay is the multiplexer's viewer for the pane: it writes the pane's retained
  output into its own terminal, copies bytes both ways, and turns its
  `SIGWINCH` into the pane's resize, reported at the session's current geometry
  revision. Splitting a pane later brings up another link the same way, so a
  tab never has half its panes on one transport and half on the other.
- **A protected session's secret travels inside the link**, never in the remote
  command line, which every account on that host can read.
- **A link nobody answers ends after a day.** Each pane's `zosh-server` is
  started with `MOSH_SERVER_NETWORK_TMOUT` set to 24 hours, so a window that
  went without shutting its links down — a crash, a lost laptop — does not
  leave servers and relays running on the host for good. The pane itself lives
  in the multiplexer and is unaffected; after a longer absence, attach the
  session again to bring up fresh links. The `zosh` command keeps Mosh's
  default of waiting indefinitely.
- **Agent forwarding stays with the pane transport.** With `--forward-agent`,
  the relay publishes Zosh's negotiated private agent socket at the stable name
  the daemon put in the pane shell's environment. A pane created by an older
  `zmux` build must be recreated once to inherit that name.
- **Titles cross, so the working directory does.** Zetta's shell integration
  reports a pane's directory as a window title, and a title is terminal state
  that a screen diff does not carry; the bundled `zosh-server` restates it in
  the state it sends, so a Zosh pane tracks its directory exactly as an SSH one
  does. Splitting such a pane starts the new one in the directory the pane is
  actually in: this window sends the directory it was told about, and when it
  has not been told — a remote host without shell integration — it sends
  nothing and the remote daemon inherits from the pane being split, which it
  can read because it is that process's parent.
- **Falling back is automatic, and marked.** A host with no usable Mosh
  server, no `zmux` on the path its shell resolves, or a Mosh server that never
  answers within fifteen seconds attaches that pane over the SSH byte stream.
  The session still opens. A notice says why when it happens, and the pane
  keeps a small **SSH** chip in its bottom-left corner for as long as it is
  shown — hover it for the reason — since a pane on SSH stalls with the forward
  while its neighbours roam.

The requirements are the ones `zosh` already has, plus a `zmux` on the remote
host new enough to have `relay-pane`. Two costs are worth knowing: there is an
emulator on each end of the link, so a Zosh pane has Mosh's scrollback fidelity
rather than a byte stream's, and the size the multiplexer arbitrates between
viewers reaches the relay rather than this window — a second, smaller viewer
resizes the remote program but not this pane's grid.

Remote panes are shared byte streams. They never receive a Unix descriptor or
Windows handle, cannot take an exclusive grant, and remain live-only in Zetta:
closing their tab disconnects that viewer but does not issue a remote
`ClosePane`, while local background/detach actions report that the tab cannot be
stored locally. Remote administration is limited to stream-safe list, attach,
input, resize, pane state, share/unshare, kill, and forget operations. A
protected session still needs its existing session secret (or the configured
age identity for automatic protection); SSH authentication alone is not a
session authorization.

With disk retention, zmux list also shows opaque restorable records. They
contain only an ID, timestamps, byte sizes, and protection state until an age
identity decrypts the record. zmux resume SESSION -i PATH accepts repeatable
identity files; the effective configured identity is used by the Zetta picker,
and by `zmux resume` and `zmux reconnect`. When
`sessions.persistence.identity` is absent or blank, an existing
`~/.ssh/id_ed25519` is used as the default age identity. An explicit
`--identity` adds to the configured/default identity rather than replacing it.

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
## Zosh and stock Mosh

If the local machine rejects Zosh's UDP sends before the server first replies,
Zosh reports the destination and original socket error. Established sessions
keep retrying through temporary network failures so roaming still works.

If an established Zosh pane connection fails, its terminal shows the connection
error after the last received output. Abnormal pane process exits are recorded
in `daemon.log` in the server's Zetta session directory, with the session, pane,
process ID and raw exit status. Set `ZMUX_LOG=info` before starting the daemon
to record clean process exits as well.

Pass `-k`/`--keep-alive` when a link's WiFi power management stalls an idle
session: it holds the connection to a packet in each direction every 500 ms
(`--keep-alive=MS` to choose another interval) instead of Mosh's three-second
heartbeat, and costs nothing while the session is busy. It works against an
unmodified `mosh-server`, which answers each keep-alive within 100 ms; with the
bundled server the remote side also holds up its own half on the same interval,
which is what is needed when the machine with unreliable power management is the
remote one. [The protocol note](../../crates/zosh/PROTOCOL.md) covers the wire format
and how to prove it is working on a real link.
The Zosh client and bundled Rust server support repeated-character (REP)
updates, including repeated spaces used to align full-screen applications.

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
session; [the protocol note](../../crates/zosh/PROTOCOL.md) specifies the wire
format and what each pairing does.

Zosh intentionally defaults to `--no-init`, unlike stock `mosh`: it keeps the
current terminal screen and its scrollback instead of entering an alternate
screen. Use `zosh --init USER@HOST` when the stock Mosh terminal behavior is
required. With the bundled Rust server or the
[upstream server patch](../../crates/zosh/server/README.md), Zosh honors a shell's
explicit clear-scrollback request (`CSI 3 J`) and redraws the current screen.
Existing shell widgets work unchanged, regardless of their bindings. This is
an extension to stock Mosh: the unmodified server discards the request, so
this feature requires a server carrying the extension on the remote host as
well as the updated local client.

## Resizing without losing content

The bundled Rust server had a platform-independent destructive resize.
`TerminalState::resize` called vt100's fixed-grid `set_size`: `Row::resize`
discarded right-hand cells, and the row vector discarded bottom rows.
Growing the pane again could not restore either. Splitting a session pane
exercises this path because its Mosh resize also resizes the server's emulator.

The same emulator serves plain Zosh, independently of zmux. Windows uses
ConPTY between the relay and server, while Unix uses a PTY; both feed this
emulator and both went through the destructive operation. SSH session panes
bypass this emulator, and zmux's retained Alacritty grid already reflows.
This identifies a shared Zosh defect; it does not establish that every
possible Windows console application preserves its own output on resize.

The fix gives the authoritative server an explicit normal-screen reflow.
It preserves hard line breaks, soft wraps, attributes, wide and combining
characters, and cursor placement. Rows displaced above the smaller screen
enter the existing acknowledged scrollback transport. The client reconstructs
those rows before repainting, because its previous protocol grid and the
physical terminal can have different contents after resizing. Alternate screens
and partial scroll regions retain fixed-coordinate behavior for applications
that redraw themselves. Protocol replicas retain the ordinary resize and use
the server's authoritative repaint.

Regression coverage includes width and height reductions, shrink/grow cycles,
pending wraps, Unicode and attributes, the scrollback acknowledgement boundary,
and server-to-client-to-display preservation. A live UDP loopback test runs a
plain shell that prints once and does not redraw after resizing, through the
same repaint function used by standalone Zosh and embedded pane sessions.
The existing end-to-end relay suite checks the multiplexer transport separately.

Both the client and remote server need updating. Old servers have already
discarded the missing cells before the client receives a screen state.
Stock external Mosh servers are not changed by this patch.

The resize work is linear in the cells being reflowed, carried history being
normalized to the final width, and the resulting rows; it runs only when
geometry changes. Ordinary output, input and frame diffing
gain no new loops or allocations. The existing bounded eviction queue and
scrollback budget still apply. A graphical rendering benchmark is not needed
to establish this resize-only cost.

Validation on macOS includes the root suite, vt100 and zosh suites, live UDP
interoperability tests, all five end-to-end relay tests, and Clippy. Reinstating
the old server resize makes the new content-preservation regression fail at
"resize must carry history". Repeated resizes before a frame are also covered,
including a final width of one column and widening after an earlier shrink.
The Windows cross-check could not run because `x86_64-pc-windows-gnu` is not
installed. No native Windows host was exercised, so ConPTY-specific runtime
behavior still needs validation there.

## Pasting images

Pasting while the clipboard holds an image sends the terminal application the
image, not a description of it. What that means depends on where the pane's
process is running, because a program on another machine cannot read this
desktop's clipboard:

- A **native local** pane receives the native image-paste chord, so a terminal
  application reads the clipboard itself, as it would under any terminal.
- A **WSL profile on Windows** writes the image into a private temporary
  directory inside that profile's distribution and pastes its Linux path.
  This lets applications such as Codex use the Windows clipboard image without
  reading the Linux clipboard. The profile's distribution and user are
  preserved, and staged images are removed when the pane closes.
- A pane running **`ssh`** gets the image uploaded over a second, batch-mode SSH
  connection to the same target, into a private temporary directory there. What
  is pasted is the remote path. The directory is removed when the pane closes.
- A pane running **`mosh`** — or the bundled `zosh` launcher — is handled the
  same way, through the SSH command and target the Mosh session was
  bootstrapped with. Mosh's own `-p`/`--port` selects the server's UDP port and
  has no bearing on the upload. The bundled `zosh` is launcher and client in one
  process, so its command line is read directly. Upstream Mosh replaces its
  launcher with `mosh-client` and keeps the original command line only as the
  display string it builds for `ps`; Zetta reads that too, but because Mosh
  joins the launcher's arguments with spaces, a quoted `--ssh` value cannot be
  recovered from it. Such a session either uploads over a plain `ssh` to the
  same target or, where the target itself cannot be trusted, falls back to the
  native chord rather than guessing at a host.
- A pane in a **[remote session](../background-sessions.md)** uploads through the
  session multiplexer itself, so the image is written on the session's host and
  the pasted path is the one that host's processes can open. Staged images are
  removed with the session.

Images are converted to PNG before they are sent, and the payload is bounded.
SVG clipboard content is not a raster image and is not uploaded. When an upload
fails, the pane reports why rather than pasting anything.

## Remote clipboard

In a local Zetta shell, the native helpers use the local clipboard. In an
interactive SSH or zosh pane, they first probe the Zetta window displaying
that pane. A backend-free helper also probes in a Zetta-managed shared pane.
`zcopy` then copies to that window's clipboard. `zpaste`
reads it only after **Allow Remote Clipboard Paste** is enabled in the tab
menu or command palette. The switch starts off and is cleared when the tab
closes or detaches. Copying is permitted until **Allow Remote Clipboard Copy**
is turned off in the same places; that switch also covers OSC 52 clipboard
writes from the tab's panes, and is back on when the tab closes or detaches.
Turning either switch off ends the transfers of that kind already in progress:
a paste stops sending and its captured clipboard is erased, and a copy is
discarded before it reaches the clipboard. A disabled read or a failed
transfer exits with an error; a channel that does not answer within three
seconds makes a helper with a local backend use that machine's clipboard.
Transfers stop after 30 seconds without a response. Clipboard text has no
protocol size limit; data travels in 32 KiB chunks through the controlling
terminal, separate from stdin and stdout, so pipelines work. A remote command
needs a TTY (`ssh -t` for a one-shot command).

Remote `zcopy` and `zpaste` requests are delivered only to the window viewing
the pane. In a shared pane, `zmux` forwards a request when exactly one viewer
is attached; with multiple viewers it returns an ambiguity error. Requests are
removed before output is retained, so reattaching never replays a clipboard
operation. Each viewer controls its own **Allow Remote Clipboard Paste** and
**Allow Remote Clipboard Copy** switches; another viewer never inherits them,
and detaching resets them (paste off, copy on).

## SSH agents and WSL

`wslx` hands every argument to `wsl.exe` and exits with its status. When
`SSH_AUTH_SOCK` names a pipe and the arguments start a session (rather than,
say, `--list` or `--shutdown`), it first starts a small relay in the same
distribution as the same user, then starts the session with `SSH_AUTH_SOCK`
pointing at the relay's Unix socket. The socket lives in a directory only
that user can open and is removed when the session ends.

The relay is a static Linux binary carried inside `wslx.exe` for x86-64 and
Arm64 distributions. The first session of each Zetta build copies it to
`~/.cache/zetta/wslx` inside the distribution; nothing needs to be installed
there. If the relay cannot start, `wslx` says why and starts the session
without an agent. When `SSH_AUTH_SOCK` is unset or is not a pipe, `wslx`
behaves exactly like `wsl`.
