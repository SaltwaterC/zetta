# Shell integration internals

What the generated scripts do and how Zetta decides which reports to trust. For
how to enable it, see [Shell integration](../shell-integration.md).

## Loading

Initialization loads a small startup payload. Completion implementations load
once, on the first completion request, and serve that same request immediately.
The first request pays for generation and evaluation; Zsh also runs `compinit`
then if completion has not already been initialized. Subsequent requests reuse
the implementation while profiles, themes, panes, and sessions refresh as needed.
Failed generation and empty output can retry on the next request. Repeated
initialization preserves the installed lifecycle hooks and loaded completions.

PowerShell checks commands on `PATH` and commands already loaded in the shell
before adding the optional `vi` and `mosh` shortcuts. These checks do not scan
or import unrelated modules during startup. Import a module providing either
command before initializing Zetta if you want that module's command instead.

`zetta init SHELL --completions` (short alias `-c`) emits only completion code
and requires an explicit shell. Existing startup-file commands stay the same.

Measure optimized builds with `python3 scripts/benchmark-shell-integration.py
--binary target/release/zetta --output artifacts/shell-integration-performance.json`.
The portable benchmark records startup and completion sizes, generation,
evaluation, first completion, subsequent completion, and initialization plus
first completion separately. Its programmatic fixed `init` completion probe excludes
interactive display latency. The Windows process-accounting benchmark remains
available in `scripts/benchmark-shell-startup.ps1`.

## Which executable a command uses

The `zetta` function uses the executable that owns the current terminal for
commands that need to reach its running process: plain launches,
`--new-window`, `--command`, `--replace-pane`, `pane`, `cmd NAME`, attention
and notification commands, theme and overlay changes, tab-icon changes
(including `tabicon --reset`),
project `open`/`add`/`remove`, and profile mutations. Standalone commands use
the first `zetta` executable on `PATH`, including `vi`/`edit`, initialization,
completion catalogs, benchmarks, `mux`, terminal-size, project and profile
lists, CLI services, and worktree operations. The standalone route always
uses `command zetta`, so it bypasses the function itself.

`ZETTA_HOST_EXECUTABLE` remains available for the owner route. It is used only
when it names an executable file; if the owning binary has been removed (for
example, while an application is being replaced), owner commands fall back to
`command zetta` as well. Native Bash, Zsh, and Fish terminals load the
integration with `command zetta init ...`, so a stale owner path cannot prevent
shell startup.

## Completion sources

When no real command, alias, function, or builtin named mosh exists, the
integration defines a mosh function that runs zetta mosh. Existing Mosh
installations are left unchanged. The wrapper completes Mosh options and
SSH targets from the existing SSH configuration helper; zosh completion
offers the full Mosh option surface and SSH targets as well. The SSH targets
are offered first, together with the option surface, on the host prompt;
once a host has been typed, nothing further is completed, because everything
after it is sent to the Mosh server as its remote command.

For remote `attach` and stream-safe administration, target completion reads
only local `Host` aliases and patterns from `~/.ssh/config`. After a target is
selected, completion runs `ssh -T -o BatchMode=yes -o ConnectTimeout=3 TARGET
zmux list --ids-only` only when the session-ID argument is being completed; it
does not contact remote hosts while an ordinary prompt is rendered. An optional
`--port`/`-p` is included in that bounded lookup, and the returned IDs are
filtered by the current completion prefix.

Profile administration uses the non-GUI endpoint too. `zetta profile list`
supplies root `--profile`/`-p` and the `disable`, `enable`, `theme`, `dark-theme`, `icon`,
`default`, and `remove` profile arguments. `zetta profile themes` supplies
theme values for `profile theme`, `profile dark-theme`, `profile add --theme`,
`profile add --dark-theme`, and root `--theme`/`-t`. `profile icon` and
`profile add --icon` complete the fixed
values `auto`, `zetta`, `bash`, `zsh`, and `fish`.
If a `-c`/`--config` value is present in the command line, completion passes it
through to both endpoints. Endpoint output is processed one line at a time,
so names containing spaces or quotes remain single completion candidates.

## Markers and the nonce

When run from MSYS2 or Cygwin on Windows, Zetta resolves its Unix-style `$HOME`
with `cygpath` before writing `.bashrc` or `.zshrc`, including for installations
outside their conventional roots. Cygwin profiles also install session-local
prompt and foreground-command hooks for Bash, Zsh, Fish, and Nushell; these
hooks report `zetta-cwd;<nonce>:` and `zetta-cmd;<nonce>:` markers without changing the
user's shell startup files. Native editor dispatch uses `cygpath` for Cygwin paths.

