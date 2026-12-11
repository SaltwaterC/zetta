//! `zetta-release` end to end, as the release workflow runs it: two keys, a
//! signed manifest, and a check of it.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn zetta_release(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zetta-release"))
        .args(arguments)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn keygen(directory: &Path, id: &str) -> String {
    let path = directory.join(format!("{id}.json"));
    stdout(&zetta_release(&[
        "keygen",
        "--key-id",
        id,
        "--out",
        path.to_str().unwrap(),
    ]))
    .trim()
    .to_owned()
}

#[test]
fn a_release_signed_by_one_key_verifies_against_the_list() {
    let directory = tempfile::tempdir().unwrap();
    let directory = directory.path();
    let public_keys = format!(
        "{},{}",
        keygen(directory, "release-1"),
        keygen(directory, "release-2")
    );
    assert!(public_keys.starts_with("release-1=ed25519+ml-dsa-87:"));
    let package = directory.join("zetta-1.2.3-x86_64-unknown-linux-gnu.tar.gz");
    fs::write(&package, b"package").unwrap();
    let manifest = directory.join("zetta-update.json");
    let manifest = manifest.to_str().unwrap();

    let signed = stdout(&zetta_release(&[
        "sign",
        "-k",
        directory.join("release-2.json").to_str().unwrap(),
        "-p",
        &public_keys,
        "-v",
        "1.2.3",
        "-t",
        "v1.2.3",
        "-b",
        "https://example.com/download/v1.2.3",
        "-o",
        manifest,
        package.to_str().unwrap(),
    ]));
    assert!(signed.contains("signed by release-2"), "{signed}");

    let payload = stdout(&zetta_release(&["verify", "-p", &public_keys, manifest]));
    assert!(payload.contains("\"version\": \"1.2.3\""), "{payload}");
    assert!(payload.contains("x86_64-unknown-linux-gnu"), "{payload}");

    // The manifest only verifies against keys that include its signer.
    let other = format!(
        "{},{}",
        keygen(directory, "release-1b"),
        keygen(directory, "release-2b")
    );
    let refused = zetta_release(&["verify", "-p", &other, manifest]);
    assert!(!refused.status.success());

    let mut envelope: serde_json::Value =
        serde_json::from_slice(&fs::read(manifest).unwrap()).unwrap();
    envelope["key_id"] = serde_json::json!("release-1");
    fs::write(manifest, envelope.to_string()).unwrap();
    let refused = zetta_release(&["verify", "-p", &public_keys, manifest]);
    let error = String::from_utf8_lossy(&refused.stderr);
    assert!(error.contains("does not verify"), "{error}");
}

#[test]
fn keygen_never_replaces_a_key() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("key.json");
    fs::write(&path, "kept").unwrap();
    let output = zetta_release(&["keygen", "-i", "release-1", "-o", path.to_str().unwrap()]);
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(&path).unwrap(), "kept");
}

#[test]
fn a_key_outside_the_list_signs_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let directory = directory.path();
    let public_keys = format!(
        "{},{}",
        keygen(directory, "release-1"),
        keygen(directory, "release-2")
    );
    keygen(directory, "stranger");
    let package = directory.join("zetta-1.2.3-x86_64-unknown-linux-gnu.tar.gz");
    fs::write(&package, b"package").unwrap();
    let output_path = directory.join("zetta-update.json");
    let output = zetta_release(&[
        "sign",
        "-k",
        directory.join("stranger.json").to_str().unwrap(),
        "-p",
        &public_keys,
        "-v",
        "1.2.3",
        "-t",
        "v1.2.3",
        "-b",
        "https://example.com",
        "-o",
        output_path.to_str().unwrap(),
        package.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert!(!output_path.exists());
}
