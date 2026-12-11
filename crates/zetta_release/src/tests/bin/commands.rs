use std::path::PathBuf;

use super::*;
use semver::Version;

const NOW: u64 = 1_800_000_000;

fn sign_args(directory: &Path, packages: &[&str]) -> SignArgs {
    SignArgs {
        key: directory.join("key.json"),
        public_keys: String::new(),
        version: Version::new(1, 2, 3),
        tag: "v1.2.3".to_owned(),
        commit: Some("abc".to_owned()),
        base_url: "https://example.com/download/v1.2.3/".to_owned(),
        release_notes: None,
        sequence: None,
        expires_days: 30,
        output: directory.join("zetta-update.json"),
        packages: packages
            .iter()
            .map(|name| directory.join(name))
            .collect::<Vec<PathBuf>>(),
    }
}

#[test]
fn a_package_names_its_target() {
    assert_eq!(
        package_target("zetta-1.2.3-x86_64-unknown-linux-gnu.tar.gz", "1.2.3").unwrap(),
        "x86_64-unknown-linux-gnu"
    );
    for name in [
        "zetta-1.2.4-x86_64-unknown-linux-gnu.tar.gz",
        "zetta-1.2.3-.tar.gz",
        "zetta-1.2.3-x86_64.zip",
        "other-1.2.3-x86_64.tar.gz",
        "zetta-1.2.3-x86 64.tar.gz",
        "zetta-1.2.3x86_64.tar.gz",
    ] {
        assert!(package_target(name, "1.2.3").is_err(), "{name}");
    }
}

#[test]
fn a_release_describes_each_package_by_size_and_hash() {
    let directory = tempfile::tempdir().unwrap();
    let names = [
        "zetta-1.2.3-x86_64-unknown-linux-gnu.tar.gz",
        "zetta-1.2.3-aarch64-unknown-linux-gnu.tar.gz",
    ];
    fs::write(directory.path().join(names[0]), b"abc").unwrap();
    fs::write(directory.path().join(names[1]), b"").unwrap();
    let release = describe_release(&sign_args(directory.path(), &names), NOW).unwrap();

    let x86 = &release.packages["x86_64-unknown-linux-gnu"];
    assert_eq!(
        x86.url,
        format!("https://example.com/download/v1.2.3/{}", names[0])
    );
    assert_eq!(x86.size, 3);
    // FIPS 180-2, appendix B.1.
    assert_eq!(
        x86.sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(release.sequence, NOW);
    assert_eq!(release.published_at, NOW);
    assert_eq!(release.expires_at, NOW + 30 * SECONDS_PER_DAY);
    assert_eq!(release.commit.as_deref(), Some("abc"));

    // An empty package is described, and refused by the check signing runs.
    let error = format!("{:#}", check_release(&release, NOW).unwrap_err());
    assert!(error.contains("empty"), "{error}");
}

#[test]
fn two_packages_for_one_target_are_refused() {
    let directory = tempfile::tempdir().unwrap();
    let name = "zetta-1.2.3-x86_64-unknown-linux-gnu.tar.gz";
    fs::write(directory.path().join(name), b"abc").unwrap();
    let mut args = sign_args(directory.path(), &[name]);
    args.packages.push(args.packages[0].clone());
    let error = format!("{:#}", describe_release(&args, NOW).unwrap_err());
    assert!(error.contains("two packages"), "{error}");
}

#[cfg(unix)]
#[test]
fn a_private_key_file_is_its_owners_alone_and_never_replaced() {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("key.json");
    private_file::create(&path).unwrap();
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert!(private_file::create(&path).is_err());
}
