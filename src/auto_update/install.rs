//! The installation an update replaces: finding it, unpacking a verified
//! package beside it, and swapping the two directories.
//!
//! A Linux user install is one self-contained directory, `~/.local/zetta.app`,
//! that everything outside it (the `~/.local/bin` links, the desktop entry)
//! names by path. Replacing that directory as a whole therefore updates every
//! entry point at once, and leaves running processes on the files they already
//! opened. The new generation is unpacked inside a staging directory on the
//! same filesystem and exchanged with the installed one in a single
//! `renameat2(RENAME_EXCHANGE)`, so there is no moment at which the
//! installation is missing. The old generation is kept beside it until the
//! next update.

use std::{
    collections::HashSet,
    fs::{self, File},
    io,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result, bail, ensure};
use async_compression::futures::bufread::GzipDecoder;
use async_tar::{Archive, EntryType};
use futures::{
    StreamExt as _,
    io::{AllowStdIo, BufReader},
};
use rustix::fs::{Access, CWD, FlockOperation, RenameFlags, access, flock, renameat_with};
use semver::Version;
use serde::{Deserialize, Serialize};
use tempfile::TempDir;

use super::manifest::{PACKAGE_LAYOUT, STABLE_CHANNEL};

/// What a release package's top-level directory is called, and what a user
/// install's directory is called; `--migrate` only replaces a directory of
/// this name.
pub(super) const APP_DIRECTORY: &str = "zetta.app";
/// Written by release packaging, never by `make install`: its presence is
/// what makes an installation a release installation the updater may replace.
pub(super) const RELEASE_MARKER: &str = ".zetta-release.json";
/// Written by the updater into each generation it activates.
const UPDATE_STATE: &str = ".zetta-update.json";
/// Ceiling on what a package may unpack to. The compressed download is bounded
/// by the size the manifest signs; gzip can expand far beyond it.
const MAX_UNPACKED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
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
#[derive(Debug)]
pub(super) struct Installation {
    pub(super) root: PathBuf,
    /// `None` for an installation made by `make install` or by hand.
    pub(super) marker: Option<ReleaseMarker>,
    /// The release sequence it was last updated to; 0 if it never was.
    pub(super) sequence: u64,
}

impl Installation {
    /// The installation the running executable belongs to: `ROOT/bin/zetta`.
    pub(super) fn current() -> Result<Self> {
        let executable = std::env::current_exe()
            .and_then(fs::canonicalize)
            .context("locating the running zetta executable")?;
        let bin = executable
            .parent()
            .filter(|bin| bin.file_name().is_some_and(|name| name == "bin"))
            .with_context(|| {
                format!(
                    "{} is not inside an installation's bin directory, so there is nothing for zetta update to replace",
                    executable.display()
                )
            })?;
        let root = bin
            .parent()
            .context("the bin directory has no parent")?
            .to_owned();
        Self::at(root)
    }

    pub(super) fn at(root: PathBuf) -> Result<Self> {
        let marker = read_json::<ReleaseMarker>(&root.join(RELEASE_MARKER))?;
        let sequence = read_json::<UpdateState>(&root.join(UPDATE_STATE))?
            .unwrap_or_default()
            .sequence;
        Ok(Self {
            root,
            marker,
            sequence,
        })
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
        let parent = self.parent()?;
        access(parent, Access::WRITE_OK).with_context(|| {
            format!(
                "{} is not writable by you; update this installation the way it was installed",
                parent.display()
            )
        })?;
        Ok(())
    }

    fn parent(&self) -> Result<&Path> {
        self.root
            .parent()
            .with_context(|| format!("{} has no parent directory", self.root.display()))
    }

    /// Where the generation this update replaces is kept.
    pub(super) fn previous_path(&self) -> Result<PathBuf> {
        Ok(self.parent()?.join(sibling_name(&self.root, "previous")))
    }

