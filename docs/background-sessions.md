# Background sessions

Zetta can detach a complete tab while keeping its terminal processes and
scrollback alive. In normal daemon mode, detached sessions can be reconnected
from any Zetta window and survive Zetta closing entirely. `zetta --no-mux` uses
the compatibility owner inside the Zetta process instead: background sessions
still work, but they are not shared with another process and end when that
Zetta process ends. Builds without the Cargo `zmux` feature use that
process-local mode by default; the `--no-mux` option and multiplexer commands
are omitted from those builds.

## Where a session lives

Terminal processes belong to `zmux`, a separate multiplexer that Zetta starts
the first time it needs one. That is what lets a session outlive the window it
was started in — and be attached from another machine through OpenSSH.

While a pane is on screen, `zmux` hands Zetta the terminal itself rather than
copying its output, so an attached pane costs exactly what a locally spawned one
costs. When a tab is detached, Zetta gives the session back, along with a
snapshot of each pane's screen; `zmux` keeps reading the terminals so nothing
blocks, and replays the snapshot and everything since when the session is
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

```sh
zmux list             # the sessions being held
zmux resume SESSION -i PATH # restore a disk record with fresh shells when a Zetta window is available
zmux share SESSION_ID    # make a scoped session shared/joinable
zmux reconnect SESSION_ID # open it in a Zetta window
zmux unshare SESSION_ID  # scope it back to the window that held it
zmux kill SESSION_ID     # end a live session or discard a stale disk record
zmux forget SESSION_ID   # remove a live session or stale disk record
zmux stop             # stop the multiplexer, once nothing is running in it
zmux --upgrade        # replace the multiplexer, keeping its sessions
zmux attach HOST 42   # attach a shared session through OpenSSH
zmux list -H HOST -I  # print remote IDs, one per line
```

Create a session without opening a Zetta window. The shorthand creates one
pane from a host profile; a layout file describes a recursive split tree and
can contain multiple panes:

```sh
zmux profiles --json
zmux create --profile System
zmux create --layout layout.json
zmux create -H HOST --profile System
```

`zmux create` keeps the session in the standalone multiplexer, so a later
`zmux attach` or Zetta remote-session dialog can open it. A remote create
queries the host's available profiles. Remote create, listing, and attach start
the deployed `zmux` daemon on demand when none is reachable. Pass
`--secret-stdin` to read an optional session secret from the first input line
without exposing it in shell history or the process list. `--layout -` reads
the JSON layout from standard input, and therefore cannot be combined with
`--secret-stdin`.

The remote-session dialog's Template selector always starts with **Single pane**,
which uses the selected remote profile. Configured split templates follow it as
alternatives; they remain subject to their existing remote profile validation.
This built-in option is available even when no split templates are configured.

`SESSION_ID` accepts the short numeric session ID when it is unambiguous, and
the stable `PROCESS:RUNNER:SESSION` identifier printed by `zmux list` in every
case. The human-readable list shows both forms for an unambiguous session and
only the full form when numeric IDs conflict. Shell completion offers the
stable form for `share`, `reconnect`, `unshare`, `kill`, and `forget`.

## Attach from another machine

An offered/shared session can be opened through the remote host's normal
OpenSSH destination:

```sh
zetta mux attach HOST SESSION_ID
zetta mux attach -H HOST -p 2222 SESSION_ID
zmux list -H HOST --ids-only
zmux kill -H HOST SESSION_ID
```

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

### Carrying panes over Zosh

By default every pane of a remote session arrives on that one SSH forward,
which means the panes inherit TCP over SSH: a suspended laptop or a changed
network stalls or kills them, and each keystroke waits a round trip. A pane is
a terminal, though, and a terminal is what Mosh carries well. So the panes can
be moved onto Zosh while everything else stays where it is:

```sh
zmux attach HOST 42 --protocol zosh              # hold each link open at 500 ms
zmux attach HOST 42 --protocol zosh --keep-alive=250
zetta mux attach -H HOST -P zosh -k 42
```

The remote-session picker has the same choice, and
`sessions.remote.protocol` sets which one a session starts on.

What moves and what does not:

