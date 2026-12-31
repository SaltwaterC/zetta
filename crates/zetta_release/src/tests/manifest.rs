use super::*;
use crate::SigningKey;
use serde_json::json;

const NOW: u64 = 1_800_000_000;
const TARGET: &str = "x86_64-unknown-linux-gnu";
const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn payload() -> serde_json::Value {
    json!({
        "schema": 1,
        "channel": "stable",
        "sequence": 100,
        "version": "0.2.0",
        "tag": "v0.2.0",
        "commit": "abc",
        "published_at": NOW - 60,
        "expires_at": NOW + 86_400,
        "release_notes": "https://github.com/SaltwaterC/zetta/releases/tag/v0.2.0",
        "packages": {
            TARGET: {
                "url": "https://github.com/SaltwaterC/zetta/releases/download/v0.2.0/zetta-0.2.0-x86_64-unknown-linux-gnu.tar.gz",
                "size": 1234,
                "sha512": SHA,
                "layout": 1,
            }
        }
    })
}

/// Signs `payload` and runs it through what `zetta update` does.
fn verify(payload: &serde_json::Value) -> Result<Release> {
    let key = SigningKey::generate().unwrap();
    let trusted = key.public_key("release-1").unwrap();
    let envelope = key
        .sign("release-1", &serde_json::to_vec(payload).unwrap())
        .unwrap();
    verify_release(&envelope, &[trusted], NOW)
}

fn error_of(payload: &serde_json::Value) -> String {
    format!("{:#}", verify(payload).unwrap_err())
}

#[test]
fn a_signed_manifest_describes_its_release() {
    let release = verify(&payload()).unwrap();
    assert_eq!(release.version, Version::new(0, 2, 0));
    assert_eq!(release.sequence, 100);
    assert_eq!(release.commit.as_deref(), Some("abc"));
    assert_eq!(release.packages[TARGET].size, 1234);
}

#[test]
fn a_release_round_trips_through_its_payload() {
    let release: Release = serde_json::from_value(payload()).unwrap();
    let written = serde_json::to_value(&release).unwrap();
    assert_eq!(written, payload());
}

#[test]
fn optional_fields_may_be_absent() {
    let mut minimal = payload();
    let fields = minimal.as_object_mut().unwrap();
    fields.remove("commit");
    fields.remove("release_notes");
    let release = verify(&minimal).unwrap();
    assert_eq!(release.commit, None);
    assert!(
        !serde_json::to_string(&release)
            .unwrap()
            .contains("release_notes")
    );
}

#[test]
fn an_expired_manifest_is_refused() {
    let mut expired = payload();
    expired["expires_at"] = json!(NOW - 1);
    assert!(error_of(&expired).contains("expired"));
}

#[test]
fn a_prerelease_on_the_stable_channel_is_refused() {
    let mut prerelease = payload();
    prerelease["version"] = json!("0.2.0-beta.1");
    assert!(error_of(&prerelease).contains("belongs on the beta channel"));
}

#[test]
fn the_beta_channel_carries_prereleases_only() {
    let mut beta = payload();
    beta["channel"] = json!("beta");
    assert!(error_of(&beta).contains("belongs on the stable channel"));
    beta["version"] = json!("0.2.0-beta0");
    assert_eq!(verify(&beta).unwrap().channel, BETA_CHANNEL);
}

#[test]
fn every_format_has_its_own_layout_number_and_key() {
    for format in PackageFormat::ALL {
        assert_eq!(PackageFormat::from_layout(format.layout()), Some(format));
    }
    assert_eq!(PackageFormat::from_layout(0), None);
    // What a Linux target publishes must not collide.
    assert_ne!(
        PackageFormat::Directory.manifest_key(TARGET),
        PackageFormat::Deb.manifest_key(TARGET)
    );
}

#[test]
fn a_package_of_an_unknown_layout_does_not_spoil_the_release() {
    let mut newer = payload();
    newer["packages"][TARGET]["layout"] = json!(99);
    verify(&newer).unwrap();
}

#[test]
fn an_unknown_schema_or_channel_is_refused() {
    let mut schema = payload();
    schema["schema"] = json!(2);
    assert!(error_of(&schema).contains("schema 2"));
    let mut channel = payload();
    channel["channel"] = json!("preview");
    assert!(error_of(&channel).contains("preview"));
}

#[test]
fn package_urls_must_be_https_except_on_loopback() {
    for (url, accepted) in [
        ("http://example.com/zetta.tar.gz", false),
        ("ftp://example.com/zetta.tar.gz", false),
        ("https://user:secret@example.com/zetta.tar.gz", false),
        ("http://127.0.0.1:8000/zetta.tar.gz", true),
        ("http://localhost:8000/zetta.tar.gz", true),
        ("http://[::1]:8000/zetta.tar.gz", true),
    ] {
        let mut release = payload();
        release["packages"][TARGET]["url"] = json!(url);
        assert_eq!(verify(&release).is_ok(), accepted, "{url}");
    }
}

#[test]
fn a_malformed_hash_or_empty_package_is_refused() {
    let mut short = payload();
    short["packages"][TARGET]["sha512"] = json!("abc");
    assert!(error_of(&short).contains("SHA-512"));
    let mut empty = payload();
    empty["packages"][TARGET]["size"] = json!(0);
    assert!(error_of(&empty).contains("empty"));
}

#[test]
fn a_payload_that_is_not_a_release_is_refused_after_verifying() {
    let error = error_of(&json!({"schema": 1}));
    assert!(error.contains("malformed"), "{error}");
}

#[test]
fn times_format_as_utc() {
    assert_eq!(format_unix_time(NOW), "2027-01-15 08:00 UTC");
    assert_eq!(
        format_unix_time(u64::MAX),
        format!("Unix time {}", u64::MAX)
    );
}
