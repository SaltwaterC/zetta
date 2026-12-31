//! `zetta update`: replaces a release installation with the newest release of
//! its channel, and the background check that says when there is one.
//!
//! Discovery and verification ([`manifest`], [`transport`]) are the same on
//! every platform. What replaces the installation depends on the package it
//! came from: [`swap`] for a self-contained directory or bundle, `deb` for the
//! Debian package, `setup` for the Windows installer. None of them restarts
//! open windows, which keep running the version they started with until they
//! are reopened.
//!
//! The signed manifest comes from the update site and the packages it names
//! from GitHub. Nothing is trusted because of where it came from: the manifest
//! needs both of a release key's signatures, and a package the size and hash
//! the manifest gives.
//!
//! [`background`] only looks. Installing is always `zetta update`, run by hand
//! or from the title bar's button in a tab where its output, and a password
//! prompt, have somewhere to go.
//!
//! All of it is behind the `self-update` feature, for builds that are updated
//! some other way.

mod background;
#[cfg(target_os = "linux")]
mod deb;
mod install;
mod manifest;
#[cfg(windows)]
mod setup;
#[cfg(unix)]
mod swap;
mod title_bar;
mod transport;

#[cfg(unix)]
use std::process::{Command, Stdio};
use std::{
    ffi::OsString,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result, bail};
use semver::Version;
use zetta_cli_help::{format_help_table, set_flag};

pub(crate) use background::{available_update, start_update_checks};
use install::Installation;
use manifest::{Installed, Offer, Package, Release};
use transport::{MAX_MANIFEST_BYTES, ProgressLine};

const RELEASES_URL: &str = "https://github.com/SaltwaterC/zetta/releases";
/// Serves each channel's signed manifest, as `CHANNEL/zetta-update.json`.
/// Every installed release asks here, so it can never move.
const UPDATE_SITE: &str = "https://zetta.saltwaterc.net";
/// Reads the manifest from somewhere else: a test release, or one served from
/// this machine before it is published. The manifest still has to carry a
/// signature this build trusts, so this cannot install anything the release
/// key did not sign.
const MANIFEST_URL_VARIABLE: &str = "ZETTA_UPDATE_URL";
/// The Rust target this build is for, which picks the package.
const BUILD_TARGET: &str = env!("ZETTA_BUILD_TARGET");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct UpdateCommand {
    check_only: bool,
    migrate: bool,
}

pub(crate) fn update_help() -> String {
    format!(
        "Update Zetta to the newest release\n\nUsage: zetta update [OPTIONS]\n\nOptions:\n{}\n\nWhat the newest release is comes from {UPDATE_SITE}, and its\npackages from {RELEASES_URL}.\nA prerelease (a beta) is updated to newer prereleases and to the release they\nlead to; any other version only to releases.\n\nA release is checked against the signing keys built into Zetta before anything\nis downloaded, and its package against the size and SHA-512 the release signs.\n{}\nOpen windows keep running the old version until they are reopened.\n\nOnly installations made from a release package are updated. An installation\nmade with `make install` is left alone unless --migrate is given.\n\nZetta also looks for a newer release while it runs, and offers it in the title\nbar. Set \"check_for_updates\" to false in config.json to turn that off;\nthis command still works.\n\nSet {MANIFEST_URL_VARIABLE} to read the release manifest from another URL (HTTPS,\nor HTTP on this machine), to try a release before publishing it.",
        format_help_table([
            (
                "-c, --check",
                "Report whether a newer release exists; change nothing",
            ),
            (
                "-m, --migrate",
                "Replace a `make install` installation with the latest release",
            ),
            ("-h, --help", "Print help"),
        ]),
        REPLACEMENT_HELP
    )
}

/// How this platform's installation is replaced, for [`update_help`].
#[cfg(target_os = "linux")]
const REPLACEMENT_HELP: &str = "\
An installation from the Debian package is updated with apt-get, as root
through sudo or pkexec. One in a directory of its own is replaced in one step,
and the old version is kept beside it, in .zetta.app.previous, until the next
update. Background sessions move to the new multiplexer.";
#[cfg(target_os = "macos")]
const REPLACEMENT_HELP: &str = "\
Zetta.app is replaced in one step, and the old version is kept beside it, in
.Zetta.app.previous, until the next update. Background sessions move to the new
multiplexer.";
#[cfg(windows)]
const REPLACEMENT_HELP: &str = "\
The release's installer is run without its windows, and puts the old version
back if it fails. Background sessions move to the new multiplexer.";

pub(crate) fn parse_update_args(args: impl IntoIterator<Item = OsString>) -> Result<UpdateCommand> {
    let mut command = UpdateCommand::default();
    for argument in args {
        match argument.to_string_lossy().as_ref() {
            "--check" | "-c" => set_flag(&mut command.check_only, "--check")?,
            "--migrate" | "-m" => set_flag(&mut command.migrate, "--migrate")?,
            option if option.starts_with('-') => bail!("unknown update option {option:?}"),
            value => bail!("unexpected update argument {value:?}"),
        }
    }
    Ok(command)
}

