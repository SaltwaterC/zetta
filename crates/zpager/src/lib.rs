//! Terminal pager for what Git pages: diffs side by side, and everything else —
//! `blame`, `log`, `grep`, word and combined diffs — as Git coloured it.

mod args;
mod diff_document;
mod help;
mod hunk;
mod input;
mod layout;
mod text;
mod view;

use anyhow::{Context as _, Result, bail};
use std::ffi::OsString;
use std::io::{self, IsTerminal as _};

/// Runs `zpager` with the supplied process arguments.
pub fn run<I>(arguments: I) -> Result<()>
where
    I: IntoIterator<Item = OsString>,
{
    match args::parse(arguments.into_iter().collect())? {
        args::ParsedArgs::Help => {
            println!("{}", help::command_help());
            Ok(())
        }
        args::ParsedArgs::Options(options) => {
            if io::stdin().is_terminal() {
                bail!(
                    "expected diff text on standard input; try `git diff | zpager` or `GIT_PAGER=zpager git --paginate diff`"
                );
            }
            if !io::stdout().is_terminal() {
                io::copy(&mut io::stdin().lock(), &mut io::stdout().lock())
                    .context("failed to pass diff text to standard output")?;
                return Ok(());
            }
            let input = input::spawn(io::stdin())?;
            view::run(
                input,
                view::ViewOptions {
                    color: options.color,
                    columns: options.columns,
                    width: options.width,
                },
            )
        }
    }
}

/// Entry point shared by the standalone tool build and root package binary.
pub fn cli_main() {
    if let Err(error) = run(std::env::args_os().skip(1)) {
        eprintln!("zpager: {error:#}");
        std::process::exit(1);
    }
}
