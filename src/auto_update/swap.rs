//! Replacing an installation that is one self-contained directory: a Linux
//! user install or a macOS application bundle.
//!
//! Everything outside the directory (the `~/.local/bin` links and wrappers, the
//! desktop entry, the Dock) names it by path. Replacing it as a whole therefore
//! updates every entry point at once, and leaves running processes on the files
//! they already opened. The new generation is unpacked inside a staging
//! directory on the same filesystem and exchanged with the installed one in a
//! single rename (`RENAME_EXCHANGE`, `RENAME_SWAP` on macOS), so there is no
//! moment at which the installation is missing. The old generation is kept
//! beside it until the next update.

use std::{
    collections::HashSet,
    fs::{self, File},
    io,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context as _, Result, ensure};
use async_compression::futures::bufread::GzipDecoder;
use async_tar::{Archive, EntryType};
use futures::{
    StreamExt as _,
    executor::block_on,
    io::{AllowStdIo, BufReader},
};
use rustix::fs::{CWD, RenameFlags, access, renameat_with};
use semver::Version;

use super::install::{
    APP_DIRECTORY, Installation, RELEASE_MARKER, ReleaseMarker, UPDATE_STATE, ZETTA, read_json,
    record_sequence, sibling_name, verify_version,
};
use super::manifest::{Package, Release, channel_for};

/// Ceiling on what a package may unpack to. The compressed download is bounded
/// by the size the manifest signs; gzip can expand far beyond it.
const MAX_UNPACKED_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Downloads `package`, unpacks it beside `installation` and swaps it in.
pub(super) fn install(
    installation: &Installation,
    package: &Package,
    release: &Release,
    target: &str,
) -> Result<()> {
    let _lock = installation.lock()?;
    recover(installation)?;
    let staging = installation.staging()?;
    let archive = staging.path().join("package.tar.gz");
    super::download(package, &archive)?;
    block_on(unpack(&archive, staging.path()))?;
    let generation = staging.path().join(APP_DIRECTORY);
    check_generation(&generation, target, &release.version, package.layout)?;
    // The state is part of the generation where it can be, so the two are
    // swapped in together. A bundle is sealed by its signature, which a file
    // added to it would break, so there it is written beside it afterwards.
    if cfg!(not(target_os = "macos")) {
        record_sequence(&generation.join(UPDATE_STATE), release.sequence)?;
    }
    let previous = activate(installation, &generation, |root| {
        verify_version(root, &release.version)
    })?;
    if cfg!(target_os = "macos") {
        record_sequence(&installation.state_path()?, release.sequence)?;
    }
    println!(
        "Installed Zetta {} in {}; the previous version is in {}.",
        release.version,
        installation.root.display(),
        previous.display()
    );
    Ok(())
}

/// Repairs what an update interrupted by a crash left behind: staging
/// directories, and (from the non-atomic swap) an installation moved aside but
/// not back. Run with the lock held.
fn recover(installation: &Installation) -> Result<()> {
    let swap = installation
        .workspace()?
        .join(sibling_name(&installation.root, "swap"));
    if !installation.root.exists() && swap.exists() {
        fs::rename(&swap, &installation.root).with_context(|| {
            format!(
                "restoring {} from {}",
                installation.root.display(),
                swap.display()
            )
        })?;
    }
    installation.clear_staging()
}

/// Where the generation an update replaces is kept.
fn previous_path(installation: &Installation) -> Result<PathBuf> {
    Ok(installation
        .workspace()?
        .join(sibling_name(&installation.root, "previous")))
}

/// Unpacks `archive` into `destination`, refusing anything a release package
/// never contains: a path outside [`APP_DIRECTORY`], a link or device, the same
/// path twice, or more than [`MAX_UNPACKED_BYTES`].
async fn unpack(archive: &Path, destination: &Path) -> Result<()> {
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
fn check_generation(generation: &Path, target: &str, version: &Version, layout: u32) -> Result<()> {
    let marker = read_json::<ReleaseMarker>(&generation.join(RELEASE_MARKER))?
        .context("the package has no release marker")?;
    ensure!(
        marker.layout == layout,
        "the package is layout {}, not {layout}",
        marker.layout
    );
    ensure!(
        marker.channel == channel_for(version),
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
    let zetta = generation.join(ZETTA);
    access(&zetta, rustix::fs::Access::EXEC_OK)
        .with_context(|| format!("the package has no executable {}", zetta.display()))?;
    Ok(())
}

/// Puts `generation` in place of `installation.root`, then runs `verify`
/// against it. If that fails, the old generation is put back and the error
/// returned; otherwise the old generation is kept at
/// [`previous_path`], replacing whatever was kept there.
fn activate(
    installation: &Installation,
    generation: &Path,
    verify: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    let swap = installation
        .workspace()?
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
    let previous = previous_path(installation)?;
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
/// `a` is missing, which [`recover`] repairs.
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

#[cfg(test)]
#[path = "../tests/auto_update/swap.rs"]
mod tests;
