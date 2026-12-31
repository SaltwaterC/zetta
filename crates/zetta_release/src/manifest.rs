//! The manifest payload a release signs: the version it offers, the package
//! for each target, and the checks a client applies to a payload whose
//! signature has verified.
//!
//! The signer runs the same checks on a payload before signing it, so a
//! release cannot publish a manifest that every client would then refuse.
//! Whether a valid release is an update for a particular installation is the
//! updater's decision, not this module's.

use std::collections::BTreeMap;

use anyhow::{Context as _, Result, bail, ensure};
use semver::Version;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::keys::TrustedKey;
use crate::signing::verify_envelope;

/// The manifest layout this crate reads and writes. A release that changes the
/// meaning of a field raises it, and an older updater then refuses the
/// manifest rather than misreading it.
pub const MANIFEST_SCHEMA: u32 = 1;
/// Releases without a prerelease version, for every installation.
pub const STABLE_CHANNEL: &str = "stable";
/// Prereleases, for installations that are one themselves. The stable release
/// a series of betas leads to is offered to them as well.
pub const BETA_CHANNEL: &str = "beta";
/// What a published manifest is called, in a release and in its channel's
/// directory on the update site.
pub const MANIFEST_NAME: &str = "zetta-update.json";
const SHA512_HEX_CHARS: usize = 128;

/// The channel `version` is released on, and the one an installation of it
/// follows. Decided by the version alone, so the two cannot disagree.
pub fn channel_for(version: &Version) -> &'static str {
    if version.pre.is_empty() {
        STABLE_CHANNEL
    } else {
        BETA_CHANNEL
    }
}

/// What a package is, and so how an installation is replaced with it. The
/// manifest carries it as the package's `layout` number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageFormat {
    /// A `.tar.gz` of `zetta.app/`, holding `bin/`, `share/` and the release
    /// marker: a Linux user install.
    Directory,
    /// A `.tar.gz` of the macOS bundle, `Zetta.app/`.
    AppBundle,
    /// A Debian package, installed by the system's package manager.
    Deb,
    /// The Windows installer.
    WindowsSetup,
    /// The macOS disk image, for installing by hand. Listed so that its hash
    /// is signed too; the updater installs [`Self::AppBundle`].
    DiskImage,
}

impl PackageFormat {
    pub const ALL: [Self; 5] = [
        Self::Directory,
        Self::AppBundle,
        Self::Deb,
        Self::WindowsSetup,
        Self::DiskImage,
    ];

    pub fn layout(self) -> u32 {
        match self {
            Self::Directory => 1,
            Self::AppBundle => 2,
            Self::Deb => 3,
            Self::WindowsSetup => 4,
            Self::DiskImage => 5,
        }
    }

    pub fn from_layout(layout: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|format| format.layout() == layout)
    }

    /// What the manifest files a package of this format for `target` under.
    /// The format an installation of a target normally has is under the target
    /// itself, and any other is named after it.
    pub fn manifest_key(self, target: &str) -> String {
        match self {
            Self::Directory | Self::AppBundle | Self::WindowsSetup => target.to_owned(),
            Self::Deb => format!("{target}.deb"),
            Self::DiskImage => format!("{target}.dmg"),
        }
    }
}

/// A release, as its signed payload describes it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Release {
    pub schema: u32,
    pub channel: String,
    /// Increases with every release, whatever its version. The installation
    /// records the one it was updated to, and refuses anything below it: a
    /// replayed older manifest still carries a valid signature.
    pub sequence: u64,
    pub version: Version,
    pub tag: String,
    /// The commit the release was built from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Unix seconds.
    pub published_at: u64,
    /// Unix seconds after which the manifest is no longer accepted. Bounds how
    /// long a captured manifest can be replayed to a client that has never
    /// seen a newer one.
    pub expires_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_notes: Option<String>,
    /// Keyed by [`PackageFormat::manifest_key`].
    pub packages: BTreeMap<String, Package>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Package {
    pub url: String,
    pub size: u64,
    /// SHA-512 rather than the usual SHA-256 because the signatures reach the
    /// package only through it, and CNSA 2.0 asks for at least SHA-384 there.
    pub sha512: String,
    /// [`PackageFormat::layout`]. A number rather than the format itself, so
    /// that a release may list a package this build does not know.
    pub layout: u32,
}

/// What `zetta update` does with a downloaded `zetta-update.json`: verifies
/// both signatures by a key in `keys`, then reads the payload and checks it at
/// Unix time `now`. The release workflow checks what it has just signed with
/// this too.
pub fn verify_release(envelope: &[u8], keys: &[TrustedKey], now: u64) -> Result<Release> {
    let verified = verify_envelope(envelope, keys)?;
    let release: Release = serde_json::from_slice(&verified.payload)
        .context("the signed release manifest is malformed")?;
    check_release(&release, now)?;
    Ok(release)
}

/// Checks a release is one a client may act on at Unix time `now`.
pub fn check_release(release: &Release, now: u64) -> Result<()> {
    ensure!(
        release.schema == MANIFEST_SCHEMA,
        "the release manifest uses schema {}; this Zetta reads schema {MANIFEST_SCHEMA}, so install the new release by hand",
        release.schema
    );
    ensure!(
        [STABLE_CHANNEL, BETA_CHANNEL].contains(&release.channel.as_str()),
        "the release manifest is for the {:?} channel, which this Zetta does not know",
        release.channel
    );
    ensure!(
        release.channel == channel_for(&release.version),
        "the {} release manifest advertises {}, which belongs on the {} channel",
        release.channel,
        release.version,
        channel_for(&release.version)
    );
    ensure!(
        now <= release.expires_at,
        "the release manifest expired at {}; updates resume once a newer release is published",
        format_unix_time(release.expires_at)
    );
    for (target, package) in &release.packages {
        check_package(package).with_context(|| format!("the {target} package"))?;
    }
    Ok(())
}

fn check_package(package: &Package) -> Result<()> {
    check_download_url(&package.url)?;
    ensure!(
        package.sha512.len() == SHA512_HEX_CHARS
            && package.sha512.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "has a malformed SHA-512"
    );
    ensure!(package.size > 0, "is empty");
    Ok(())
}

/// Only HTTPS, except to this machine: a manifest or package served from
/// loopback is how the updater is exercised without publishing a release.
pub fn check_download_url(url: &str) -> Result<Url> {
    let parsed = Url::parse(url).with_context(|| format!("{url:?} is not a URL"))?;
    match parsed.scheme() {
        "https" => {}
        "http" if is_loopback(&parsed) => {}
        scheme => bail!("{url:?} uses {scheme}; release downloads must use HTTPS"),
    }
    ensure!(
        parsed.username().is_empty() && parsed.password().is_none(),
        "{url:?} carries credentials"
    );
    Ok(parsed)
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(domain)) => domain == "localhost",
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

pub fn format_unix_time(seconds: u64) -> String {
    i64::try_from(seconds)
        .ok()
        .and_then(|seconds| time::OffsetDateTime::from_unix_timestamp(seconds).ok())
        .and_then(|time| {
            time.format(time::macros::format_description!(
                "[year]-[month]-[day] [hour]:[minute] UTC"
            ))
            .ok()
        })
        .unwrap_or_else(|| format!("Unix time {seconds}"))
}

#[cfg(test)]
#[path = "tests/manifest.rs"]
mod tests;