impl UpdateCommand {
    pub(crate) fn run(self) -> Result<()> {
        let installation = Installation::current()?;
        if !self.check_only {
            installation.check_replaceable(BUILD_TARGET, self.migrate)?;
        }
        let installed = installed(&installation);
        let release = fetch_release(&installed.version)?;
        let reinstall = self.migrate && installation.marker.is_none();
        let format = installation.format()?;
        let package = match manifest::offer(&release, &installed, BUILD_TARGET, format, reinstall)?
        {
            Offer::Current => {
                println!(
                    "Zetta {} is up to date (the latest release is {}).",
                    installed.version, release.version
                );
                return Ok(());
            }
            Offer::Update(package) => package,
        };
        if self.check_only {
            println!(
                "Zetta {} is available ({}, published {}); this is {}.{}\nRun `zetta update` to install it.",
                release.version,
                release.tag,
                manifest::format_unix_time(release.published_at),
                installed.version,
                release_notes_suffix(&release)
            );
            return Ok(());
        }

        println!(
            "Downloading Zetta {} for {BUILD_TARGET}...",
            release.version
        );
        replace(&installation, package, &release)?;
        println!("Reopen Zetta's windows to use {}.", release.version);
        Ok(())
    }
}

/// Installs `package` over `installation`, the way that kind of installation
/// is replaced, and does what follows from its binaries having changed.
fn replace(installation: &Installation, package: &Package, release: &Release) -> Result<()> {
    #[cfg(windows)]
    {
        // The installer hands the background sessions over itself.
        setup::install(installation, package, release)
    }
    #[cfg(unix)]
    {
        #[cfg(target_os = "linux")]
        if installation.format()? == manifest::PackageFormat::Deb {
            deb::install(installation, package, release)?;
            after_activation(&installation.root);
            return Ok(());
        }
        swap::install(installation, package, release, BUILD_TARGET)?;
        after_activation(&installation.root);
        Ok(())
    }
}

/// Downloads `package` to `path`, showing its progress on a terminal, and
/// checks it against the manifest.
fn download(package: &Package, path: &Path) -> Result<()> {
    let http = transport::client()?;
    let mut progress = ProgressLine::new(package.size);
    let downloaded = transport::run(transport::download(&http, package, path, |received| {
        progress.update(received);
    }));
    progress.finish();
    downloaded
}

/// What `installation` is, by its release marker: the running process may be
/// from before its last update.
fn installed(installation: &Installation) -> Installed {
    Installed {
        version: installation
            .marker
            .as_ref()
            .map_or_else(running_version, |marker| marker.version.clone()),
        sequence: installation.sequence,
    }
}

fn running_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_else(|_| Version::new(0, 0, 0))
}

/// Where the newest release for an installation of `version` is described.
fn manifest_url(version: &Version) -> String {
    format!(
        "{UPDATE_SITE}/{}/{}",
        manifest::channel_for(version),
        manifest::MANIFEST_NAME
    )
}

/// The newest release for an installation of `version`, verified.
fn fetch_release(version: &Version) -> Result<Release> {
    let keys = manifest::embedded_keys()?;
    if keys.is_empty() {
        bail!(
            "this zetta was built without release signing keys, so it cannot verify releases.\nOfficial release builds carry them; see {RELEASES_URL}."
        );
    }
    let url = std::env::var(MANIFEST_URL_VARIABLE).unwrap_or_else(|_| manifest_url(version));
    let http = transport::client()?;
    let envelope = transport::run(transport::fetch(&http, &url, MAX_MANIFEST_BYTES))
        .context("fetching the release manifest")?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    manifest::verify_manifest(&envelope, &keys, now)
        .with_context(|| format!("verifying the release manifest from {url}"))
}

fn release_notes_suffix(release: &Release) -> String {
    release
        .release_notes
        .as_deref()
        .map(|notes| format!("\nRelease notes: {notes}"))
        .unwrap_or_default()
}

/// What `make install` does after replacing the binaries: hand background
/// sessions to the new multiplexer, and say whether the TFTP server can still
/// bind its port. Neither undoes the update when it fails.
#[cfg(unix)]
fn after_activation(root: &Path) {
    let zmux = root.join(install::ZMUX);
    if zmux.exists() {
        upgrade_multiplexer(&zmux);
    }
    #[cfg(tftp_setcap)]
    if !granted_tftp_port(root) {
        println!("The new TFTP server cannot bind port 69 until you run: zetta tftp setcap");
    }
}

#[cfg(unix)]
fn upgrade_multiplexer(zmux: &Path) {
    match Command::new(zmux)
        .arg("--upgrade")
        .stdin(Stdio::null())
        .output()
    {
        Ok(output) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            if output.status.success() {
                print!("{text}");
            } else if !text.contains("no multiplexer is running") {
                eprintln!(
                    "{text}Background sessions are still on the old multiplexer; run `{} --upgrade` to move them.",
                    zmux.display()
                );
            }
        }
        Err(error) => eprintln!("could not start {}: {error}", zmux.display()),
    }
}

#[cfg(tftp_setcap)]
fn granted_tftp_port(root: &Path) -> bool {
    Command::new(root.join(install::ZETTA))
        .args(["tftp", "setcap", "--check"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(test)]
#[path = "tests/auto_update.rs"]
mod tests;
