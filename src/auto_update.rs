//! `zetta update`: replaces a release installation with the newest release
//! published on GitHub.
//!
//! This is the command-line half of `docs/auto-update-plan.md`, on Linux only:
//! discovery and verification ([`manifest`], [`transport`]) and activation
//! ([`install`]). It replaces files and hands background sessions to the new
//! multiplexer the way `make install` does; it does not restart open windows,
//! which keep running the version they started with until they are reopened.
//! The background check and the in-window prompt the plan describes are not
//! built yet.

mod install;
mod manifest;
mod transport;

use std::{
    ffi::OsString,
    path::Path,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result, bail};
use futures::executor::block_on;
use zetta_cli_help::{format_help_table, set_flag};

use install::Installation;
use manifest::{Installed, Offer, Release};
use transport::{MAX_MANIFEST_BYTES, ProgressLine};

/// Where releases are published. `releases/latest/download/NAME` always
/// names the newest release's asset, so this URL never changes.
const RELEASES_URL: &str = "https://github.com/SaltwaterC/zetta/releases";
const MANIFEST_URL: &str =
    "https://github.com/SaltwaterC/zetta/releases/latest/download/zetta-update.json";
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
        "Update Zetta to the newest release\n\nUsage: zetta update [OPTIONS]\n\nOptions:\n{}\n\nReleases come from {RELEASES_URL}.\nA release is checked against the signing key built into Zetta before anything\nis downloaded, and its package against the size and SHA-256 the release signs.\nThe new version replaces this installation's directory in one step; the old one\nis kept beside it, in .zetta.app.previous, until the next update. Background\nsessions move to the new multiplexer as they do after `make install`; open\nwindows keep running the old version until they are reopened.\n\nOnly installations made from a release package are updated. An installation\nmade with `make install` is left alone unless --migrate is given.\n\nSet {MANIFEST_URL_VARIABLE} to read the release manifest from another URL (HTTPS,\nor HTTP on this machine), to try a release before publishing it.",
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
        ])
    )
}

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
        let release = fetch_release()?;
        let installed = Installed {
            version: installation
                .marker
                .as_ref()
                .map_or_else(running_version, |marker| marker.version.clone()),
            sequence: installation.sequence,
        };
        let reinstall = self.migrate && installation.marker.is_none();
        let package = match manifest::offer(&release, &installed, BUILD_TARGET, reinstall)? {
            Offer::Current => {
                println!(
                    "Zetta {} is up to date (the latest release is {}).",
                    installed.version, release.version
                );
                return Ok(());
            }
            Offer::Update(package) => package.clone(),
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

        let _lock = installation.lock()?;
        installation.recover()?;
        let staging = installation.staging()?;
        println!(
            "Downloading Zetta {} for {BUILD_TARGET}...",
            release.version
        );
        let http = transport::client()?;
        let mut progress = ProgressLine::new(package.size);
        let downloaded = transport::run(transport::download(
            &http,
            &package,
            &staging.package_path(),
            |received| progress.update(received),
        ));
        progress.finish();
        downloaded?;

        block_on(install::unpack(
            &staging.package_path(),
            staging.directory(),
        ))?;
        let generation = staging.generation();
        install::check_generation(&generation, BUILD_TARGET, &release.version)?;
        install::record_sequence(&generation, release.sequence)?;
        let previous = install::activate(&installation, &generation, |root| {
            install::verify_version(root, &release.version)
        })?;
        println!(
            "Installed Zetta {} in {}; the previous version is in {}.",
            release.version,
            installation.root.display(),
            previous.display()
        );
        after_activation(&installation.root);
        println!("Reopen Zetta's windows to use {}.", release.version);
        Ok(())
    }
}

fn running_version() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION"))
        .unwrap_or_else(|_| semver::Version::new(0, 0, 0))
}

fn fetch_release() -> Result<Release> {
    let keys = manifest::embedded_keys()?;
    if keys.is_empty() {
        bail!(
            "this zetta was built without release signing keys, so it cannot verify releases.\nOfficial release builds carry them; see {RELEASES_URL}."
        );
    }
    let url = std::env::var(MANIFEST_URL_VARIABLE).unwrap_or_else(|_| MANIFEST_URL.to_owned());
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
fn after_activation(root: &Path) {
    let zmux = root.join("bin/zmux");
    if zmux.exists() {
        upgrade_multiplexer(&zmux);
    }
    let ztftp = root.join("bin/ztftp");
    if ztftp.exists() && !granted_tftp_port(root) {
        println!("The new TFTP server cannot bind port 69 until you run: zetta tftp setcap");
    }
}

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

fn granted_tftp_port(root: &Path) -> bool {
    Command::new(root.join("bin/zetta"))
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