    /// Takes the installation's update lock, or fails at once if another
    /// update holds it. Held until the returned value is dropped.
    pub(super) fn lock(&self) -> Result<InstallLock> {
        let path = self.parent()?.join(sibling_name(&self.root, "lock"));
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .with_context(|| format!("opening {}", path.display()))?;
        match flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(InstallLock { _file: file }),
            Err(rustix::io::Errno::WOULDBLOCK) => {
                bail!(
                    "another zetta update is already updating {}",
                    self.root.display()
                )
            }
            Err(error) => {
                Err(io::Error::from(error)).with_context(|| format!("locking {}", path.display()))
            }
        }
    }

    /// Removes what an update interrupted by a crash left behind: staging
    /// directories, and (from the non-atomic swap) an installation moved
    /// aside but not back. Run with the lock held.
    pub(super) fn recover(&self) -> Result<()> {
        let parent = self.parent()?;
        let swap = parent.join(sibling_name(&self.root, "swap"));
        if !self.root.exists() && swap.exists() {
            fs::rename(&swap, &self.root).with_context(|| {
                format!("restoring {} from {}", self.root.display(), swap.display())
            })?;
        }
        let staging_prefix = sibling_name(&self.root, "update-");
        for entry in
            fs::read_dir(parent).with_context(|| format!("reading {}", parent.display()))?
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

    /// A staging directory beside the installation, on the same filesystem so
    /// the generation unpacked into it can be renamed into place.
    pub(super) fn staging(&self) -> Result<Staging> {
        let parent = self.parent()?;
        let directory = tempfile::Builder::new()
            .prefix(&sibling_name(&self.root, "update-"))
            .tempdir_in(parent)
            .with_context(|| format!("creating a staging directory in {}", parent.display()))?;
        Ok(Staging { directory })
    }
}

/// `.zetta.app.SUFFIX` for an installation at `zetta.app`.
fn sibling_name(root: &Path, suffix: &str) -> String {
    let name = root
        .file_name()
        .map_or_else(|| APP_DIRECTORY.into(), |name| name.to_string_lossy());
    format!(".{name}.{suffix}")
}

pub(super) struct InstallLock {
    _file: File,
}

pub(super) struct Staging {
    directory: TempDir,
}

impl Staging {
    pub(super) fn directory(&self) -> &Path {
        self.directory.path()
    }

    pub(super) fn package_path(&self) -> PathBuf {
        self.directory.path().join("package.tar.gz")
    }

    pub(super) fn generation(&self) -> PathBuf {
        self.directory.path().join(APP_DIRECTORY)
    }
}

/// Unpacks `archive` into `destination`, refusing anything a release package
/// never contains: a path outside `zetta.app/`, a link or device, the same
/// path twice, or more than [`MAX_UNPACKED_BYTES`].
pub(super) async fn unpack(archive: &Path, destination: &Path) -> Result<()> {
    let file = File::open(archive).with_context(|| format!("opening {}", archive.display()))?;
    let decoder = GzipDecoder::new(BufReader::new(AllowStdIo::new(file)));
    let mut entries = Archive::new(decoder)
        .entries()
        .context("reading the package")?;
    let mut seen = HashSet::new();
    let mut unpacked = 0u64;
    while let Some(entry) = entries.next().await {
        let mut entry = entry.context("reading the package")?;
        // `async-tar`'s path type depends on its runtime feature; take the
        // bytes rather than the type.
        let path = PathBuf::from(entry.path().context("reading a package path")?.as_os_str());
        check_entry_path(&path)?;
        let entry_type = entry.header().entry_type();
        ensure!(
            matches!(entry_type, EntryType::Regular | EntryType::Directory),
            "the package holds {} as a {entry_type:?}; release packages hold only files and directories",
            path.display()
        );
        ensure!(
            seen.insert(path.clone()),
            "the package holds {} twice",
            path.display()
        );
        unpacked += entry
            .header()
            .size()
            .context("reading a package entry size")?;
        ensure!(
            unpacked <= MAX_UNPACKED_BYTES,
            "the package unpacks to more than {MAX_UNPACKED_BYTES} bytes"
        );
        let written = entry
            .unpack_in(destination)
            .await
            .with_context(|| format!("unpacking {}", path.display()))?;
        ensure!(
            written,
            "the package path {} was not unpacked",
            path.display()
        );
    }
    Ok(())
}

