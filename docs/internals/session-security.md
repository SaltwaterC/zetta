# Session security

What protecting a background session does and does not guarantee, and how. For
how to use it, see [Background sessions](../background-sessions.md).

## What session protection covers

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

## What disk records do and do not guarantee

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

## The prerequisite: process memory must be protected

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
most derivatives) restricts `ptrace` to descendants. That stops an unrelated
process running as your user from reading Zetta's memory or duplicating its
descriptors with `pidfd_getfd`, so it cannot reach Zetta's terminals. It does not
stop that process from reading `/proc/<pid>/environ` or opening
`/proc/<pid>/fd/N`, but opening a PTY master there creates a new terminal rather
than reaching the existing one. A value of `0` — set by some distributions and by developers
who need unrestricted debuggers — removes that restriction and voids session
protection entirely against any code running as your user. Values of `2` or `3`
are stronger still.

macOS restricts `task_for_pid` to root or specially entitled processes by
default, which provides the equivalent guarantee. Windows does not: a process
running as you may open another of your processes for memory access and for
handle duplication without any additional privilege, so on Windows the
assumption above holds only against code running as a *different* user.

## How the multiplexer knows who is asking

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

## Sessions protected with your key

A session is normally protected by a secret someone chooses and types back in
when they reattach. With
[`sessions.persistence.auto_protect`](../configuration.md#sessions)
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

### Opening a sealed key for a remote host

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

