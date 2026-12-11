use super::*;
use serde_json::{Value, json};

const PAYLOAD: &[u8] = br#"{"schema": 1}"#;

fn signer(id: &str) -> (SigningKey, TrustedKey) {
    let key = SigningKey::generate().unwrap();
    let trusted = key.public_key(id).unwrap();
    (key, trusted)
}

fn envelope_json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

fn verify_error(envelope: &Value, keys: &[TrustedKey]) -> String {
    format!(
        "{:#}",
        verify_envelope(&serde_json::to_vec(envelope).unwrap(), keys).unwrap_err()
    )
}

#[test]
fn a_signed_envelope_verifies_and_yields_its_payload() {
    let (key, trusted) = signer("release-1");
    let envelope = key.sign("release-1", PAYLOAD).unwrap();
    let verified = verify_envelope(&envelope, &[trusted]).unwrap();
    assert_eq!(verified.key_id, "release-1");
    assert_eq!(verified.payload, PAYLOAD);
}

#[test]
fn the_envelope_names_the_scheme_and_carries_both_signatures() {
    let (key, _) = signer("release-1");
    let envelope = envelope_json(&key.sign("release-1", PAYLOAD).unwrap());
    assert_eq!(envelope["scheme"], SCHEME);
    assert_eq!(
        BASE64
            .decode(envelope["signature"]["ed25519"].as_str().unwrap())
            .unwrap()
            .len(),
        64
    );
    assert_eq!(
        BASE64
            .decode(envelope["signature"]["ml-dsa-87"].as_str().unwrap())
            .unwrap()
            .len(),
        ML_DSA_87_SIGNING.signature_len()
    );
}

#[test]
fn the_domain_names_the_scheme() {
    assert_eq!(
        DOMAIN,
        format!("zetta release manifest\0{SCHEME}\0").as_bytes()
    );
}

#[test]
fn either_signature_alone_is_not_enough() {
    let (key, trusted) = signer("release-1");
    let (other, _) = signer("release-1");
    let genuine = envelope_json(&key.sign("release-1", PAYLOAD).unwrap());
    let forged = envelope_json(&other.sign("release-1", PAYLOAD).unwrap());
    for (half, name) in [("ed25519", "Ed25519"), ("ml-dsa-87", "ML-DSA-87")] {
        // The other half is genuine; this one is a valid signature by
        // another key.
        let mut envelope = genuine.clone();
        envelope["signature"][half] = forged["signature"][half].clone();
        let error = verify_error(&envelope, std::slice::from_ref(&trusted));
        assert!(
            error.contains(&format!("{name} signature does not verify")),
            "{error}"
        );

        let mut missing = genuine.clone();
        missing["signature"].as_object_mut().unwrap().remove(half);
        let error = verify_error(&missing, std::slice::from_ref(&trusted));
        assert!(error.contains("not a signed envelope"), "{error}");

        let mut empty = genuine.clone();
        empty["signature"][half] = json!("");
        let error = verify_error(&empty, std::slice::from_ref(&trusted));
        assert!(error.contains("does not verify"), "{error}");
    }
}

#[test]
fn a_trusted_key_must_match_in_both_halves() {
    let (key, trusted) = signer("release-1");
    let (_, other) = signer("release-1");
    let envelope = key.sign("release-1", PAYLOAD).unwrap();
    let ed25519_mismatch = TrustedKey {
        ed25519: other.ed25519,
        ..trusted.clone()
    };
    let ml_dsa_mismatch = TrustedKey {
        ml_dsa_87: other.ml_dsa_87,
        ..trusted
    };
    for (keys, name) in [
        (ed25519_mismatch, "Ed25519"),
        (ml_dsa_mismatch, "ML-DSA-87"),
    ] {
        let error = format!("{:#}", verify_envelope(&envelope, &[keys]).unwrap_err());
        assert!(error.contains(name), "{error}");
    }
}

