# Shell integration

Run this once in the shell you use:

```sh
zetta init
```

It adds one line to your shell's startup file; open a new shell to use it. Bash,
Zsh, Fish and PowerShell are supported.

## What it adds

- **Completion** for `zetta` and all its tools, including your profiles, themes,
  layouts, sessions and SSH hosts.
- **Automatic directory changes** for [`zwt`](worktrees.md).
- **Tracking** that [`zetta pane wait`](command-line.md#waiting-for-other-panes)
  relies on.
- **Shortcuts**, where you don't already have a command of that name:

| Command | Runs |
| --- | --- |
| `zvi` | Zetta's `vi`, always |
| `vi` | Zetta's `vi`, if you have no other |
| `mosh` | [`zosh`](remote.md#remote-shells-with-zosh), if you have no other |
| `pbcopy`, `pbpaste` | `zcopy` and `zpaste`, except on macOS. These replace any you have |

It also sets `GIT_PAGER` to [`zpager`](tools.md#git-diff-pager), and `EDITOR` to
Zetta's `vi` if you haven't set one.

## Adding it by hand

| Shell | File | Line |
| --- | --- | --- |
| Bash | `~/.bashrc` | `eval "$(zetta init bash)"` |
| Zsh | `~/.zshrc` | `eval "$(zetta init zsh)"` |
| Fish | `~/.config/fish/config.fish` | `zetta init fish \| source` |
| PowerShell | `$PROFILE` | `zetta init powershell \| Out-String \| Invoke-Expression` |

To try it in the current shell only, run the line instead of saving it.

PowerShell 5.1 and 7 both work. If a PowerShell module gives you your own `vi` or
`mosh`, import it before Zetta's line.

[Shell integration internals](internals/shell-integration.md) explains what the
scripts do.