- **Control stays on SSH.** Listing, attaching, spawning and closing panes,
  layout revisions, exit reports and image paste are framed JSON, and they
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
host new enough to have `relay-pane`; the relay needs a POSIX pty, so a Windows
*host* keeps its panes on SSH. Two costs are worth knowing: there is an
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

Disk retention can temporarily fall back to the configured in-memory screen
when a `github:USER` recipient cannot be resolved because GitHub is
unreachable. The daemon remains the owner, so detached sessions continue to be
available to another Zetta process; the tradeoff is that sessions created while
the fallback is active do not get new encrypted persistence files. Existing
encrypted record files are not rewritten by the fallback (its manifest may be
refreshed to mark them restorable). Zetta retries persistence
in the background after 5, 10, 20, 40, and then 60 seconds, repeating at most
every 60 seconds, and restores disk retention in the same daemon when the
lookup succeeds. Existing disk records remain listed and resumable while the
fallback is active; permanent recipient errors still fail the configuration.

### Protecting a session without a secret

A session is normally protected by a secret someone chooses and types back in
when they reattach. With
[`sessions.persistence.auto_protect`](configuration.md#protecting-sessions-with-your-key-instead-of-a-secret)
the secret is generated instead: a 256-bit key, whose Argon2id verifier gates the
session in the usual way, sealed to the configured recipients as an age v1 file.
Reattaching opens that envelope with the effective identity and presents the
key, so no prompt appears in a window or at a terminal. When
`sessions.persistence.identity` is absent or blank, the effective identity is
the existing `~/.ssh/id_ed25519`, when that file exists.

The envelope travels with the verifier — in the published catalog, and inside the
encrypted record — because a key that could not be recovered after the daemon
restarted would take its session with it. Publishing it costs nothing: it is
ciphertext, and opening it needs the private key. Its presence is what marks a
live session as automatically protected; a disk record additionally carries an
`auto_protected` flag in its manifest, because whether to ask for anything has to
be decided before the record is decrypted.

The multiplexer is unchanged by any of this. It stores the same verifier, checks
the same way, and never receives an identity.

#### Opening a sealed key for a remote host

A sealed key is opened on the machine you attach from, and the key is then sent
to the multiplexer holding the session. For a remote session that multiplexer is
also the one that listed the envelope, so a host holding some other session's
envelope — one sealed to the same recipients — could offer it as its own and be
sent that session's key. The sealed text therefore records which host it belongs
to, and the key is only sent to that host:

- The host is named by its **SSH host keys**. Zetta reads the sealing machine's
  public host keys (`ssh_host_{ed25519,ecdsa,rsa}_key.pub` in `/etc/ssh` or
  `/usr/local/etc/ssh`; `%ProgramData%\ssh` on Windows) and seals their
  fingerprints with the key. The attaching machine asks its own OpenSSH which
  host keys it trusts for the destination you chose (`ssh -G`, then
  `ssh-keygen -F` against the `known_hosts` files it reports — the same entries
  that SSH connection is verified against), and sends the key only if one
  matches. Aliases, IP addresses, `ProxyJump` and forwarded ports all work,
  because they all end at the same host key.
- A mismatch is reported and **nothing is sent**: by the CLI (`zmux attach`,
  `zmux kill`/`forget`/`share`/`unshare` with `-H`) and by the remote-session
  dialog alike.
- What cannot be matched is refused rather than guessed at: a session sealed on
  a machine whose host keys were not readable at those paths, a destination
  trusted only through `@cert-authority` or a `KnownHostsCommand`, and a
  `known_hosts` with no entry for the destination (for example
  `UserKnownHostsFile /dev/null`).
- **Sealed keys from before this binding** carry no host. They still open for
  the machine's own multiplexer (`zmux reconnect`, the local picker, disk
  resume), but are never sent to a remote one. Reattach such a session on its
  own host; sessions protected after updating carry the binding. There is no
  prompt to override this, because nothing would distinguish a legitimate old
  envelope from a substituted one.
