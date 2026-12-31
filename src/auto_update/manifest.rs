//! The release manifest as this installation sees it: the keys this build
//! trusts, and deciding whether a verified release is an update for it.
//!
//! The manifest itself, its hybrid Ed25519 + ML-DSA-87 envelope and the
//! checks on its payload, belong to `crates/zetta_release`, which the release
//! workflow signs with; sharing it is what keeps the workflow's check of a
//! manifest it has just signed the same as this one. Its signatures are
//! checked before any of the payload is read, so a URL, size or hash is only
//! ever taken from a payload a release key signed. A hash published beside a
//! package would catch corruption, not a substituted package; this is what
//! authenticates it.

use anyhow::{Context as _, Result, ensure};
use semver::Version;
use zetta_release::STABLE_CHANNEL;
pub(super) use zetta_release::{
    MANIFEST_NAME, Package, PackageFormat, Release, TrustedKey, channel_for, check_download_url,
    format_unix_time,
};

/// The release keys an official build trusts, as
/// `KEY_ID=ed25519+ml-dsa-87:BASE64[,...]` (each the raw Ed25519 public key
/// followed by the raw ML-DSA-87 one). A manifest signed by any of them
/// verifies; nothing here says which is in use. In practice release automation
/// holds the private half of one, and the others wait in cold storage.
/// Rotating, planned or because the key in use was compromised, means signing
/// with a spare and building that release with the compromised key dropped and
/// a fresh spare added. Every installed build already trusts the spare, so
/// none is left trusting only a retired key.
///
/// `build.rs` checks the list with the parser [`embedded_keys`] uses, and
/// requires at least two distinct keys whenever any are given, so there is
/// always a spare to rotate to. A build given none, which is every build from
/// source by default, cannot verify a release and does not offer one.
const EMBEDDED_KEYS: Option<&str> = option_env!("ZETTA_RELEASE_PUBLIC_KEYS");

/// The keys this build was compiled with; empty for a build made without them.
pub(super) fn embedded_keys() -> Result<Vec<TrustedKey>> {
    EMBEDDED_KEYS.map_or_else(|| Ok(Vec::new()), zetta_release::parse_release_keys)
}

/// Verifies `envelope`, both of its signatures, against `keys` and returns the
/// release it describes. `now` is Unix seconds.
pub(super) fn verify_manifest(envelope: &[u8], keys: &[TrustedKey], now: u64) -> Result<Release> {
    zetta_release::verify_release(envelope, keys, now)
}

/// What the installation is: the version running and the release sequence it
/// was last updated to (0 when it never was).
#[derive(Clone, Debug)]
pub(super) struct Installed {
    pub(super) version: Version,
    pub(super) sequence: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Offer<'a> {
    /// Nothing newer than what is installed.
    Current,
    Update(&'a Package),
}

/// Whether `release` is an update for `installed`, built for `target` and
/// replaced with packages of `format`.
///
/// An installation of a stable release is never offered a prerelease, wherever
/// the manifest came from; one of a prerelease is offered either.
///
/// `reinstall` accepts a release of the same version, which is how a source
/// installation is migrated to the release package of the version it runs.
/// Nothing ever goes backwards: an older version is reported as current, and
/// an older sequence as a replay.
pub(super) fn offer<'a>(
    release: &'a Release,
    installed: &Installed,
    target: &str,
    format: PackageFormat,
    reinstall: bool,
) -> Result<Offer<'a>> {
    ensure!(
        release.sequence >= installed.sequence,
        "the release manifest (sequence {}) is older than the one this installation was updated from (sequence {}); refusing it",
        release.sequence,
        installed.sequence
    );
    ensure!(
        release.channel == STABLE_CHANNEL || channel_for(&installed.version) == release.channel,
        "{} is a prerelease, which this installation of {} does not follow",
        release.version,
        installed.version
    );
    let ordering = release.version.cmp_precedence(&installed.version);
    if ordering.is_lt() || (ordering.is_eq() && !reinstall) {
        return Ok(Offer::Current);
    }
    let key = format.manifest_key(target);
    let package = release
        .packages
        .get(&key)
        .with_context(|| format!("release {} has no package for {key}", release.version))?;
    ensure!(
        package.layout == format.layout(),
        "release {}'s {key} package uses layout {}; this Zetta activates layout {}, so install it by hand",
        release.version,
        package.layout,
        format.layout()
    );
    Ok(Offer::Update(package))
}

#[cfg(test)]
#[path = "../tests/auto_update/manifest.rs"]
mod tests;
