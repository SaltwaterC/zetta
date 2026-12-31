# Configuration

Press `Ctrl-,` for Settings. Everything there can also be set in a file:

| | Linux and macOS | Windows |
| --- | --- | --- |
| Settings | `~/.config/zetta/config.json` | `%APPDATA%\Zetta\config.json` |
| Shortcuts | `~/.config/zetta/keymap.json` | `%APPDATA%\Zetta\keymap.json` |
| Themes | `~/.config/zetta/themes` | `%APPDATA%\Zetta\themes` |

Saving in Settings applies changes at once. After editing a file by hand, press
`Ctrl-Alt-R` (`Ctrl-Cmd-R` on macOS); open terminals carry on. If a file has a
mistake, Zetta says so and starts with safe defaults.

[`config.example.json`](../config.example.json) and
[`keymap.example.json`](../keymap.example.json) are good starting points. To use
other files, start Zetta with `--config PATH` or `--keymap PATH`.

## Appearance

| Setting | Default | |
| --- | --- | --- |
| `theme` | `"One Light"` | Used when your system is in light mode |
| `dark_theme` | `"One Dark"` | Used when your system is in dark mode |
| `terminal_font_family` | `"MesloLGS NF"` | Bundled, with prompt symbols; any installed font works |
| `terminal_font_size` | the theme's | 6 to 100 |
| `inactive_pane_opacity` | `0.8` | 0 to 1; 1 doesn't dim |
| `default_tab_icon` | `"terminal"` | An icon name, or `null` for none |
| `compact_mode` | `false` | Puts tabs in the title bar |
| `hide_pane_size` | `true` | Pane size in the title bar |
| `hide_title_bar_labels` | `false` | |
| `hide_title_bar_buttons` | `false` | |
| `hide_title_bar_menus` | `true` | macOS only |
| `hide_project_sidebar` | `false` | Also turns off tab groups |
| `pane_controls_position` | `"right"` | Or `"left"` |
| `pane_controls_hidden_by_default` | `false` | |

### Themes

Any [Zed](https://zed.dev) theme works. Install one from **Themes** in Settings, or
put its JSON file in the themes folder. One Light, One Dark, Solarized Light and
Solarized Dark are among those included; `zetta profile themes` lists them all.

## Behaviour

| Setting | Default | |
| --- | --- | --- |
| `max_scroll_history_lines` | unlimited | Uses memory as it grows. 0 turns scrollback off. Applies to new tabs |
| `mouse_clipboard` | `true` | Selecting copies, right-click pastes |
| `check_for_updates` | `true` | See [Updating](installation.md#updating) |
| `http_server_port` | `8000` | For the [HTTP server](tools.md#http-server) |
| `tftp_server_port` | `69` | For the [TFTP server](tools.md#tftp) |

## New tabs

| Setting | Default | |
| --- | --- | --- |
| `default_profile` | `"System"` | |
| `new_tab_profile` | `"default"` | `"inherit"` uses the current tab's profile |
| `working_directory` | home | Where the first tab starts |
| `working_directory_scope` | `"tab"` | What starts in the current directory: `"tab"` for new tabs and panes, `"pane"` for panes only, `"none"` for neither |

## Profiles

A profile is a shell or program that Zetta can open. Zetta finds your installed
shells, including those from Homebrew, WSL, MSYS2 and Cygwin. To change one of
these, use its exact name:

```json
{
  "default_profile": "Fish (Homebrew)",
  "profiles": [
    { "name": "Fish (Homebrew)", "theme": "Solarized Light", "dark_theme": "Solarized Dark" },
    { "name": "Bash", "hidden": true },
    { "name": "Login Zsh", "program": "/bin/zsh", "args": ["-l"], "icon": "zsh" }
  ]
}
```

| Field | |
| --- | --- |
| `name` | Matching a found shell changes it; anything else adds a profile |
| `program`, `args` | What to run. Needed unless `name` is a shell Zetta found on this machine |
| `theme`, `dark_theme` | For this profile only |
| `icon` | `"auto"`, `"zetta"`, `"bash"`, `"zsh"` or `"fish"` |
| `hidden` | Leaves it out of the menu; you can still use it by name |

`zetta profile` does [the same from the command line](command-line.md#profiles).

**MSYS2 or Cygwin not showing up?** One unpacked into `C:\msys64` or `C:\cygwin64`
by hand is skipped if other accounts can change it. See
[Finding shells](internals/profile-discovery.md).

### Windows console

`windows_console_backend` is `"console-server"` by default, Zetta's own and the
faster one. If a program misbehaves, set it to `"conpty"` to use Microsoft's,
either for everything or on one profile. It applies to new panes.

## Sessions

These control [background sessions](background-sessions.md).

```json
{
  "sessions": {
    "retention": "disk",
    "persistence": {
      "recipients": ["age1pq1..."],
      "identity": "~/.config/zetta/age-identity.txt",
      "auto_protect": true
    }
  }
}
```

| Setting | Default | |
| --- | --- | --- |
| `retention` | `"memory"` | What a detached pane keeps: `"memory"` its screen and recent output, `"none"` nothing, `"disk"` also an encrypted copy that survives a restart |
| `ring_bytes` | `262144` | Memory per pane for that output, 4096 to 67108864 |
| `persistence.recipients` | none | Keys to encrypt to. Without any, nothing is written to disk |
| `persistence.identity` | `~/.ssh/id_ed25519`, if it exists | The matching private key |
| `persistence.auto_protect` | `false` | Protects every detached or shared session with your key, so you never type a secret |

**Which key.** Use one made by `zetta mux keygen --output PATH`: it is safe against
future quantum computers. Zetta also accepts other age keys, SSH keys, and
`github:USER` for that account's SSH keys. Zetta warns you if you use only those,
because a copy taken today could be decrypted later. The two kinds can't be mixed.

**Back up the identity.** Sessions saved or protected with a key you've lost can't
be recovered.

### Remote sessions

Defaults for [remote sessions](remote.md#remote-sessions), under
`sessions.remote`:

| Setting | Default | |
| --- | --- | --- |
| `protocol` | `"ssh"` | `"zosh"` for panes that survive bad networks |
| `keep_alive_ms` | `null` | 20 to 3000; try 500 if idle panes stall on Wi-Fi |
| `forward_agent` | `false` | Lets programs on the remote machine use your SSH agent |

## Keyboard shortcuts

Change them under Keymap in Settings, or in `keymap.json`, which uses Zed's format:

```json
[
  {
    "context": "Zetta > Terminal",
    "use_key_equivalents": true,
    "bindings": {
      "ctrl-alt-shift-up": "zetta::SplitHorizontalUp",
      "alt-shift-q": ["zetta::ApplyPaneSplitTemplate", { "name": "quarters" }]
    }
  }
]
```

Keep the context as `Zetta > Terminal`, so yours win over the defaults. Write
shifted number and bracket keys as you press them, such as `ctrl-shift-1`. The
defaults are in [Keyboard shortcuts](shortcuts.md).

## Pane layouts

`pane_split_templates` holds your own [pane layouts](pane-templates.md).
