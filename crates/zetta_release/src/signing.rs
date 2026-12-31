//! The signed envelope, `zetta-update.json`, and the release signing key.
//!
//! ```json
//! {
//!   "scheme": "ed25519+ml-dsa-87",
//!   "key_id": "release-1",
//!   "payload": "<base64 of the exact manifest bytes>",
//!   "signature": { "ed25519": "<base64>", "ml-dsa-87": "<base64>" }
//! }
//! ```
//!
//! Both signatures are over the same message, [`DOMAIN`] followed by the
//! payload bytes, and both must verify. The domain names the scheme as well as
//! the purpose, so neither half can be presented as a signature of anything
//! else, including an envelope of some later scheme that reuses a half.
//!
//! An envelope's unknown fields are ignored rather than refused. That is the
//! room a later release has to add a signature: a build that knows only this
//! scheme still requires both of these, whatever else the envelope carries.
//!
//! The private key file holds both halves as base64 PKCS#8, which is what
//! aws-lc reads and writes; for ML-DSA that is the 32-byte seed form.

use anyhow::{Context as _, Result, ensure};
use aws_lc_rs::signature::{
    ED25519, Ed25519KeyPair, KeyPair as _, ML_DSA_87, ML_DSA_87_SIGNING, PqdsaKeyPair,
    UnparsedPublicKey,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::keys::{
    ED25519_PUBLIC_KEY_BYTES, ML_DSA_87_PUBLIC_KEY_BYTES, SCHEME, TrustedKey, check_key_id,
};

/// What every signature in an envelope is prefixed with: the purpose, then
/// the scheme, each NUL-terminated.
pub const DOMAIN: &[u8] = b"zetta release manifest\0ed25519+ml-dsa-87\0";

#[derive(Deserialize, Serialize)]
struct Envelope {
    scheme: String,
    key_id: String,
    payload: String,
    signature: Signatures,
}

#[derive(Deserialize, Serialize)]
struct Signatures {
    ed25519: String,
    #[serde(rename = "ml-dsa-87")]
    ml_dsa_87: String,
}

/// The private key file.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct KeyFile {
    scheme: String,
    ed25519: String,
    #[serde(rename = "ml-dsa-87")]
    ml_dsa_87: String,
}

fn signed_message(payload: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(DOMAIN.len() + payload.len());
    message.extend_from_slice(DOMAIN);
    message.extend_from_slice(payload);
    message
}

/// A payload whose envelope verified, and the key that signed it.
#[derive(Debug)]
pub struct Verified {
    pub key_id: String,
    pub payload: Vec<u8>,
}

/// Verifies `envelope` against `keys`: both of its signatures, by the trusted
/// key it names. Nothing in the payload is read before both have verified.
pub fn verify_envelope(envelope: &[u8], keys: &[TrustedKey]) -> Result<Verified> {
    let envelope: Envelope = serde_json::from_slice(envelope)
        .context("the release manifest is not a signed envelope")?;
    ensure!(
        envelope.scheme == SCHEME,
        "the release manifest is signed with the {:?} scheme; this Zetta verifies {SCHEME:?}",
        envelope.scheme
    );
    let key = keys
        .iter()
        .find(|key| key.id == envelope.key_id)
        .with_context(|| {
            format!(
                "the release manifest is signed with key {:?}, which this build does not trust",
                envelope.key_id
            )
        })?;
    let payload = BASE64
        .decode(&envelope.payload)
        .context("the release manifest payload is not base64")?;
    let ed25519 = BASE64
        .decode(&envelope.signature.ed25519)
        .context("the release manifest's Ed25519 signature is not base64")?;
    let ml_dsa_87 = BASE64
        .decode(&envelope.signature.ml_dsa_87)
        .context("the release manifest's ML-DSA-87 signature is not base64")?;

    let message = signed_message(&payload);
    UnparsedPublicKey::new(&ED25519, &key.ed25519)
        .verify(&message, &ed25519)
        .map_err(|_| anyhow::anyhow!("the release manifest's Ed25519 signature does not verify"))?;
    UnparsedPublicKey::new(&ML_DSA_87, &key.ml_dsa_87)
        .verify(&message, &ml_dsa_87)
        .map_err(|_| {
            anyhow::anyhow!("the release manifest's ML-DSA-87 signature does not verify")
        })?;
    Ok(Verified {
        key_id: key.id.clone(),
        payload,
    })
}

/// The payload `envelope` carries, without checking a signature.
///
/// Only for assembling the update site, which has to tell which of two
/// manifests is newer and may hold one signed by a key since retired. Nothing
/// that acts on a release may use this: [`verify_envelope`] is for that.
pub fn unverified_payload(envelope: &[u8]) -> Result<Vec<u8>> {
    let envelope: Envelope =
        serde_json::from_slice(envelope).context("not a signed release manifest")?;
    BASE64
        .decode(&envelope.payload)
        .context("the release manifest payload is not base64")
}

/// A release signing key: an Ed25519 key and an ML-DSA-87 key, always used
/// together.
pub struct SigningKey {
    ed25519: Ed25519KeyPair,
    ml_dsa_87: PqdsaKeyPair,
}

impl SigningKey {
    pub fn generate() -> Result<Self> {
        Ok(Self {
            ed25519: Ed25519KeyPair::generate()
                .map_err(|_| anyhow::anyhow!("generating an Ed25519 key failed"))?,
            ml_dsa_87: PqdsaKeyPair::generate(&ML_DSA_87_SIGNING)
                .map_err(|_| anyhow::anyhow!("generating an ML-DSA-87 key failed"))?,
        })
    }

