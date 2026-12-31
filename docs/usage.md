# Using Zetta

`Ctrl-Shift-P` opens the command palette, which lists every action with its
shortcut. If you remember one key, make it that one. The full list is in
[Keyboard shortcuts](shortcuts.md).

Shortcuts here are for Linux and Windows. On macOS, use `Cmd` wherever this page
says `Alt`.

## Tabs

Open a tab with `Ctrl-Shift-T`. It starts in the current pane's directory, using
your default profile. To use another profile, pick it from the **Profile** menu
or press `Ctrl-Shift-1` to `Ctrl-Shift-9`.

- **Rename:** `Ctrl-Shift-R`, or double-click the tab. An empty name goes back
  to the automatic one.
- **Change the icon:** `Ctrl-Shift-Y`.
- **Reorder:** `Ctrl-Shift-G`, then `Left` and `Right`. Press `Ctrl-Shift-G`
  again to finish.
- **Pin:** right-click the tab and choose **Pin Tab**. Pinned tabs shrink to an
  icon at the start of the bar, until you close the window.
- **Keep it for later:** `Ctrl-Shift-D` detaches it. See
  [Background sessions](background-sessions.md).

A stripe along a tab's bottom edge means it is running on
[another machine](remote.md).

## Panes

Split with `Ctrl-Shift-E` (right) or `Ctrl-Shift-O` (down), and move between
panes with `Alt-Arrow`. A new pane keeps the current directory and profile.

| To | Press |
| --- | --- |
| Maximize or restore | `Shift-Escape` |
| Resize | `Ctrl-Shift-J`, then arrows; or drag the gap between panes |
| Move | `Alt-Shift-M`, then arrows; or drag one pane onto another |
| Rotate the layout | `Alt-Shift-L` / `Alt-Shift-K` |
| Minimize | `Alt-Shift-Down` |
| Restore a minimized pane | `Alt-Shift-Left` / `Right` to choose, then `Alt-Shift-Up` |
| Label | `Alt-Shift-R` |
| Close | `Alt-Shift-X` |
| Type into every pane of the tab | `Ctrl-Shift-I` |

While resizing or moving, typing doesn't reach the terminal. Press the same
shortcut again to finish.

If a program leaves a pane in a bad state, such as a locked keyboard, right-click
it and choose **Reset**.

To open several panes at once, use a [pane layout](pane-templates.md).

### Themes and overlays

`Alt-Shift-T` changes the theme of one pane. **Change Tab Theme**, in the command
palette, does the whole tab. **Set Pane Overlay**, in the right-click menu, puts
large see-through text over a pane, such as `PRODUCTION`.

These are for telling terminals apart. They last until you close the pane or tab,
or reload the configuration, and are never saved to your settings.

## Running commands in extra panes

**The same command in several places.** `Ctrl-Shift-M` opens a prompt that fills
in every combination and gives each its own pane. This opens four:

```sh
ssh {{dev,prod}}-{{eu,us}}.example.com
```

`Tab` completes programs, paths and the hosts in your `~/.ssh/config`.

**One command stacked on a pane.** `Alt-Shift-N` runs a command inside the current
pane, with your shell folded to a single row above it. Switch between them with
`Alt-Shift-[` and `Alt-Shift-]`. A finished command keeps its output and exit
status until you close it.

Both can be scripted, with [`zetta pane`](command-line.md#panes).

## Project sidebar

`Ctrl-Shift-Z` opens a sidebar that sorts tabs into groups. Choosing a group shows
only its tabs; the others keep running.

- **Main** holds tabs that belong to no project.
- **Your own groups** are added with the **+** on the Main row. Removing one
  moves its tabs to Main.
- **Projects** and their Git worktrees get a group each. See
  [Projects](projects.md).

`Ctrl-Shift-]` and `Ctrl-Shift-[` step through the groups that have tabs. To move
a tab to another group, right-click it and choose **Move Tab to Group…**.

You can also create, sync, integrate and discard
[worktrees](worktrees.md#from-the-sidebar) from here.

Your own groups last until the window closes. A detached tab comes back to its
project's group if all its panes are in that project, and otherwise to Main. To
do without the sidebar, turn off **Show project sidebar** in Settings.

## Copy and paste

- Selecting text copies it. `Ctrl-C` copies too, but only when something is
  selected; otherwise it interrupts, as usual.
- `Ctrl-V` and right-click paste. `Ctrl-Alt-V` pastes without the surrounding
  whitespace.
- `Shift`-right-click always opens the menu.

To keep the mouse away from the clipboard, turn off **Mouse clipboard** in
Settings.

Pasting an image works too, including into WSL and over `ssh`. For a program that
can't see your clipboard, Zetta copies the image across and pastes its path. See
[Images and the clipboard](remote.md#images-and-the-clipboard).

## Search and scrollback

`Alt-Shift-F` searches the current pane, and `Ctrl-Shift-F` every pane in the tab.
`Enter` goes to the next match, `Shift-Enter` to the previous one.

Matches appear as they are found, newest first. A `+` after the count means older
output is still being searched.

- `Alt-Shift-V` opens the pane's whole scrollback in your editor.
- `Alt-Shift-S` saves it to a file.

## Opening files from the terminal

`Ctrl-click` a path or link to open it (`Cmd-click` on macOS). Add `Shift` to open
a path in `$EDITOR`, in the same pane. If `EDITOR` isn't set, Zetta uses its
built-in `vi`.

`zetta vi FILE` runs that editor directly. It highlights Bash, C, C++, CSS, diffs,
commit messages, Go, JSON, Makefiles, Markdown, Python, Rust, TOML, TypeScript,
TSX and YAML.

## Notifications and silence

A program can mark its tab with a badge or show a desktop notification; clicking
the notification takes you to the tab. See
[Notifications](tools.md#desktop-notifications).

`Ctrl-Shift-S` silences bells and notification sounds everywhere. **Tab Silent
Mode**, in a tab's right-click menu, silences one tab. Badges and notifications
still appear.

## Default terminal

**Set as Default Terminal**, in the application menu, makes Zetta the terminal
your desktop opens. On macOS this includes opening shell scripts from Finder.
Zetta always asks before running one.
