use super::*;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::json;
use zetta_release::SigningKey;

const NOW: u64 = 1_800_000_000;
const TARGET: &str = "x86_64-unknown-linux-gnu";

struct Signer {
    key: SigningKey,
    id: &'static str,
}

impl Signer {
    fn new(id: &'static str) -> Self {
        Self {
            key: SigningKey::generate().unwrap(),
            id,
        }
    }

    fn trusted(&self) -> TrustedKey {
        self.key.public_key(self.id).unwrap()
    }

    fn envelope(&self, payload: &serde_json::Value) -> Vec<u8> {
        self.key
            .sign(self.id, &serde_json::to_vec(payload).unwrap())
            .unwrap()
    }
}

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
                "sha512": "01".repeat(64),
                "layout": 1,
            }
        }
    })
}

// The envelope, its signatures and the payload checks are tested where they
// live, in `crates/zetta_release`; these cover the updater's use of them.

#[test]
fn a_signed_manifest_verifies_and_describes_its_release() {
    let signer = Signer::new("release-1");
    let spare = Signer::new("release-spare");
    let release = verify_manifest(
        &signer.envelope(&payload()),
        &[signer.trusted(), spare.trusted()],
        NOW,
    )
    .unwrap();
    assert_eq!(release.version, Version::new(0, 2, 0));
    assert_eq!(release.sequence, 100);
    assert_eq!(release.packages[TARGET].size, 1234);
}

#[test]
fn a_manifest_signed_by_any_trusted_key_verifies() {
    let first = Signer::new("release-1");
    let second = Signer::new("release-2");
    let third = Signer::new("release-3");
    let trusted = [first.trusted(), second.trusted(), third.trusted()];
    for signer in [&first, &second, &third] {
        verify_manifest(&signer.envelope(&payload()), &trusted, NOW).unwrap();
    }
}

#[test]
fn a_tampered_payload_is_refused() {
    let signer = Signer::new("release-1");
    let mut envelope: serde_json::Value =
        serde_json::from_slice(&signer.envelope(&payload())).unwrap();
    let mut tampered = payload();
    tampered["packages"][TARGET]["url"] = json!("https://example.com/evil.tar.gz");
    envelope["payload"] = json!(BASE64.encode(serde_json::to_vec(&tampered).unwrap()));
    let error = verify_manifest(
        &serde_json::to_vec(&envelope).unwrap(),
        &[signer.trusted()],
        NOW,
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("does not verify"),
        "{error:#}"
    );
}

#[test]
fn a_manifest_signed_by_another_key_under_a_trusted_id_is_refused() {
    let trusted = [
        Signer::new("release-1").trusted(),
        Signer::new("release-2").trusted(),
    ];
    for impostor in [Signer::new("release-1"), Signer::new("release-2")] {
        let error = verify_manifest(&impostor.envelope(&payload()), &trusted, NOW).unwrap_err();
        assert!(
            format!("{error:#}").contains("does not verify"),
            "{error:#}"
        );
    }
}

#[test]
fn a_manifest_signed_by_a_retired_or_unknown_key_is_refused() {
    // After rotations a build trusts release-3 and release-4; release-1 was
    // dropped, and release-5 is not one it knows.
    let trusted = [
        Signer::new("release-3").trusted(),
        Signer::new("release-4").trusted(),
    ];
    for other in [Signer::new("release-1"), Signer::new("release-5")] {
        let error = verify_manifest(&other.envelope(&payload()), &trusted, NOW).unwrap_err();
        assert!(
            format!("{error:#}").contains(&format!("{:?}", other.id)),
            "{error:#}"
        );
    }
}

#[test]
fn a_payload_is_checked_once_its_signatures_verify() {
    let signer = Signer::new("release-1");
    let mut expired = payload();
    expired["expires_at"] = json!(NOW - 1);
    let error = verify_manifest(&signer.envelope(&expired), &[signer.trusted()], NOW).unwrap_err();
    assert!(format!("{error:#}").contains("expired"), "{error:#}");
}