- The binding is to a host, not a session. Session IDs are not known when a key
  is sealed, and a session's verifier lives in the multiplexer on its host, so a
  key swapped between two sessions on the bound host only ever reaches the
  process already holding both. Two machines cloned from one image share host
  keys and are one host to this check, as they are to SSH.

The bound text, not just the 256-bit key inside it, is the session's secret, so
the binding cannot be stripped off and the bare key used instead, and a Zetta
from before this change still opens new envelopes.

### SSH identity cipher compatibility

Some OpenSSH versions encrypt private keys with
`aes256-gcm@openssh.com`. The age SSH identity reader that reports
`unknown cipher` accepts `aes256-ctr` (and `aes256-cbc`) instead. Re-encrypt a
copy of the private key so the original remains available as a backup:

```sh
cp -p ~/.ssh/id_ed25519 ~/.ssh/id_ed25519.age
chmod 600 ~/.ssh/id_ed25519.age
ssh-keygen -p -Z aes256-ctr -f ~/.ssh/id_ed25519.age
```

Enter the existing passphrase when prompted, then enter the new passphrase
twice. Keeping the same passphrase is fine. This changes only the private-key
encryption, not the key pair or the SSH recipient, so existing age files remain
decryptable. Use the converted copy for the test:

```sh
age -d -i ~/.ssh/id_ed25519.age session-1.age
```

For a Zetta disk record, use the same path with `zmux resume SESSION -i` or as
the `sessions.persistence.identity` path. If `ssh-keygen` does not offer
`-Z`, convert the copy to legacy PEM instead:

```sh
ssh-keygen -p -m PEM -f ~/.ssh/id_ed25519.age
```

That format uses AES-256-CBC, which is also accepted by the error above. Pass
the private key file, not its `.pub` file, to `age`.

`share` and `reconnect` are deliberately separate actions. `share` changes a
session's scope so any Zetta process may attach it; it does not open a window.
`reconnect` is the action that opens the session in a Zetta window. A scoped
session therefore needs `zmux share SESSION_ID` first, followed by `zmux
reconnect SESSION_ID`. The same commands are available as `zetta mux share`
and `zetta mux reconnect`.

Normal startup requires the multiplexer. If it cannot be started or reached,
Zetta reports the error and does not create a terminal outside daemon ownership.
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

### Stopping the multiplexer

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

### Replacing the multiplexer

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

### How much output is kept

A detached pane is always read — otherwise its program would block once the
terminal's buffer filled — but how much is *kept* is configurable:

| `sessions.retention` | what a reattached pane shows |
| --- | --- |
| `memory` (default) | the screen as it was, plus output since, up to `sessions.ring_bytes` |
| `none` | a cleared screen and whatever the program redraws |
| `disk` | the in-memory screen plus encrypted detached state and scrollback when recipients are configured |

Protection is separate from retention: `sessions.persistence.auto_protect` seals
a session key to the configured recipients under any of these modes, because it
needs the recipients rather than the on-disk records.

Use a post-quantum (`age1pq1…`) recipient for either. With classical
recipients only, what is written can be kept and decrypted later by a quantum
computer, and Zetta warns about it. `zetta mux keygen --output PATH` makes one
without `age` installed; [Configuration](configuration.md) has the details.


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

### Whose a session is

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

## Detach and reconnect

Use `Ctrl-Shift-D` or the archive button beside the new-tab button to detach the
active tab. Its rendered terminal views are destroyed, while `zmux` retains the
live processes, bounded screen/scrollback, and complete tab model, including:

- nested pane splits and the active pane
- minimized and maximized panes
- broadcast-input state
- pane and tab labels

Use `Ctrl-Shift-A` or the reconnect button to restore the only detached session
immediately. When multiple sessions exist, the same control opens a picker.
Select by title, ID, pane count, or foreground application with the arrow keys
and `Enter`, or use the pointer.

The picker includes sessions detached from all Zetta windows in the process,
so a session may be detached in one window and attached in another — and
sessions shared by other processes, which is what makes them attachable here.
It does not include another process's own backgrounded sessions; see "Whose a
session is" above. Detaching the final visible tab creates a fresh tab so the
window remains usable.

## Sharing a tab between windows

