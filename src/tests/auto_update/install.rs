use super::*;
use async_compression::futures::bufread::GzipEncoder;
use async_tar::{Builder, Header};
use futures::{AsyncReadExt as _, executor::block_on};
use std::os::unix::fs::PermissionsExt as _;

const TARGET: &str = "x86_64-unknown-linux-gnu";

enum Item {
    Directory(&'static str),
    File(String, Vec<u8>, u32),
    Symlink(&'static str, &'static str),
    /// A file whose name is written into the header byte for byte, past the
    /// checks `Header::set_path` would make.
    RawName(&'static [u8]),
}

fn tar_gz(items: Vec<Item>) -> Vec<u8> {
    block_on(async {
        let mut builder = Builder::new(Vec::new());
        for item in items {
            let mut header = Header::new_gnu();
            let data = match item {
                Item::Directory(path) => {
                    header.set_path(path).unwrap();
                    header.set_entry_type(EntryType::Directory);
                    header.set_mode(0o755);
                    Vec::new()
                }
                Item::File(path, data, mode) => {
                    header.set_path(path).unwrap();
                    header.set_entry_type(EntryType::Regular);
                    header.set_mode(mode);
                    data
                }
                Item::Symlink(path, target) => {
                    header.set_path(path).unwrap();
                    header.set_entry_type(EntryType::Symlink);
                    header.set_link_name(target).unwrap();
                    header.set_mode(0o777);
                    Vec::new()
                }
                Item::RawName(name) => {
                    header.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name);
                    header.set_entry_type(EntryType::Regular);
                    header.set_mode(0o644);
                    b"escaped".to_vec()
                }
            };
            header.set_size(data.len() as u64);
            header.set_cksum();
            builder.append(&header, data.as_slice()).await.unwrap();
        }
        let tar = builder.into_inner().await.unwrap();
        let mut gzipped = Vec::new();
        GzipEncoder::new(futures::io::BufReader::new(tar.as_slice()))
            .read_to_end(&mut gzipped)
            .await
            .unwrap();
        gzipped
    })
}

fn marker(version: &str, target: &str) -> Vec<u8> {
    serde_json::to_vec(&ReleaseMarker {
        layout: 1,
        channel: "stable".to_owned(),
        target: target.to_owned(),
        version: Version::parse(version).unwrap(),
    })
    .unwrap()
}

/// A package whose `bin/zetta` reports `reports` as its version.
fn package(version: &str, reports: &str) -> Vec<Item> {
    vec![
        Item::Directory("zetta.app"),
        Item::Directory("zetta.app/bin"),
        Item::File(
            "zetta.app/bin/zetta".to_owned(),
            format!("#!/bin/sh\necho 'Zetta {reports}'\necho 'CONTROL_VERSION=1'\n").into_bytes(),
            0o755,
        ),
        Item::File(
            format!("zetta.app/{RELEASE_MARKER}"),
            marker(version, TARGET),
            0o644,
        ),
    ]
}

/// Unpacks `items` into a fresh directory and returns it.
fn unpacked(items: Vec<Item>) -> (tempfile::TempDir, Result<()>) {
    let directory = tempfile::tempdir().unwrap();
    let archive = directory.path().join("package.tar.gz");
    fs::write(&archive, tar_gz(items)).unwrap();
    let result = block_on(unpack(&archive, directory.path()));
    (directory, result)
}

fn unpack_error(items: Vec<Item>) -> String {
    format!("{:#}", unpacked(items).1.unwrap_err())
}

#[test]
fn a_release_package_unpacks_with_its_executable_bit() {
    let (directory, result) = unpacked(package("0.2.0", "0.2.0"));
    result.unwrap();
    let zetta = directory.path().join("zetta.app/bin/zetta");
    assert_eq!(
        fs::metadata(&zetta).unwrap().permissions().mode() & 0o777,
        0o755
    );
    check_generation(
        &directory.path().join(APP_DIRECTORY),
        TARGET,
        &Version::new(0, 2, 0),
    )
    .unwrap();
}

#[test]
fn a_link_in_the_package_is_refused() {
    let mut items = package("0.2.0", "0.2.0");
    items.push(Item::Symlink("zetta.app/bin/sh", "/bin/sh"));
    assert!(unpack_error(items).contains("Symlink"));
}

#[test]
fn a_path_climbing_out_of_the_package_is_refused() {
    let mut items = package("0.2.0", "0.2.0");
    items.push(Item::RawName(b"zetta.app/../escaped"));
    let (directory, result) = unpacked(items);
    assert!(format!("{:#}", result.unwrap_err()).contains("plain relative path"));
    assert!(!directory.path().join("escaped").exists());
}

#[test]
fn an_absolute_path_is_refused() {
    let mut items = package("0.2.0", "0.2.0");
    items.push(Item::RawName(b"/tmp/zetta-update-escaped"));
    assert!(unpack_error(items).contains("outside zetta.app/"));
}

#[test]
fn anything_beside_zetta_app_is_refused() {
    let mut items = package("0.2.0", "0.2.0");
    items.push(Item::File("other/file".to_owned(), b"x".to_vec(), 0o644));
    assert!(unpack_error(items).contains("outside zetta.app/"));
}

#[test]
fn the_same_path_twice_is_refused() {
    let mut items = package("0.2.0", "0.2.0");
    items.push(Item::File(
        "zetta.app/bin/zetta".to_owned(),
        b"#!/bin/sh\n".to_vec(),
        0o755,
    ));
    assert!(unpack_error(items).contains("twice"));
}

#[test]
fn a_generation_for_another_target_or_version_is_refused() {
    let (directory, result) = unpacked(package("0.2.0", "0.2.0"));
    result.unwrap();
    let generation = directory.path().join(APP_DIRECTORY);
    let error = check_generation(
        &generation,
        "aarch64-unknown-linux-gnu",
        &Version::new(0, 2, 0),
    )
    .unwrap_err();
    assert!(error.to_string().contains("built for"), "{error}");
    let error = check_generation(&generation, TARGET, &Version::new(0, 3, 0)).unwrap_err();
    assert!(error.to_string().contains("manifest says"), "{error}");
    fs::remove_file(generation.join(RELEASE_MARKER)).unwrap();
    let error = check_generation(&generation, TARGET, &Version::new(0, 2, 0)).unwrap_err();
    assert!(error.to_string().contains("no release marker"), "{error}");
}

/// An installed `zetta.app` reporting `version`, in a fresh parent directory.
fn installed(version: &str) -> (tempfile::TempDir, Installation) {
    let parent = tempfile::tempdir().unwrap();
    let archive = parent.path().join("installed.tar.gz");
    fs::write(&archive, tar_gz(package(version, version))).unwrap();
    block_on(unpack(&archive, parent.path())).unwrap();
    fs::remove_file(&archive).unwrap();
    let installation = Installation::at(parent.path().join(APP_DIRECTORY)).unwrap();
    (parent, installation)
}

/// A staged generation of `version` whose `bin/zetta` reports `reports`.
fn staged(installation: &Installation, version: &str, reports: &str) -> Staging {
    let staging = installation.staging().unwrap();
    fs::write(staging.package_path(), tar_gz(package(version, reports))).unwrap();
    block_on(unpack(&staging.package_path(), staging.directory())).unwrap();
    staging
}

fn installed_version(root: &Path) -> Version {
    Installation::at(root.to_owned())
        .unwrap()
        .marker
        .unwrap()
        .version
}

#[test]
fn activating_swaps_in_the_new_generation_and_keeps_the_old_one() {
    let (_parent, installation) = installed("0.1.0");
    let staging = staged(&installation, "0.2.0", "0.2.0");
    record_sequence(&staging.generation(), 42).unwrap();
    let previous = activate(&installation, &staging.generation(), |root| {
        verify_version(root, &Version::new(0, 2, 0))
    })
    .unwrap();
    assert_eq!(installed_version(&installation.root), Version::new(0, 2, 0));
    assert_eq!(installed_version(&previous), Version::new(0, 1, 0));
    assert_eq!(
        Installation::at(installation.root.clone())
            .unwrap()
            .sequence,
        42
    );
    assert!(!staging.generation().exists());
}

#[test]
fn a_generation_that_reports_another_version_is_rolled_back() {
    let (_parent, installation) = installed("0.1.0");
    let staging = staged(&installation, "0.2.0", "0.1.9");
    let error = activate(&installation, &staging.generation(), |root| {
        verify_version(root, &Version::new(0, 2, 0))
    })
    .unwrap_err();
    assert!(format!("{error:#}").contains("rolled back"), "{error:#}");
    assert_eq!(installed_version(&installation.root), Version::new(0, 1, 0));
    assert_eq!(
        installed_version(&staging.generation()),
        Version::new(0, 2, 0)
    );
    assert!(!installation.previous_path().unwrap().exists());
}

#[test]
fn a_second_update_replaces_the_kept_generation() {
    let (_parent, installation) = installed("0.1.0");
    for version in ["0.2.0", "0.3.0"] {
        let staging = staged(&installation, version, version);
        activate(&installation, &staging.generation(), |_| Ok(())).unwrap();
    }
    assert_eq!(installed_version(&installation.root), Version::new(0, 3, 0));
    assert_eq!(
        installed_version(&installation.previous_path().unwrap()),
        Version::new(0, 2, 0)
    );
}

#[test]
fn recovery_restores_a_swapped_out_installation_and_clears_staging() {
    let (parent, installation) = installed("0.1.0");
    let leftover = installation.staging().unwrap().directory().to_owned();
    // Keep the directory past the `TempDir`'s drop, as a crash would.
    fs::create_dir_all(leftover.join("zetta.app")).unwrap();
    let swap = parent.path().join(".zetta.app.swap");
    fs::rename(&installation.root, &swap).unwrap();
    installation.recover().unwrap();
    assert_eq!(installed_version(&installation.root), Version::new(0, 1, 0));
    assert!(!swap.exists());
    assert!(!leftover.exists());
}

#[test]
fn only_one_update_holds_the_lock() {
    let (_parent, installation) = installed("0.1.0");
    let held = installation.lock().unwrap();
    let error = installation.lock().err().unwrap();
    assert!(error.to_string().contains("already updating"), "{error}");
    drop(held);
    installation.lock().unwrap();
}

#[test]
fn a_source_installation_is_replaced_only_when_migrating_a_user_install() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join(APP_DIRECTORY);
    fs::create_dir_all(root.join("bin")).unwrap();
    let installation = Installation::at(root).unwrap();
    assert!(installation.marker.is_none());
    let error = installation.check_replaceable(TARGET, false).unwrap_err();
    assert!(error.to_string().contains("make install"), "{error}");
    installation.check_replaceable(TARGET, true).unwrap();

    let elsewhere = parent.path().join("usr");
    fs::create_dir_all(elsewhere.join("bin")).unwrap();
    let error = Installation::at(elsewhere)
        .unwrap()
        .check_replaceable(TARGET, true)
        .unwrap_err();
    assert!(error.to_string().contains("named zetta.app"), "{error}");
}

#[test]
fn a_release_installation_for_another_target_is_not_replaced() {
    let (_parent, installation) = installed("0.1.0");
    installation.check_replaceable(TARGET, false).unwrap();
    let error = installation
        .check_replaceable("aarch64-unknown-linux-gnu", false)
        .unwrap_err();
    assert!(error.to_string().contains("built for"), "{error}");
}
