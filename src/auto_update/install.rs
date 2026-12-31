//! The installation an update replaces: finding it, what it says about itself,
//! and what every way of replacing one shares.
//!
//! How the replacement is made depends on the package the installation came
//! from, and has a module each: [`super::swap`] for a directory that is
//! exchanged as a whole, `deb` for one the system's package manager owns, and
//! `setup` for the Windows installer.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result, bail, ensure};
use semver::Version;
use serde::{Deserialize, Serialize};
use tempfile::TempDir;

use super::manifest::PackageFormat;

// Where the parts of an installation are, from its root. The root is what a
// package replaces: `~/.local/zetta.app` or a Debian package's
// `/usr/lib/zetta`, `Zetta.app`, or the Windows installation directory.
#[cfg(target_os = "linux")]
mod shape {
    pub(crate) const APP_DIRECTORY: &str = "zetta.app";
    pub(super) const EXECUTABLES: &str = "bin";
    pub(crate) const ZETTA: &str = "bin/zetta";
    pub(crate) const ZMUX: &str = "bin/zmux";
    pub(crate) const RELEASE_MARKER: &str = ".zetta-release.json";
}
#[cfg(target_os = "macos")]
mod shape {
    pub(crate) const APP_DIRECTORY: &str = "Zetta.app";
    pub(super) const EXECUTABLES: &str = "Contents/MacOS";
    pub(crate) const ZETTA: &str = "Contents/MacOS/zetta";
    pub(crate) const ZMUX: &str = "Contents/MacOS/zmux";
    // Among the resources, where the bundle's signature covers it.
    pub(crate) const RELEASE_MARKER: &str = "Contents/Resources/.zetta-release.json";
}
#[cfg(windows)]
mod shape {
    pub(crate) const APP_DIRECTORY: &str = "Zetta";
    pub(super) const EXECUTABLES: &str = "";
    pub(crate) const ZETTA: &str = "zetta.exe";
    pub(crate) const RELEASE_MARKER: &str = ".zetta-release.json";
}
/// [`APP_DIRECTORY`] is what a user install's directory is called; `--migrate`
/// only replaces a directory of this name. [`RELEASE_MARKER`] is written by
/// release packaging, never by `make install`: its presence is what makes an
/// installation a release installation the updater may replace.
pub(super) use shape::*;

/// Written by the updater for each release it installs.
pub(super) const UPDATE_STATE: &str = ".zetta-update.json";
const VERSION_CHECK_TIMEOUT: Duration = Duration::from_secs(30);

/// What release packaging records about the package it built.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(super) struct ReleaseMarker {
    pub(super) layout: u32,
    pub(super) channel: String,
    pub(super) target: String,
    pub(super) version: Version,
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct UpdateState {
    sequence: u64,
}

/// The directory this `zetta` runs from, and what it says about itself.
#[derive(Clone, Debug)]
pub(super) struct Installation {
    pub(super) root: PathBuf,
    /// `None` for an installation made by `make install` or by hand.
    pub(super) marker: Option<ReleaseMarker>,
    /// The release sequence it was last updated to; 0 if it never was, or if
    /// a package manager keeps the installation where this user cannot write.
    pub(super) sequence: u64,
}

impl Installation {
    /// The installation the running executable belongs to.
    pub(super) fn current() -> Result<Self> {
        let executable = std::env::current_exe().context("locating the running zetta")?;
        // Links lead to the installation from elsewhere. Windows has none, and
        // canonicalizing there gives a `\\?\` path its installer cannot use.
        #[cfg(unix)]
        let executable = fs::canonicalize(executable).context("locating the running zetta")?;
        let directory = executable
            .parent()
            .context("the running zetta has no parent directory")?;
        ensure!(
            directory.ends_with(EXECUTABLES),
            "{} is not inside an installation's {EXECUTABLES} directory, so there is nothing for zetta update to replace",
            executable.display()
        );
        let root = directory
            .ancestors()
            .nth(Path::new(EXECUTABLES).components().count())
            .context("the installation has no root directory")?
            .to_owned();
        Self::at(root)
    }

    pub(super) fn at(root: PathBuf) -> Result<Self> {
        let marker = read_json::<ReleaseMarker>(&root.join(RELEASE_MARKER))?;
        let mut installation = Self {
            root,
            marker,
            sequence: 0,
        };
        installation.sequence = read_json::<UpdateState>(&installation.state_path()?)?
            .unwrap_or_default()
            .sequence;
        Ok(installation)
    }

    /// The package this installation is replaced with: the kind it came from,
    /// or for one made from source, the kind a user install has.
    pub(super) fn format(&self) -> Result<PackageFormat> {
        match &self.marker {
            Some(marker) => PackageFormat::from_layout(marker.layout).with_context(|| {
                format!(
                    "{} came from a package of layout {}, which this Zetta does not know",
                    self.root.display(),
                    marker.layout
                )
            }),
            None => Ok(if cfg!(windows) {
                PackageFormat::WindowsSetup
            } else if cfg!(target_os = "macos") {
                PackageFormat::AppBundle
            } else {
                PackageFormat::Directory
            }),
        }
    }