#[test]
fn a_build_trusts_no_release_keys_or_at_least_two() {
    let keys = embedded_keys().unwrap();
    match EMBEDDED_KEYS {
        None => assert!(keys.is_empty()),
        Some(_) => assert!(keys.len() >= 2, "{keys:?}"),
    }
}

fn release() -> Release {
    serde_json::from_value(payload()).unwrap()
}

fn installed(version: &str, sequence: u64) -> Installed {
    Installed {
        version: Version::parse(version).unwrap(),
        sequence,
    }
}

#[test]
fn a_newer_version_is_offered() {
    let release = release();
    assert_eq!(
        offer(
            &release,
            &installed("0.1.0", 50),
            TARGET,
            PackageFormat::Directory,
            false
        )
        .unwrap(),
        Offer::Update(&release.packages[TARGET])
    );
}

#[test]
fn the_same_or_an_older_version_is_current_unless_reinstalling() {
    let release = release();
    assert_eq!(
        offer(
            &release,
            &installed("0.2.0", 100),
            TARGET,
            PackageFormat::Directory,
            false
        )
        .unwrap(),
        Offer::Current
    );
    assert_eq!(
        offer(
            &release,
            &installed("0.3.0", 0),
            TARGET,
            PackageFormat::Directory,
            true
        )
        .unwrap(),
        Offer::Current
    );
    assert_eq!(
        offer(
            &release,
            &installed("0.2.0", 0),
            TARGET,
            PackageFormat::Directory,
            true
        )
        .unwrap(),
        Offer::Update(&release.packages[TARGET])
    );
}

#[test]
fn build_metadata_does_not_make_a_version_newer() {
    let release = release();
    assert_eq!(
        offer(
            &release,
            &installed("0.2.0+local", 0),
            TARGET,
            PackageFormat::Directory,
            false
        )
        .unwrap(),
        Offer::Current
    );
}

#[test]
fn a_replayed_older_manifest_is_refused() {
    let release = release();
    let error = offer(
        &release,
        &installed("0.1.0", 101),
        TARGET,
        PackageFormat::Directory,
        false,
    )
    .unwrap_err();
    assert!(error.to_string().contains("older"), "{error}");
}

#[test]
fn a_release_without_this_target_or_with_another_layout_is_refused() {
    let release = release();
    assert!(
        offer(
            &release,
            &installed("0.1.0", 0),
            "aarch64-unknown-linux-gnu",
            PackageFormat::Directory,
            false
        )
        .is_err()
    );
    let mut relaid = release.clone();
    relaid.packages.get_mut(TARGET).unwrap().layout = 2;
    let error = offer(
        &relaid,
        &installed("0.1.0", 0),
        TARGET,
        PackageFormat::Directory,
        false,
    )
    .unwrap_err();
    assert!(error.to_string().contains("layout 2"), "{error}");
}

#[test]
fn each_format_is_offered_its_own_package() {
    let mut release = release();
    let mut deb = release.packages[TARGET].clone();
    deb.layout = PackageFormat::Deb.layout();
    release
        .packages
        .insert(PackageFormat::Deb.manifest_key(TARGET), deb.clone());
    let offered = |format| offer(&release, &installed("0.1.0", 0), TARGET, format, false).unwrap();
    assert_eq!(offered(PackageFormat::Deb), Offer::Update(&deb));
    assert_eq!(
        offered(PackageFormat::Directory),
        Offer::Update(&release.packages[TARGET])
    );
}

#[test]
fn only_a_prerelease_is_offered_a_prerelease() {
    let mut beta = release();
    beta.version = Version::parse("0.2.0-beta1").unwrap();
    beta.channel = "beta".to_owned();
    let offered = |release: &Release, version| {
        offer(
            release,
            &installed(version, 0),
            TARGET,
            PackageFormat::Directory,
            false,
        )
        .map(|offer| offer != Offer::Current)
    };
    let error = offered(&beta, "0.1.0").unwrap_err();
    assert!(error.to_string().contains("prerelease"), "{error}");
    assert!(offered(&beta, "0.2.0-beta0").unwrap());
    // And the release the betas lead to is an update for them.
    assert!(offered(&release(), "0.2.0-beta1").unwrap());
}
