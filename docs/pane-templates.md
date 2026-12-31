# Pane layouts

A layout, or *pane split template*, splits a pane into several at once, and can
start a program in each.

Four are built in:

| Name | Layout |
| --- | --- |
| `quarters` | Two by two |
| `four-vertical` | Four columns |
| `three-right` | One on the left, two stacked on the right |
| `three-left` | Two stacked on the left, one on the right |

Apply one from the command palette, or start with it: `zetta --split quarters`.
Your current terminal becomes the top-left pane.

## Making your own

Use the **Templates** page in Settings, which has a visual editor, or write them in
`config.json`:

```json
{
  "pane_split_templates": {
    "web-app": {
      "env": { "NODE_ENV": "development" },
      "layout": {
        "vertical": [
          { "label": "editor" },
          {
            "horizontal": [
              {
                "label": "server",
                "stack": [{ "program": "npm", "args": ["run", "dev"] }]
              },
              { "label": "db", "command": { "program": "psql", "args": ["app"] } }
            ]
          }
        ]
      }
    }
  }
}
```

`vertical` puts two things side by side; `horizontal` puts one above the other. Each
takes exactly two, and either can be another split. Everything else is a pane:

| Field | |
| --- | --- |
| `label` | Lowercase words joined by hyphens, such as `api-logs` |
| `profile` | Which profile to use; by default, the current pane's |
| `command` | A program to run instead of a shell. Can't be used with `profile` |
| `stack` | Commands to run [stacked](usage.md#running-commands-in-extra-panes) on the pane, keeping its shell |
| `theme`, `dark_theme` | For this pane only |
| `env` | Environment variables; these win over the template's own `env` |
| `overlay` | Text over the pane: `text`, and optionally `size`, `opacity` and `color` |

Give a program and its arguments separately, as above: `"npm run dev"` as one
string doesn't work.

A layout has 2 to 64 panes, and a tab can hold 64 terminals in total. Naming yours
after a built-in one replaces it.

To give a layout a shortcut, see
[Keyboard shortcuts](configuration.md#keyboard-shortcuts). For one that only a
single project has, put it in the [project's settings](projects.md#settings).
