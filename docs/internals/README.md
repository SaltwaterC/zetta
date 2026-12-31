# Internals

How the harder parts of Zetta work, and why. None of this is needed to use it.

- [The session multiplexer](multiplexer.md): holding, sharing, resuming and
  upgrading sessions
- [Session security](session-security.md): what protection covers, and what it
  relies on
- [Remote sessions and Zosh](remote-sessions.md): connections, fallbacks,
  scrollback, image paste
- [Shell integration](shell-integration.md): completion sources, and which
  shell reports are trusted
- [Project command approval](project-approval.md): when a project's commands may
  run
- [Building and installing](installation.md): what `make install` changes on
  each system
- [Finding shells](profile-discovery.md): Homebrew, MSYS2, Cygwin and WSL
- [Automatic updates](auto-update.md): the original design, and what changed

Elsewhere: [Architecture](../ARCHITECTURE.md) maps `src/`,
[the Zosh protocol note](../../crates/zosh/PROTOCOL.md) covers its wire format,
and [the Windows console server](../../crates/console-server/README.md) covers
the default Windows console backend.
