//! Replacing an installation that came from the Debian package.
//!
//! Its files are root's and dpkg's, so the updater only downloads and verifies
//! the package; `apt-get` installs it, through `sudo` in a terminal or `pkexec`
//! where there is none. The privileged command is printed, and names a file in
//! a directory only this user can write.

use std::{
    ffi::OsStr,
    io::{self, IsTerminal as _},
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context as _, Result, bail, ensure};

use super::install::{Installation, verify_version};
use super::manifest::{Package, Release};

/// What runs a command as root, if anything has to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Elevation {
    /// This is root already.
    None,
    Sudo,
    Pkexec,
}

pub(super) fn install(
    installation: &Installation,
    package: &Package,
    release: &Release,
) -> Result<()> {
    let elevation = elevation(
        rustix::process::geteuid().is_root(),
        io::stdin().is_terminal(),
        |program| find_program(program).is_some(),
    )?;
    let staging = tempfile::Builder::new()
        .prefix("zetta-update-")
        .tempdir()
        .context("creating a download directory")?;
    let path = staging.path().join("zetta.deb");
    super::download(package, &path)?;

    let mut command = install_command(elevation, &path);
    println!("Running: {}", display_command(&command));
    let status = command
        .status()
        .with_context(|| format!("starting {}", command.get_program().display()))?;
    ensure!(
        status.success(),
        "installing the package failed: {status}; the installed version is unchanged unless the output above says otherwise"
    );
    verify_version(&installation.root, &release.version)?;
    println!(
        "Installed Zetta {} in {}.",
        release.version,
        installation.root.display()
    );
    Ok(())
}

fn elevation(
    is_root: bool,
    has_terminal: bool,
    is_installed: impl Fn(&str) -> bool,
) -> Result<Elevation> {
    if is_root {
        return Ok(Elevation::None);
    }
    // `sudo` asks for the password on the terminal, `pkexec` in a dialog.
    if has_terminal && is_installed("sudo") {
        return Ok(Elevation::Sudo);
    }
    if is_installed("pkexec") {
        return Ok(Elevation::Pkexec);
    }
    bail!(
        "Zetta was installed from a Debian package, which only root can replace; run `sudo zetta update` in a terminal"
    )
}

/// `apt-get` rather than `dpkg`, so that a release that needs another library
/// brings it along.
fn install_command(elevation: Elevation, package: &Path) -> Command {
    let mut command = match elevation {
        Elevation::None => Command::new("apt-get"),
        Elevation::Sudo | Elevation::Pkexec => {
            let mut command = Command::new(if elevation == Elevation::Sudo {
                "sudo"
            } else {
                "pkexec"
            });
            command.arg("apt-get");
            command
        }
    };
    command.args(["install", "--yes"]).arg(package);
    command
}

fn display_command(command: &Command) -> String {
    std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(OsStr::to_string_lossy)
        .collect::<Vec<_>>()
        .join(" ")
}

fn find_program(program: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|directory| directory.join(program))
        .find(|path| path.is_file())
}

#[cfg(test)]
#[path = "../tests/auto_update/deb.rs"]
mod tests;
