//! Replacing a Windows installation, by running the release's own installer
//! without its windows.
//!
//! The installer renames files that are in use out of the way rather than
//! writing over them, so the `zetta` running this update can wait for it, and
//! no helper has to outlive it. It also puts the old files back if it fails.
//! It is downloaded into the installation directory, not `%TEMP%`: that is
//! this user's alone, while others may be allowed to write in `%TEMP%` and
//! could swap the file between its check and its start.

use std::{
    ffi::OsString,
    fs,
    path::Path,
    process::{Command, Stdio},
};

use anyhow::{Context as _, Result, bail};

use super::install::{Installation, record_sequence, verify_version};
use super::manifest::{Package, Release};

/// How much of a failed installer's log is shown.
const LOG_LINES: usize = 25;

pub(super) fn install(
    installation: &Installation,
    package: &Package,
    release: &Release,
) -> Result<()> {
    let _lock = installation.lock()?;
    installation.clear_staging()?;
    let staging = installation.staging()?;
    let installer = staging.path().join("zetta-setup.exe");
    let log = staging.path().join("setup.log");
    super::download(package, &installer)?;
    println!("Installing...");
    let status = Command::new(&installer)
        .args(arguments(&installation.root, &log))
        .stdin(Stdio::null())
        .status()
        .with_context(|| format!("starting {}", installer.display()))?;
    if !status.success() {
        let log = fs::read(&log).unwrap_or_default();
        bail!(
            "the installer failed ({status}). The end of its log:\n{}",
            last_lines(&String::from_utf8_lossy(&log), LOG_LINES)
        );
    }
    verify_version(&installation.root, &release.version)?;
    record_sequence(&installation.state_path()?, release.sequence)?;
    println!(
        "Installed Zetta {} in {}.",
        release.version,
        installation.root.display()
    );
    Ok(())
}

/// Inno Setup's options for an installation nobody is asked anything about.
fn arguments(root: &Path, log: &Path) -> Vec<OsString> {
    let with_path = |option: &str, path: &Path| {
        let mut argument = OsString::from(option);
        argument.push(path);
        argument
    };
    vec![
        "/VERYSILENT".into(),
        "/SUPPRESSMSGBOXES".into(),
        "/NORESTART".into(),
        "/SP-".into(),
        with_path("/DIR=", root),
        with_path("/LOG=", log),
    ]
}

fn last_lines(text: &str, count: usize) -> String {
    let lines = text.lines().collect::<Vec<_>>();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

#[cfg(test)]
#[path = "../tests/auto_update/setup.rs"]
mod tests;