#[test]
fn a_signature_over_the_bare_payload_is_refused() {
    // Each half signed what a scheme without the domain prefix would have.
    let (key, trusted) = signer("release-1");
    let mut envelope = envelope_json(&key.sign("release-1", PAYLOAD).unwrap());
    let mut ml_dsa_87 = vec![0; ML_DSA_87_SIGNING.signature_len()];
    key.ml_dsa_87.sign(PAYLOAD, &mut ml_dsa_87).unwrap();
    for (half, signature) in [
        ("ed25519", key.ed25519.sign(PAYLOAD).as_ref().to_vec()),
        ("ml-dsa-87", ml_dsa_87),
    ] {
        let mut bare = envelope.clone();
        bare["signature"][half] = json!(BASE64.encode(signature));
        let error = verify_error(&bare, std::slice::from_ref(&trusted));
        assert!(error.contains("does not verify"), "{error}");
    }
    envelope["payload"] = json!(BASE64.encode(br#"{"schema": 2}"#));
    let error = verify_error(&envelope, &[trusted]);
    assert!(error.contains("does not verify"), "{error}");
}

#[test]
fn an_unknown_scheme_or_key_is_refused() {
    let (key, trusted) = signer("release-1");
    let genuine = envelope_json(&key.sign("release-1", PAYLOAD).unwrap());
    let mut scheme = genuine.clone();
    scheme["scheme"] = json!("ed25519");
    let error = verify_error(&scheme, std::slice::from_ref(&trusted));
    assert!(error.contains("\"ed25519\" scheme"), "{error}");

    let mut unknown = genuine;
    unknown["key_id"] = json!("release-9");
    let error = verify_error(&unknown, &[trusted]);
    assert!(error.contains("\"release-9\""), "{error}");
}

#[test]
fn fields_a_later_release_adds_are_ignored() {
    let (key, trusted) = signer("release-1");
    let mut envelope = envelope_json(&key.sign("release-1", PAYLOAD).unwrap());
    envelope["signature"]["slh-dsa"] = json!("AAAA");
    envelope["comment"] = json!("added later");
    let verified = verify_envelope(&serde_json::to_vec(&envelope).unwrap(), &[trusted]).unwrap();
    assert_eq!(verified.payload, PAYLOAD);
}

#[test]
fn a_signing_key_round_trips_through_its_file() {
    let (key, trusted) = signer("release-1");
    let text = key.to_key_file().unwrap();
    let file: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(file["scheme"], SCHEME);
    let read = SigningKey::from_key_file(&text).unwrap();
    assert_eq!(read.public_key("release-1").unwrap(), trusted);
    verify_envelope(&read.sign("release-1", PAYLOAD).unwrap(), &[trusted]).unwrap();
}

#[test]
fn a_malformed_key_file_is_refused() {
    let (key, _) = signer("release-1");
    let file: Value = serde_json::from_str(&key.to_key_file().unwrap()).unwrap();
    let mut extra = file.clone();
    extra["note"] = json!("x");
    let mut scheme = file.clone();
    scheme["scheme"] = json!("ed25519");
    let mut swapped = file.clone();
    swapped["ed25519"] = file["ml-dsa-87"].clone();
    for bad in [extra, scheme, swapped] {
        assert!(
            SigningKey::from_key_file(&bad.to_string()).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn signing_needs_a_key_the_list_trusts() {
    let (key, trusted) = signer("release-1");
    let (_, spare) = signer("release-2");
    let (stranger, _) = signer("release-3");
    let keys = [trusted, spare];
    let envelope = sign_payload(&key, &keys, PAYLOAD).unwrap();
    assert_eq!(envelope_json(&envelope)["key_id"], "release-1");
    let error = format!("{:#}", sign_payload(&stranger, &keys, PAYLOAD).unwrap_err());
    assert!(error.contains("not in the trusted key list"), "{error}");
}

/// An envelope signed once and committed, so a change to the envelope, the
/// signed message or the key encoding cannot pass unnoticed: every release
/// already published would stop verifying.
#[test]
fn a_committed_envelope_still_verifies() {
    let keys = crate::parse_trusted_keys(include_str!("fixtures/public-keys.txt")).unwrap();
    let verified = verify_envelope(include_bytes!("fixtures/zetta-update.json"), &keys).unwrap();
    assert_eq!(verified.key_id, "fixture-1");
    let release: crate::Release = serde_json::from_slice(&verified.payload).unwrap();
    assert_eq!(release.version, semver::Version::new(0, 1, 0));
}
