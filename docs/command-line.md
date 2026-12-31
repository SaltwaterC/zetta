# Controlling Zetta from the command line

Everything here has more options: add `--help` to any command. With
[shell integration](shell-integration.md) on, names complete with `Tab`.

## Opening windows and tabs

```sh
zetta                              # open Zetta, or bring its window forward
zetta --new-window                 # always open another window
zetta --profile "Fish"             # start with a profile
zetta --split quarters             # start with a pane layout
zetta --command npm run dev        # run a command in a new tab
zetta --geometry 132x43            # open at an exact size
```

`--command` (`-e`) takes the rest of the line, so put it last. `zetta splits`
lists the layouts.

Add `--theme "NAME"` to `--profile` to try a theme for that launch only.

To change the pane you're in instead of opening a window, use `--replace-pane`:

```sh
zetta --replace-pane --split quarters
zetta --replace-pane --profile "Bash"
```

For benchmarks that need an exact cell size too, see
[Performance](performance.md#matching-benchmark-geometry).

## Panes

Run a command in a new pane, an existing one, or
[stacked](usage.md#running-commands-in-extra-panes) on one:

```sh
zetta pane --direction right --label api -- npm run dev
zetta pane --pane api -- make test
zetta pane --pane api --stack -- tail -f server.log
zetta pane --list
```

Put the command after `--`. Without `--pane` it goes to the current pane. Labels
must match exactly, including case. Add `--overlay TEXT` to label a new pane on
screen.

### Waiting for other panes

Run something once commands in other panes have succeeded:

```sh
zetta pane wait api,db -- npm run integration
```

It waits for each pane's current command, or its next one if it's idle; a result
from before the wait doesn't count. Add `--allow-failure` to go ahead even if one
fails.

This needs shell integration in the panes you wait for. If a pane is refused as a
dependency, restart its shell.

## Looks

These change what's on screen now, and aren't saved:

```sh
zetta theme pane "Solarized Dark"
zetta theme tab "One Light"
zetta overlay PRODUCTION --color red
zetta tabicon server
```

Undo any of them with `--reset`. `zetta theme pane --list` and
`zetta tabicon --list` show the names you can use.

`zetta tabicon` waits until the icon has changed. In a prompt or hook, add
`--queue` so it returns at once.

`zetta attention "Build finished"` puts a badge on the tab it runs in. See
[Notifications](tools.md#desktop-notifications).

## Profiles

```sh
zetta profile list
zetta profile default "Fish"
zetta profile theme "Fish" "One Light"
zetta profile disable "Bash"
zetta profile add "Login Zsh" --program /bin/zsh --arg -l
```

These edit your configuration, and Zetta picks the change up straight away.
[Configuration](configuration.md#profiles) explains the settings.

## Projects

```sh
zetta project add [PATH]
zetta project open [PATH]
zetta cmd --list
zetta cmd build -- --release
```

See [Projects](projects.md).

## Terminal size

```sh
zetta terminal-size                          # print columns and rows
zetta terminal-size --json
zetta terminal-size --resize --columns 120   # resize this pane
```

Printing works in any terminal; resizing only in Zetta.