Sharing is its own workflow, not a step inside detaching. In normal daemon mode,
use `Ctrl-Shift-B`,
**Share Tab** in the tab's context menu, or **Zetta: Toggle Tab Sharing** in the
command palette. The tab stays exactly where it is — same window, same panes,
still reading its own terminals — and the session becomes visible to other Zetta
windows, which is all that was missing.

From there:

1. Share the tab in the first window, choosing a secret or **No authentication**
   when asked. It now appears in `zmux list` and every
   window's reconnect picker, marked **in use** because a window is still
   showing it.
2. Reconnect that session from a *second* Zetta process, entering the secret if it
   has one. The multiplexer asks the first window to hand its terminals over; it
   snapshots each screen and rejoins — without being asked for the secret, because
   it is answering a handover it was sent, not joining a session — and from then
   on both windows drive the same panes.
3. Anything typed in either window goes to the same shell, and both see all of
   the output.

It has to be a second *process*, not a second window in the same one. The
multiplexer identifies a client by its process, so it recognises a second window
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

## Inspect sessions from the command line

Inspect detached sessions without opening another window:

```sh
zetta mux list
zetta mux list -j # or --json
```

The human-readable listing includes a stable `process:runner:session` ID, saved
split layout, active pane, profile, configured launch command, live foreground
application and full command line, terminal title, working directory, and
whether each pane is starting, running, exited, or failed. A failed pane also
has an `exit:` line describing why Zetta retained it, with an exit code and
child PID when those values are available.

`--json` provides the same catalog as structured, versioned JSON for scripts
and future remote-session tooling. Failed panes include structured exit metadata
such as the source of the report, the classification, and the sanitized
foreground command name. Catalogs written by older schema versions are ignored
until their owning process publishes the current format.

Reconnect a session by its stable ID. Use `share` first if the listing says it
is scoped to another process:

```sh
zetta mux share 12345:7:42
zetta mux reconnect 12345:7:42
# `zmux share` and `zmux reconnect` are equivalent standalone commands.
```

Use the complete `PROCESS:RUNNER:SESSION` ID when more than one process has a
session with the same numeric ID. Reconnecting a protected session prompts for
the secret on the controlling terminal with typed characters masked as `*`.
Ctrl-C cancels the prompt. The secret is read from the prompt rather than a
command-line option, so it is not stored in shell history or exposed in the
process list. When this command runs inside a Zetta terminal, the reconnect is
routed to that terminal's Zetta process and window; an invocation from outside
Zetta uses the available running window.

In a shell launched by `zetta --no-mux`, the local session catalog is still
managed from the CLI:

```sh
zetta mux list
zetta mux reconnect PROCESS:RUNNER:SESSION
```

`share`, `unshare`, `kill`, `forget`, `stop`, and `--upgrade` require a daemon,
so `zetta mux --help` and shell completion omit them in that mode. The same
filter applies to the standalone `zmux` command. A session kept in this mode
remains owned by that Zetta process and cannot be shared with another process.

## Logs

The multiplexer writes warnings to `daemon.log` in its session directory
(`~/.config/zetta/sessions/` on Linux), moving it to `daemon.log.1` once it
reaches 1 MiB, so the two stay under 2 MiB together. It records a viewer
dropped for not reading its pane, a shared stream it ended, and every time a
process asks for a pane another window holds — which is what makes a pane
shared — naming both processes. Zetta's own warnings go to its standard error,
which a desktop session sends to the user journal (`journalctl --user`).

`ZMUX_LOG` and `ZETTA_LOG` set each process's level: `error`, `warn` (the
default), `info`, `debug`, `trace`, or `off`. The multiplexer reads its
variable when it starts, so set it in the environment Zetta is launched from.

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
multiplexer produces: see "Replacing the multiplexer" above.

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

## Closing the last window

Detached sessions belong to the multiplexer, so closing every Zetta window — or
Zetta exiting unexpectedly — leaves them running. Visible tabs close normally
and do not become background sessions implicitly.

