//! Command help text for the diff pager.

pub(crate) fn command_help() -> String {
    let options = format_help_table([
        (
            "-c, --columns COLUMNS",
            "Minimum terminal width per side before stacking (default: 80; ZPAGER_COLUMNS)",
        ),
        (
            "-w, --width COLUMNS",
            "Cap each pane's width (default: use available width; ZPAGER_WIDTH)",
        ),
        (
            "-n, --no-color",
            "Disable syntax colors in the terminal view",
        ),
        ("-h, --help", "Print this help"),
    ]);
    format!(
        "Page Git output from standard input. Diffs are shown side by side when the terminal is at least twice the configured minimum width plus the center gutter, and stacked old/new otherwise; side-by-side panes use all available width unless capped with -w/--width or ZPAGER_WIDTH. Everything else Git pages (blame, log, grep, word and combined diffs) is shown full width in Git's own colours. Long lines wrap at word boundaries.\n\nUsage: zpager [OPTIONS]\n\nUse `GIT_PAGER=zpager git --paginate diff` to select zpager for one Git\ncommand, or pipe diff output directly with `git diff | zpager`. Output that fits\non one screen is printed directly, like `less -F`; longer output opens the\nscrollable view while Git is still writing it. When standard output is\nredirected, zpager passes the input through unchanged.\n\nOptions:\n{options}\n\nViewer keys:\n  Up/Down or j/k   Scroll one line\n  Page Up/Down     Scroll one page\n  n/p              Jump to the next/previous file\n  Home/End or g/G  Jump to the start/end\n  q or Escape      Quit\n"
    )
}

pub(crate) use zetta_cli_help::format_help_table;
