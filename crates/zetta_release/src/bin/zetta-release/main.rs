//! `zetta-release`: creates release signing keys, signs `zetta-update.json`
//! for a release's packages, checks a signed one, and assembles the update site
//! that serves them. The release workflow runs
//! it; it is not part of a Zetta package.

use std::process::ExitCode;

mod args;
mod commands;
#[cfg(unix)]
#[path = "private_file/unix.rs"]
mod private_file;
#[cfg(not(unix))]
#[path = "private_file/other.rs"]
mod private_file;
mod site;

use args::Command;

fn main() -> ExitCode {
    let arguments = match std::env::args_os()
        .skip(1)
        .map(|argument| {
            argument
                .into_string()
                .map_err(|argument| anyhow::anyhow!("{argument:?} is not UTF-8"))
        })
        .collect::<anyhow::Result<Vec<_>>>()
    {
        Ok(arguments) => arguments,
        Err(error) => return fail(&error),
    };
    let result = args::parse(arguments).and_then(|command| match command {
        Command::Help(text) => {
            print!("{text}");
            Ok(())
        }
        Command::Keygen(args) => commands::keygen(&args),
        Command::Sign(args) => commands::sign(&args),
        Command::Verify(args) => commands::verify(&args),
        Command::Site(args) => site::assemble(&args),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&error),
    }
}

fn fail(error: &anyhow::Error) -> ExitCode {
    eprintln!("zetta-release: {error:#}");
    ExitCode::FAILURE
}
