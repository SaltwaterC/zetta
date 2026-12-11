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
/// The package layout the updater can activate: `zetta.app/` holding `bin/`,
/// `share/` and the release marker.
pub const PACKAGE_LAYOUT: u32 = 1;
pub const STABLE_CHANNEL: &str = "stable";
const SHA256_HEX_CHARS: usize = 64;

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
    /// Keyed by the Rust target triple the package was built for.
    pub packages: BTreeMap<String, Package>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Package {
    pub url: String,
    pub size: u64,
    pub sha256: String,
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
        release.channel == STABLE_CHANNEL,
        "the release manifest is for the {:?} channel, not {STABLE_CHANNEL:?}",
        release.channel
    );
    ensure!(
        release.version.pre.is_empty(),
        "the stable release manifest advertises prerelease {}",
        release.version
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
        package.sha256.len() == SHA256_HEX_CHARS
            && package.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "has a malformed SHA-256"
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