Launching `zetta` again finds the multiplexer through an authenticated local
AF_UNIX control socket and offers its sessions through the reconnect action.
`zmux list` (or `zetta mux list`) lists them without opening a window at all,
because the multiplexer publishes the catalog to disk. Use `zmux reconnect` or
`zetta mux reconnect` when you want to open one.

## Session protection

Every action that makes a session reachable beyond the window driving it asks the
same question, in the same dialog: detaching a tab (`Ctrl-Shift-D`), sharing a
tab in normal daemon mode (`Ctrl-Shift-B`), or keeping it running in
`--no-mux` mode (`Ctrl-Shift-B`). Choose **No authentication** — or press Enter
with both fields empty — or enter and confirm a secret.

Protection is per session: unprotected sessions reconnect immediately, while
protected sessions prompt for their secret. It is worth choosing one for a
session whose terminals can do more than whatever might pick it up later, because
what attaches a session gets everything those terminals can already do.

A session that already has a secret is not asked for another: the one it has
stands, whether this window chose it or the multiplexer has been holding it since
before this window attached.

Only a uniquely salted Argon2id verifier is stored, in the multiplexer holding
the session. Zetta hashes the secret and sends only the result, so the secret
itself never crosses the socket. Neither the secret nor the verifier is written
to `config.json`, control JSON, or the session catalog. In disk mode the
verifier, tab state, catalog details, and scrollback are inside age-encrypted
files; the cleartext manifest contains only opaque identifiers, timestamps,
sizes, and protection state. Protected catalog entries expose only a stable ID
and protection flag, so commands, titles, and working directories remain
private. Editing catalog or configuration files cannot replace the live
verifier. Hashing and verification run away from the UI thread, and a failed
attempt is answered after a fixed delay so a weak secret cannot be guessed at
speed.

### What session protection covers

Session protection is intended as a real boundary, including for a session
running a privileged shell. Three properties hold it up.

Reattaching a protected session requires the secret. The process control socket
is mode `0600` in a `0700` directory, and its endpoint token authenticates the
*channel*, not the session. Protected catalog entries reveal only a stable ID
and protection flag; direct pane-state observation and administrative commands
(`kill`, `forget`, `resize`, `close`, and scope changes) require the session
owner or a current holder. On Linux the daemon binds that decision to the
Unix-socket peer PID, so changing only the JSON process-ID field is not enough.
The same goes for every shortcut past the secret: the holder re-attaching while
it hands a pane over, a window reattaching the session it backgrounded, a sole
viewer taking a shared pane's terminal back, and adding a pane to a live
session. Each is granted only to the process the socket vouched for — on
Windows, the one that answered the daemon's attestation challenge — and anyone
else is asked for the secret. Renaming, attention, and silent-mode queries also
skip protected sessions.

The window itself is not a way around this either. `zetta pane`,
`zetta project run`, and `zetta pane wait` act inside the active (or named) tab,
by typing into a pane, opening one beside it, or listing its panes. A protected
tab refuses all of them, from any process: nothing a request can carry proves it
comes from inside the tab (an inherited environment variable can be read from
`/proc` by any process running as you), so the only safe answer is no. Run them
in an unprotected tab instead.

The secret is never stored. Only a uniquely salted Argon2id verifier lives in
the `zmux` daemon's memory during Phase 0–2, and it is never written to
`config.json`, control JSON, or the session catalog. Phase 3 may place the
verifier inside an age-encrypted record, never in cleartext. Editing files on
disk cannot replace it. Protected catalog entries carry only an ID and a
protection flag, so commands, titles, and working directories stay private
while detached.

Wrong secrets are rate limited with an escalating backoff. Each consecutive
failure doubles the window during which that session refuses further attempts,
from one second up to thirty, and a correct secret resets it. Attempts arriving
inside the window are refused without being evaluated and report the same
failure as a wrong secret, so the window cannot be probed. Backoff is per
session, so guessing at one session neither locks you out of another nor
accumulates into shared state. Attempts also serialize through the control
socket, making this a global bound on the guessing rate rather than a
per-connection one.