    /// Reads a key written by [`Self::to_key_file`].
    pub fn from_key_file(text: &str) -> Result<Self> {
        let file: KeyFile = serde_json::from_str(text)
            .context("not a release signing key (zetta-release keygen writes one)")?;
        ensure!(
            file.scheme == SCHEME,
            "the signing key is a {:?} key; this tool signs with {SCHEME:?}",
            file.scheme
        );
        let ed25519 = Zeroizing::new(
            BASE64
                .decode(&file.ed25519)
                .context("the signing key's Ed25519 half is not base64")?,
        );
        let ml_dsa_87 = Zeroizing::new(
            BASE64
                .decode(&file.ml_dsa_87)
                .context("the signing key's ML-DSA-87 half is not base64")?,
        );
        Ok(Self {
            ed25519: Ed25519KeyPair::from_pkcs8(&ed25519)
                .map_err(|error| anyhow::anyhow!("the signing key's Ed25519 half: {error}"))?,
            ml_dsa_87: PqdsaKeyPair::from_pkcs8(&ML_DSA_87_SIGNING, &ml_dsa_87)
                .map_err(|error| anyhow::anyhow!("the signing key's ML-DSA-87 half: {error}"))?,
        })
    }

    /// The private key file's contents. Holds both private keys.
    pub fn to_key_file(&self) -> Result<Zeroizing<String>> {
        let ed25519 = self
            .ed25519
            .to_pkcs8()
            .map_err(|_| anyhow::anyhow!("encoding the Ed25519 key failed"))?;
        let ml_dsa_87 = self
            .ml_dsa_87
            .to_pkcs8v1()
            .map_err(|_| anyhow::anyhow!("encoding the ML-DSA-87 key failed"))?;
        let file = KeyFile {
            scheme: SCHEME.to_owned(),
            ed25519: BASE64.encode(ed25519.as_ref()),
            ml_dsa_87: BASE64.encode(ml_dsa_87.as_ref()),
        };
        let mut text = Zeroizing::new(serde_json::to_string_pretty(&file)?);
        text.push('\n');
        // Erase the base64 copies `file` holds too.
        let KeyFile {
            ed25519, ml_dsa_87, ..
        } = file;
        drop(Zeroizing::new(ed25519));
        drop(Zeroizing::new(ml_dsa_87));
        Ok(text)
    }

    /// This key's public half, as the trusted-key list names it.
    pub fn public_key(&self, id: &str) -> Result<TrustedKey> {
        check_key_id(id)?;
        let ed25519 = self.ed25519.public_key().as_ref();
        let ml_dsa_87 = self.ml_dsa_87.public_key().as_ref();
        ensure!(
            ed25519.len() == ED25519_PUBLIC_KEY_BYTES
                && ml_dsa_87.len() == ML_DSA_87_PUBLIC_KEY_BYTES,
            "aws-lc returned public keys of {} and {} bytes",
            ed25519.len(),
            ml_dsa_87.len()
        );
        Ok(TrustedKey {
            id: id.to_owned(),
            ed25519: ed25519.try_into().expect("length checked above"),
            ml_dsa_87: ml_dsa_87.to_vec(),
        })
    }

    /// Finds this key among `keys`, by its public half; a key no build trusts
    /// signs nothing.
    pub fn find_in<'k>(&self, keys: &'k [TrustedKey]) -> Result<&'k TrustedKey> {
        let ed25519 = self.ed25519.public_key().as_ref();
        let ml_dsa_87 = self.ml_dsa_87.public_key().as_ref();
        keys.iter()
            .find(|key| key.ed25519 == ed25519 && key.ml_dsa_87 == ml_dsa_87)
            .context("the signing key is not in the trusted key list, so no build would accept what it signs")
    }

    /// Signs `payload` as `key_id`, returning the envelope's bytes.
    pub fn sign(&self, key_id: &str, payload: &[u8]) -> Result<Vec<u8>> {
        check_key_id(key_id)?;
        let message = signed_message(payload);
        let ed25519 = self.ed25519.sign(&message);
        let mut ml_dsa_87 = vec![0; ML_DSA_87_SIGNING.signature_len()];
        let written = self
            .ml_dsa_87
            .sign(&message, &mut ml_dsa_87)
            .map_err(|_| anyhow::anyhow!("ML-DSA-87 signing failed"))?;
        ml_dsa_87.truncate(written);
        let envelope = Envelope {
            scheme: SCHEME.to_owned(),
            key_id: key_id.to_owned(),
            payload: BASE64.encode(payload),
            signature: Signatures {
                ed25519: BASE64.encode(ed25519.as_ref()),
                ml_dsa_87: BASE64.encode(&ml_dsa_87),
            },
        };
        let mut bytes = serde_json::to_vec_pretty(&envelope)?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

/// Signs `payload` with `key`, as the entry of `keys` it is, and checks the
/// result the way the updater will before returning it.
pub fn sign_payload(key: &SigningKey, keys: &[TrustedKey], payload: &[u8]) -> Result<Vec<u8>> {
    let trusted = key.find_in(keys)?;
    let envelope = key.sign(&trusted.id, payload)?;
    let verified = verify_envelope(&envelope, keys).context("the envelope just signed")?;
    ensure!(
        verified.payload == payload,
        "the envelope just signed carries another payload"
    );
    Ok(envelope)
}

#[cfg(test)]
#[path = "tests/signing.rs"]
mod tests;
