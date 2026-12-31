# Projects

A project is a directory with its own Zetta settings: theme, profiles, starting
layout, environment and commands. They apply while you're inside it, and your
normal settings return when you leave.

```sh
cd ~/source/my-app
zetta project add
```

That creates `.zetta/config.json` if there isn't one, and registers the project.
Zetta also offers to register a repository that already has that file.

Open a project from the command palette, from the
[sidebar](usage.md#project-sidebar), or with `zetta project open`. `zetta project
remove` unregisters it and keeps the file.

## Settings

Edit them under **Projects** in Settings, or by hand:

```json
{
  "dark_theme": "Solarized Dark",
  "env": { "RUST_LOG": "debug" },
  "initial_split": "three-right",
  "commands": {
    "build": "cargo build",
    "check": { "command": "cargo test", "env": { "CI": "1" } }
  }
}
```

| Setting | |
| --- | --- |
| `theme`, `dark_theme`, `default_tab_icon`, `inactive_pane_opacity` | As in [Configuration](configuration.md#appearance) |
| `default_profile`, `profiles` | As in [Configuration](configuration.md#profiles) |
| `working_directory` | Where tabs start, inside the project. Default: its root |
| `env` | Environment variables for new terminals |
| `commands` | See below |
| `pane_split_templates` | [Pane layouts](pane-templates.md) only this project has |
| `initial_split` | Layout to apply when a tab first enters the project |

Anything you leave out follows your normal settings.
[`project.config.example.json`](../project.config.example.json) has a complete
example.

## Commands

```sh
zetta cmd --list
zetta cmd build -- --release
```

A command runs in the current pane, in your shell, so `$VARIABLES` and pipes work.
Anything after `--` is passed on to it.

**You have to approve them first.** A repository could contain any command, so Zetta
shows **Review and trust** before the first use, and again whenever the commands
change. Commands you edit in Settings are approved when you save.

Approval covers the commands as written, not the scripts they run. Everything else
in the file, including `env` and `initial_split`, applies without asking.

[How approval works](internals/project-approval.md) has the details.

## Worktrees

A worktree made with [`zwt`](worktrees.md) belongs to its main checkout's project,
with no need to register it. If it has its own `.zetta/config.json`, that one is
used.

## WSL

Zetta doesn't look for projects inside WSL. Register them with `zetta project add`.