Each check costs at most one ordinary verification. A verifier is supplied by
whoever protects a session (and by `zmux resume`, from the record it decrypted),
and Argon2 takes its costs from the verifier, so the multiplexer only accepts
Argon2id version 19 with a 16–64 byte salt, a 32-byte hash, and costs no higher
than the ones Zetta writes: 19 MiB, two passes, one lane. Anything else is
refused before it is hashed. Every verifier Zetta has written, including those
in disk records and those handed over by `zmux --upgrade`, uses exactly those
values. A handed-over session whose verifier exceeds them — possible only if an
older multiplexer accepted one — stays protected but cannot be opened with a
secret, rather than failing the upgrade. At most four checks run at once across
every session and disk record, and one at a time per session, so verification
holds at most four times 19 MiB.

Resuming a protected disk record goes through the same checks and the same
escalating backoff. The backoff is the multiplexer's own: a resume request also
reports the failure count and window stored in the record, which can lengthen
the wait but never shorten it. After a wrong secret the new count is written
back into the record, so a restarted multiplexer starts from it — though, since
that count reaches it through the client that decrypted the record, the
multiplexer's own memory of failures is lost with it. This is an online limit
only. The verifier is inside the record, so anyone holding an identity that
decrypts the record can guess against it offline, at their own speed; a typed
secret on a disk record is only as strong as the secret itself.

The executables are part of the boundary too. Zetta starts the `zmux` beside
its own executable, and `zmux --upgrade` runs the image the multiplexer found
at that path when it started — on Unix by re-executing it, on Windows by
starting it beside the old one, with every protected session's verifier handed
to it. Whoever can replace `zetta`, `zmux` or `zmux-pty`, or write to the
directory holding them, therefore runs code inside the boundary at the next
start or upgrade, and session protection cannot stop that. Install them where
only you, or an administrator, can write: not a directory another account can
write to, nor one beneath such a directory. A per-user install under your home
directory or an administrator-owned system directory both qualify.

### What disk records do and do not guarantee

A disk record is several age files: the session's metadata, an authentication
sidecar holding the failed-resume counters written since, the saved screens,
and each pane's scrollback segments. Each file's encrypted contents begin with
a line naming the slot it was written for: what kind of file it is, its record,
its pane and sequence number where those apply, and which write of the record
it belongs to. The sidecar names the metadata file it updates by its SHA-256,
because the multiplexer that writes it cannot decrypt the record. Restoring a
record compares each file with the slot it was read from, and refuses the
record if a file was written for another one: another record's metadata,
sidecar or segments, another pane's or another sequence's segment, one kind of
file in another's place, or saved screens from an earlier write of the same
record. A sidecar written before the current metadata — which a crash can
leave behind — is ignored rather than allowed to replace newer counters.

That stops valid files from being copied or replayed between slots. It does
not authenticate whoever wrote them. age encrypts to a public recipient, and
the recipients are saved beside the records, so any process that can write the
directory can write a new, correctly labelled file for any slot. Nor is the
store protected against rollback: an earlier metadata file together with its
own sidecar and screens is a consistent earlier state, and nothing in a
writable directory can show that it is not the latest. Either needs a trusted
anchor outside the store, which Zetta does not have. The private directory
modes are what keep other accounts out; against code running as you, a record
is confidential, not authentic.

Files written before these labels existed have none, and still load. Their
metadata must still name the record that was asked for. A record is labelled
the next time the multiplexer saves it, but its older scrollback segments are
kept as they were, so copying an *unlabelled* segment between slots goes
undetected until those segments are pruned with their record — after 30 days
at most. A labelled record cannot be resumed by a Zetta from before the
labels.

Decrypted records, identity files and secrets in transit are erased from
memory once they have been used: an identity file as it is read, and an
encrypted one's contents; each decrypted record file, sidecar and sealed key;
a post-quantum identity's encoded text and the file key it unwraps; secrets
typed at a terminal or read from standard input; each request as it is
serialized to be sent to the multiplexer; and the session secret a request
carries, on both sides of the socket. Buffers are sized up front, or grown by
copying into fresh erased memory, so a reallocation does not free an unerased
copy. Some copies are not reached. Inside libraries: age's buffer of plaintext
being encrypted and its X25519 and SSH identities' own key handling, the
post-quantum key's parse on `hpke`'s stack, `serde_json`'s scratch buffer for
an escaped string, and the standard input buffer. Outside them: the
read-ahead buffer a connection receives requests into, and the kernel's socket
buffers. What a restored record turns into — terminal screens,
tab state, the verifier — is ordinary memory. Erasing narrows what a later
look at memory finds; it does not protect a secret from anything that can read
the process while the secret is in use, which is the subject of the next
section.

