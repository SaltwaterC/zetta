//! The signed release manifest `zetta update` trusts, written once for both
//! sides of it: the `zetta-release` tool the release workflow signs with, and
//! the updater that verifies what it signed.
//!
//! A release publishes `zetta-update.json`, an envelope holding the manifest
//! payload and two signatures over it, Ed25519 and ML-DSA-87 (FIPS 204). Both
//! must verify. The hybrid holds while either scheme does: ML-DSA covers a
//! quantum attacker able to forge Ed25519, and Ed25519 covers a flaw in
//! ML-DSA or in its still-young implementations. Whatever an official build
//! trusts is fixed when it is compiled and cannot be changed on an installed
//! copy, which is why this is hybrid from the first release rather than
//! migrated to later.
//!
//! The signer and the verifier share this crate so they cannot disagree about
//! the envelope, the message that is signed, or what a valid payload is: the
//! release workflow's check of a manifest it has just signed is the updater's
//! own check.
//!
//! Without the default `manifest` feature only [`keys`] is built: the parser
//! for the trusted-key list, which Zetta's build script uses to refuse a bad
//! `ZETTA_RELEASE_PUBLIC_KEYS` at compile time.

pub mod keys;
#[cfg(feature = "manifest")]
pub mod manifest;
#[cfg(feature = "manifest")]
pub mod signing;

pub use keys::{
    ED25519_PUBLIC_KEY_BYTES, ML_DSA_87_PUBLIC_KEY_BYTES, SCHEME, TrustedKey, parse_release_keys,
    parse_trusted_keys,
};
#[cfg(feature = "manifest")]
pub use manifest::{
    BETA_CHANNEL, MANIFEST_NAME, MANIFEST_SCHEMA, Package, PackageFormat, Release, STABLE_CHANNEL,
    channel_for, check_download_url, check_release, format_unix_time, verify_release,
};
#[cfg(feature = "manifest")]
pub use signing::{
    DOMAIN, SigningKey, Verified, sign_payload, unverified_payload, verify_envelope,
};