fn check_entry_path(path: &Path) -> Result<()> {
    let mut components = path.components();
    ensure!(
        components.next() == Some(Component::Normal(APP_DIRECTORY.as_ref())),
        "the package holds {}, outside {APP_DIRECTORY}/",
        path.display()
    );
    ensure!(
        components.all(|component| matches!(component, Component::Normal(_))),
        "the package path {} is not a plain relative path",
        path.display()
    );
    Ok(())
}

/// Checks an unpacked generation is the package the manifest described:
/// built for `target`, of `version`, in a layout this updater activates.
pub(super) fn check_generation(generation: &Path, target: &str, version: &Version) -> Result<()> {
    let marker = read_json::<ReleaseMarker>(&generation.join(RELEASE_MARKER))?
        .context("the package has no release marker")?;
    ensure!(
        marker.layout == PACKAGE_LAYOUT,
        "the package is layout {}, not {PACKAGE_LAYOUT}",
        marker.layout
    );
    ensure!(
        marker.channel == STABLE_CHANNEL,
        "the package is for the {:?} channel",
        marker.channel
    );
    ensure!(
        marker.target == target,
        "the package was built for {}, not {target}",
        marker.target
    );
    ensure!(
        marker.version == *version,
        "the package is version {}, but the manifest says {version}",
        marker.version
    );
    let zetta = generation.join("bin/zetta");
    access(&zetta, Access::EXEC_OK)
        .with_context(|| format!("the package has no executable {}", zetta.display()))?;
    Ok(())
}

/// Records in `generation` the release sequence it was installed from, which
/// the next update refuses to go below.
pub(super) fn record_sequence(generation: &Path, sequence: u64) -> Result<()> {
    let path = generation.join(UPDATE_STATE);
    fs::write(&path, serde_json::to_vec(&UpdateState { sequence })?)
        .with_context(|| format!("writing {}", path.display()))
}

/// Puts `generation` in place of `installation.root`, then runs `verify`
/// against it. If that fails, the old generation is put back and the error
/// returned; otherwise the old generation is kept at
/// [`Installation::previous_path`], replacing whatever was kept there.
pub(super) fn activate(
    installation: &Installation,
    generation: &Path,
    verify: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    let swap = installation
        .parent()?
        .join(sibling_name(&installation.root, "swap"));
    exchange(&installation.root, generation, &swap)
        .with_context(|| format!("putting the new version in {}", installation.root.display()))?;
    if let Err(error) = verify(&installation.root) {
        return match exchange(&installation.root, generation, &swap) {
            Ok(()) => Err(error.context("the new version was rolled back")),
            Err(restore) => Err(error.context(format!(
                "and restoring the old version failed ({restore}); it is in {}",
                generation.display()
            ))),
        };
    }
    let previous = installation.previous_path()?;
    if previous.exists() {
        fs::remove_dir_all(&previous)
            .with_context(|| format!("removing {}", previous.display()))?;
    }
    fs::rename(generation, &previous)
        .with_context(|| format!("keeping the old version in {}", previous.display()))?;
    Ok(previous)
}

/// Swaps two directories atomically where the filesystem can. Where it
/// cannot, three renames through `swap` do the same with a window in which
/// `a` is missing, which [`Installation::recover`] repairs.
fn exchange(a: &Path, b: &Path, swap: &Path) -> io::Result<()> {
    match renameat_with(CWD, a, CWD, b, RenameFlags::EXCHANGE) {
        Ok(()) => Ok(()),
        Err(rustix::io::Errno::INVAL | rustix::io::Errno::NOSYS | rustix::io::Errno::OPNOTSUPP) => {
            fs::rename(a, swap)?;
            fs::rename(b, a)?;
            fs::rename(swap, b)
        }
        Err(error) => Err(error.into()),
    }
}

/// Runs `ROOT/bin/zetta --version` and checks it reports `version`: the new
/// generation has to start, not merely exist.
pub(super) fn verify_version(root: &Path, version: &Version) -> Result<()> {
    let zetta = root.join("bin/zetta");
    let mut child = Command::new(&zetta)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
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
        "{} --version failed: {}",
        zetta.display(),
        output.status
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

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>> {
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
