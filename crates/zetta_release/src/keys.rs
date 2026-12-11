//! The release keys an official build trusts, and the one spelling of them:
//! `KEY_ID=SCHEME:BASE64[,KEY_ID=SCHEME:BASE64 ...]`, the value of
//! `ZETTA_RELEASE_PUBLIC_KEYS`.
//!
//! A release key is a pair, an Ed25519 key and an ML-DSA-87 key, used together
//! under one ID; BASE64 is the raw Ed25519 public key followed by the raw
//! ML-DSA-87 one. The scheme is named in every entry so that a later scheme can
//! be added beside this one by a build that knows both. This build knows only
//! [`SCHEME`] and refuses any other rather than trust a key it cannot use.
//!
//! Needs nothing but `base64`, so Zetta's build script parses the list with
//! this exact code without building aws-lc for the host.

use std::fmt;

use anyhow::{Context as _, Result, ensure};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

/// The signature scheme of every key and envelope this crate handles: both an
/// Ed25519 and an ML-DSA-87 signature, each of which must verify.
pub const SCHEME: &str = "ed25519+ml-dsa-87";
pub const ED25519_PUBLIC_KEY_BYTES: usize = 32;
/// FIPS 204, table 2.
pub const ML_DSA_87_PUBLIC_KEY_BYTES: usize = 2592;

/// One release key an official build trusts to sign manifests.
#[derive(Clone, PartialEq, Eq)]
pub struct TrustedKey {
    pub id: String,
    pub ed25519: [u8; ED25519_PUBLIC_KEY_BYTES],
    pub ml_dsa_87: Vec<u8>,
}

impl fmt::Debug for TrustedKey {
    // The ML-DSA key is 2.5 KiB; an ID is what identifies a key in a message.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TrustedKey")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl TrustedKey {
    /// This key as one entry of the trusted-key list.
    pub fn to_spec(&self) -> String {
        let mut encoded = Vec::with_capacity(ED25519_PUBLIC_KEY_BYTES + ML_DSA_87_PUBLIC_KEY_BYTES);
        encoded.extend_from_slice(&self.ed25519);
        encoded.extend_from_slice(&self.ml_dsa_87);
        format!("{}={SCHEME}:{}", self.id, BASE64.encode(encoded))
    }

    /// Whether either half of this key is a half of `other`. Two list entries
    /// sharing one is a single key wearing two IDs, so not a spare.
    fn shares_a_half_with(&self, other: &Self) -> bool {
        self.ed25519 == other.ed25519 || self.ml_dsa_87 == other.ml_dsa_87
    }
}

/// The list an official build is compiled with: none, or at least two keys.
/// One key alone has no spare to rotate to, so losing it would strand every
/// installed build.
pub fn parse_release_keys(spec: &str) -> Result<Vec<TrustedKey>> {
    let keys = parse_trusted_keys(spec)?;
    ensure!(
        keys.len() != 1,
        "the release key list names one key; give at least two, so a compromised key can be replaced by one every installed build already trusts"
    );
    Ok(keys)
}

/// Parses `KEY_ID=SCHEME:BASE64[,KEY_ID=SCHEME:BASE64 ...]`, refusing a key ID
/// or key given twice.
pub fn parse_trusted_keys(spec: &str) -> Result<Vec<TrustedKey>> {
    let mut keys: Vec<TrustedKey> = Vec::new();
    for entry in spec
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        let key = parse_trusted_key(entry)?;
        if let Some(other) = keys.iter().find(|other| other.id == key.id) {
            anyhow::bail!("release key {:?} is given twice", other.id);
        }
        if let Some(other) = keys.iter().find(|other| other.shares_a_half_with(&key)) {
            anyhow::bail!(
                "release keys {:?} and {:?} share a key, so neither is a spare for the other",
                other.id,
                key.id
            );
        }
        keys.push(key);
    }
    Ok(keys)
}

fn parse_trusted_key(entry: &str) -> Result<TrustedKey> {
    let (id, key) = entry
        .split_once('=')
        .with_context(|| format!("release key {entry:?} is not KEY_ID={SCHEME}:BASE64"))?;
    let id = id.trim();
    check_key_id(id)?;
    let (scheme, encoded) = key
        .trim()
        .split_once(':')
        .with_context(|| format!("release key {id:?} is not KEY_ID={SCHEME}:BASE64"))?;
    ensure!(
        scheme == SCHEME,
        "release key {id:?} is a {scheme:?} key; this build verifies {SCHEME:?} keys only"
    );
    let decoded = BASE64
        .decode(encoded)
        .with_context(|| format!("release key {id:?} is not base64"))?;
    let expected = ED25519_PUBLIC_KEY_BYTES + ML_DSA_87_PUBLIC_KEY_BYTES;
    ensure!(
        decoded.len() == expected,
        "release key {id:?} is {} bytes; an {SCHEME} key is {expected}",
        decoded.len()
    );
    let (ed25519, ml_dsa_87) = decoded.split_at(ED25519_PUBLIC_KEY_BYTES);
    Ok(TrustedKey {
        id: id.to_owned(),
        ed25519: ed25519.try_into().expect("split at the Ed25519 key length"),
        ml_dsa_87: ml_dsa_87.to_vec(),
    })
}

/// Key IDs are written into envelopes and error messages, so they are kept to
/// characters that need no quoting anywhere and cannot be mistaken for the
/// list's own separators.
pub(crate) fn check_key_id(id: &str) -> Result<()> {
    ensure!(!id.is_empty(), "a release key has no KEY_ID");
    ensure!(
        id.len() <= 64
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')),
        "release key ID {id:?} must be at most 64 letters, digits, '.', '_' or '-'"
    );
    Ok(())
}

#[cfg(test)]
#[path = "tests/keys.rs"]
mod tests;