The foreground-command marker is title text, so anything printed into the pane
— a remote host's output, `cat` of a file — can produce one. Image paste acts
on it (it opens an SSH side connection with the options the marker names), so
every shell Zetta starts gets a random nonce in
`__ZETTA_COMMAND_MARKER_NONCE`, and only a marker carrying it is acted on.
The hooks move the nonce into a shell variable and unset it, so programs the
pane runs do not inherit it, and it is outside the `ZETTA_` prefix that shared
sessions and a `SendEnv ZETTA_*` would carry elsewhere. A marker without the
nonce still updates the tab title. A pane reattached from the multiplexer has
no nonce its window knows, so image paste there uses the native shortcut (or,
on WSL, stages the image in the distribution) rather than SSH. Even an
authenticated marker is not run as written: the SSH executable is the
environment's own, and its options are rebuilt from an allowlist that refuses
`ProxyCommand`, `LocalCommand`, `KnownHostsCommand`, `Include`, `-F`, `-I` and
`-E`, among others.

The lifecycle markers behind `zetta pane wait` are title text too, so they
carry the same nonce: `zetta-event;<nonce>:command-finished:<status>`. Only a
marker with the pane's own nonce can start or finish a command a wait depends
on. One printed by anything else — `cat` of a file, a remote host, a shell
nested inside the pane, which does not inherit the nonce — is ignored once the
pane's shell has reported with it. A pane whose shell never does — one started
by an older Zetta, a multiplexer pane this window joined or reattached after a
restart, whose window never knew its nonce, or one whose rc file loads an older
`zetta` from `PATH` — cannot be a dependency: a wait on it fails with a message saying so, rather than trusting
the report or waiting forever. Restart that pane's shell from this Zetta to
use it again. A pane this window adds to a shared session is not one of
those: the window draws the nonce and sends it with the pane's request to the
multiplexer, which starts the shell with it, so waits on it work as on a local
pane — including on a remote host whose shell loads the integration. The
command a restored pane offers at its prompt likewise comes only from an
authenticated start.

The working-directory marker carries the nonce as well:
`zetta-cwd;<nonce>:<path>`. Only that form moves the directory Zetta acts on —
where a new pane, split, tab, command or stacked pane starts, what **Start HTTP
Server** and **Start TFTP Server** serve, and which registered project a pane
enters (entering one applies that project's initial split). Once the pane's
shell has reported a directory with its nonce, nothing printed afterwards
changes it. The untokened `zetta-cwd:` form, and a report with any other
nonce, still update what the window shows: a remote host's shell reports its
directory that way, and such a report can take a pane out of a project, but
never into one. A pane whose shell has not reported with its nonce falls back
to the foreground process's directory, as the operating system reports it;
without that, a file server serves Zetta's own directory. The tab title stays
unauthenticated. The nonce protects against bytes printed into the pane, not
against a program the pane runs — anything that can read the shell's
environment can learn it.

The Zsh integration also marks where each prompt starts and where each command
starts, with the standard OSC 133 `A` and `C` sequences. Zsh draws its whole
prompt again when the pane is resized, and it finds the old prompt by moving
up as many rows as it drew it on. While the shell is at its prompt, Zetta
therefore leaves the prompt's rows as they are when the pane changes width.
Rows that no longer fit are cut off rather than wrapped onto another row, and
wrapped rows are not joined back together. Output above the prompt still
reflows. Without the marks, every narrowing left a copy of a full-width prompt
line (one with a right-aligned `RPROMPT`, for instance) above the redrawn one.
Fish 4 sends the same marks itself. The Bash and PowerShell integrations do
not send them, because cutting off a prompt row is safe only for a shell that
draws all of it again. The marks carry no
nonce: text printed into the pane can forge one, but all it can do is stop the
rows below it being rewrapped at the next resize.

## Agent hooks in this repository

The repository's `.codex/hooks.json` uses `ai_open_ai` while Codex is idle,
`ai_open_ai_compat` during a regular turn, and `ai_open_ai_gpt_sub` during a
planning turn. When running Codex in multiple Zetta tabs, launch each session
with `codex --no-daemon`, or resume it with `codex resume --no-daemon`.
Codex's shared app-server daemon runs hooks with its own startup environment,
so it can retain an old `ZETTA_PROCESS_ID` and give every session the same
`ZETTA_ATTENTION_ID`. Restarting only the CLI does not refresh those values.
The installed Codex 0.159.2 CLI's `--no-daemon` option uses a server belonging
to that CLI, even when the shared daemon is already running, so each hook
inherits its originating tab's identity.

The Windows validation stop hook writes a timing log for each run under
`artifacts/agent-stop-hooks/`. The log records toolchain setup, lint, tests,
build, notification, and exit status, with a progress entry every 30 seconds
while a Make target is running. These files help locate an automatic timeout
even when the hook runner does not show the captured output. Each target's full
stdout and stderr go to a neighbouring `*.output.log` file; the runner receives
progress messages and the final JSON result.

On Windows the hook starts Make at BelowNormal priority, inherited by its
children. The Cargo wrapper uses the same priority for manual validation runs.