    /// Refuses an installation the updater must not replace. A release
    /// installation is replaced only when it was built for `target`; one
    /// without the marker only when `migrate` says to and it has the user
    /// install's shape, so a writable checkout or a package manager's
    /// directory never becomes a release installation by accident.
    pub(super) fn check_replaceable(&self, target: &str, migrate: bool) -> Result<()> {
        match &self.marker {
            Some(marker) => {
                ensure!(
                    marker.target == target,
                    "{} holds a {} release, but this zetta was built for {target}",
                    self.root.display(),
                    marker.target
                );
            }
            None if migrate => {
                ensure!(
                    self.root
                        .file_name()
                        .is_some_and(|name| name == APP_DIRECTORY),
                    "--migrate replaces a user install in a directory named {APP_DIRECTORY}; {} is not one",
                    self.root.display()
                );
            }
            None => bail!(
                "{} was installed from source rather than from a release package, so zetta update leaves it alone.\nUpdate it with `make install`, or run `zetta update --migrate` to replace it with the latest release.",
                self.root.display()
            ),
        }
        // A package manager's files are replaced by the package manager.
        #[cfg(unix)]
        if self.format()? != PackageFormat::Deb {
            let workspace = self.workspace()?;
            rustix::fs::access(workspace, rustix::fs::Access::WRITE_OK).with_context(|| {
                format!(
                    "{} is not writable by you; update this installation the way it was installed",
                    workspace.display()
                )
            })?;
        }
        Ok(())
    }

    /// Where an update keeps what it works with: beside the installation where
    /// the installation is exchanged as a whole, and in it on Windows, whose
    /// installer replaces files in place.
    pub(super) fn workspace(&self) -> Result<&Path> {
        if cfg!(windows) {
            return Ok(&self.root);
        }
        self.root
            .parent()
            .with_context(|| format!("{} has no parent directory", self.root.display()))
    }

    /// Where the sequence last updated to is kept: in the installation, except
    /// that a macOS bundle's signature allows no added files.
    pub(super) fn state_path(&self) -> Result<PathBuf> {
        if cfg!(target_os = "macos") {
            Ok(self
                .workspace()?
                .join(sibling_name(&self.root, "update.json")))
        } else {
            Ok(self.root.join(UPDATE_STATE))
        }
    }

    /// Takes the installation's update lock, or fails at once if another
    /// update holds it. Held until the returned value is dropped.
    pub(super) fn lock(&self) -> Result<InstallLock> {
        let path = self.workspace()?.join(sibling_name(&self.root, "lock"));
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .with_context(|| format!("opening {}", path.display()))?;
        match file.try_lock() {
            Ok(()) => Ok(InstallLock { _file: file }),
            Err(TryLockError::WouldBlock) => {
                bail!(
                    "another zetta update is already updating {}",
                    self.root.display()
                )
            }
            Err(TryLockError::Error(error)) => {
                Err(error).with_context(|| format!("locking {}", path.display()))
            }
        }
    }

    /// Removes the staging directories of updates that did not finish. Run
    /// with the lock held.
    pub(super) fn clear_staging(&self) -> Result<()> {
        let workspace = self.workspace()?;
        let staging_prefix = sibling_name(&self.root, "update-");
        for entry in
            fs::read_dir(workspace).with_context(|| format!("reading {}", workspace.display()))?
        {
            let entry = entry?;
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(&staging_prefix))
            {
                fs::remove_dir_all(entry.path())
                    .with_context(|| format!("removing {}", entry.path().display()))?;
            }
        }
        Ok(())
    }

    /// A staging directory in the workspace, removed when it is dropped. Being
    /// on the installation's filesystem is what lets what is unpacked into it
    /// be renamed into place.
    pub(super) fn staging(&self) -> Result<TempDir> {
        let workspace = self.workspace()?;
        tempfile::Builder::new()
            .prefix(&sibling_name(&self.root, "update-"))
            .tempdir_in(workspace)
            .with_context(|| format!("creating a staging directory in {}", workspace.display()))
    }
}

/// `.zetta.app.SUFFIX` for an installation at `zetta.app`.
pub(super) fn sibling_name(root: &Path, suffix: &str) -> String {
    let name = root
        .file_name()
        .map_or_else(|| APP_DIRECTORY.into(), |name| name.to_string_lossy());
    format!(".{name}.{suffix}")
}

pub(super) struct InstallLock {
    _file: File,
}

/// Records at `path` the release sequence just installed, which the next
/// update refuses to go below.
pub(super) fn record_sequence(path: &Path, sequence: u64) -> Result<()> {
    fs::write(path, serde_json::to_vec(&UpdateState { sequence })?)
        .with_context(|| format!("writing {}", path.display()))
}

/// What a program that failed printed to standard error, to follow its status.
/// The start of it: that is where a missing library is named.
fn printed_errors(stderr: &[u8]) -> String {
    const LINES: usize = 5;
    String::from_utf8_lossy(stderr)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .take(LINES)
        .map(|line| format!("\n  {}", line.trim_end()))
        .collect()
}

/// Runs the installed `zetta --version` and checks it reports `version`: the new
/// generation has to start, not merely exist.
pub(super) fn verify_version(root: &Path, version: &Version) -> Result<()> {
    let zetta = root.join(ZETTA);
    let mut child = Command::new(&zetta)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("starting {}", zetta.display()))?;
    let started = Instant::now();
    while child.try_wait()?.is_none() {
        if started.elapsed() > VERSION_CHECK_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            bail!("{} --version did not finish", zetta.display());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "{} --version failed: {}{}",
        zetta.display(),
        output.status,
        printed_errors(&output.stderr)
    );
    let reported = String::from_utf8_lossy(&output.stdout);
    let first_line = reported.lines().next().unwrap_or_default();
    ensure!(
        first_line
            .strip_prefix("Zetta ")
            .and_then(|reported| Version::parse(reported.trim()).ok())
            .is_some_and(|reported| reported == *version),
        "{} reports {first_line:?}, not Zetta {version}",
        zetta.display()
    );
    Ok(())
}

pub(super) fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .with_context(|| format!("{} is malformed", path.display())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
    }
}

#[cfg(test)]
#[path = "../tests/auto_update/install.rs"]
mod tests;