### The prerequisite: process memory must be protected

There is one assumption underneath all of the above, and it is worth checking
rather than assuming.

A detached session's terminals are ordinary PTYs whose master file descriptors
belong to the `zmux` process. Any process able to read that process's memory or
open its file descriptors can talk to those terminals directly, without ever
presenting the secret. The same is true of Zetta itself while a session is
attached, since it is holding those descriptors then. If the session runs a root shell, that is a privilege
escalation, and no amount of authentication inside Zetta can prevent it.

On Linux, the setting that governs this is the Yama LSM:

```sh
sysctl kernel.yama.ptrace_scope
```

A value of `1` or higher is required. `1` (the default on Debian, Ubuntu, and
most derivatives) restricts `ptrace` to descendants, which also gates
`/proc/<pid>/fd`, so an unrelated process running as your user cannot reach
Zetta's terminals. A value of `0` — set by some distributions and by developers
who need unrestricted debuggers — removes that restriction and voids session
protection entirely against any code running as your user. Values of `2` or `3`
are stronger still.

macOS restricts `task_for_pid` to root or specially entitled processes by
default, which provides the equivalent guarantee. Windows does not: a process
running as you may open another of your processes for memory access and for
handle duplication without any additional privilege, so on Windows the
assumption above holds only against code running as a *different* user.

### How the multiplexer knows who is asking

Session protection distinguishes the window that owns a session from every other
process, so it needs an answer to "which process is on the other end of this
connection" that the other end cannot choose for itself. The endpoint token
cannot supply it: the token authenticates the channel, and every process running
as you can read it.

On Linux, macOS and FreeBSD the kernel answers, about the socket itself —
`SO_PEERCRED`, `LOCAL_PEERPID` and `LOCAL_PEERCRED` respectively. Windows has no
such call for `AF_UNIX`, and nothing the peer sends can substitute: any of your
processes can open another and duplicate that one's handles, so a handle
*arriving* from the peer shows only that the peer could open something. What
only the named process can do is read a handle that exists in its own table, so
the multiplexer writes a nonce into a pipe, duplicates the read end into the
process the connection claims to be, and asks for the nonce back. An impostor is
handed a handle valid only inside its victim.

Where no answer is available, protected-session controls — detach, kill, forget,
resize, scope changes and pane-state observation — are refused rather than
granted on the strength of a claim. Note what this does and does not buy on
Windows: it closes the impersonation route through the multiplexer's own
protocol, while the paragraph above still applies, so same-user code there can
reach a session's terminals by other means regardless.

Two things remain outside the boundary on every platform. Root can always read
any process, so protection is against other unprivileged code, not against a
compromised superuser. And a privileged shell survives detachment as a running
process: if you would not leave it running unattended in a `screen` or `tmux`
session, session protection does not change that calculation — it narrows who
can pick it back up.

## Automatically background a tab

With `zetta --no-mux`, use `Ctrl-Shift-B` or **Zetta: Toggle Auto Background
Tab** in the command palette to keep a tab running when the tab or its window
closes. **Keep running** keeps the session in the same Zetta process without
sharing. Normal daemon launches expose **Share Tab** on `Ctrl-Shift-B` instead;
it keeps the tab joinable while visible and hands it back to zmux when the tab
or its window closes. This setting is separate from the visual `Pin Tab`
action, which only keeps a tab at the leading edge of the current tab bar.

Enabling the toggle asks for reattachment authentication immediately, in the same
dialog detaching and sharing use: select **No authentication**, or enter and
confirm a secret. A session that already has one is not asked again. Tabs with
**Keep running** enabled move to the background automatically on close; their
tab-bar pin indicator refers to that session policy, not to visual tab pinning.
