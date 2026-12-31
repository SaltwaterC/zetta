use super::*;

const TARGET: &str = "x86_64-unknown-linux-gnu";

fn marker(layout: u32) -> ReleaseMarker {
    ReleaseMarker {
        layout,
        channel: "stable".to_owned(),
        target: TARGET.to_owned(),
        version: Version::new(0, 1, 0),
    }
}

/// An installation holding only its release marker, in a fresh parent
/// directory.
fn installed(layout: u32) -> (tempfile::TempDir, Installation) {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join(APP_DIRECTORY);
    let path = root.join(RELEASE_MARKER);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec(&marker(layout)).unwrap()).unwrap();
    let installation = Installation::at(root).unwrap();
    assert_eq!(installation.marker, Some(marker(layout)));
    (parent, installation)
}

#[test]
fn only_one_update_holds_the_lock() {
    let (_parent, installation) = installed(1);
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
    fs::create_dir_all(&root).unwrap();
    let installation = Installation::at(root).unwrap();
    assert!(installation.marker.is_none());
    let error = installation.check_replaceable(TARGET, false).unwrap_err();
    assert!(error.to_string().contains("make install"), "{error}");
    installation.check_replaceable(TARGET, true).unwrap();

    let elsewhere = parent.path().join("usr");
    fs::create_dir_all(&elsewhere).unwrap();
    let error = Installation::at(elsewhere)
        .unwrap()
        .check_replaceable(TARGET, true)
        .unwrap_err();
    assert!(error.to_string().contains("--migrate"), "{error}");
}

#[test]
fn a_release_installation_for_another_target_is_not_replaced() {
    let (_parent, installation) = installed(1);
    installation.check_replaceable(TARGET, false).unwrap();
    let error = installation
        .check_replaceable("aarch64-unknown-linux-gnu", false)
        .unwrap_err();
    assert!(error.to_string().contains("built for"), "{error}");
}

#[test]
fn the_marker_decides_what_an_installation_is_replaced_with() {
    for format in PackageFormat::ALL {
        let (_parent, installation) = installed(format.layout());
        assert_eq!(installation.format().unwrap(), format);
    }
    let (_parent, installation) = installed(99);
    let error = installation.format().unwrap_err();
    assert!(error.to_string().contains("layout 99"), "{error}");
}

#[test]
fn the_recorded_sequence_is_read_back() {
    let (_parent, installation) = installed(1);
    assert_eq!(installation.sequence, 0);
    record_sequence(&installation.state_path().unwrap(), 42).unwrap();
    assert_eq!(Installation::at(installation.root).unwrap().sequence, 42);
}

/// A release that needs a library this system lacks fails in the loader, whose
/// message is the only thing that names the library.
#[cfg(unix)]
#[test]
fn a_release_that_does_not_start_says_why() {
    use std::os::unix::fs::PermissionsExt as _;

    let root = tempfile::tempdir().unwrap();
    let zetta = root.path().join(ZETTA);
    fs::create_dir_all(zetta.parent().unwrap()).unwrap();
    fs::write(
        &zetta,
        "#!/bin/sh\necho 'zetta: error while loading shared libraries: libxcb.so.1' >&2\nexit 127\n",
    )
    .unwrap();
    fs::set_permissions(&zetta, fs::Permissions::from_mode(0o755)).unwrap();
    let error = verify_version(root.path(), &Version::new(0, 2, 0)).unwrap_err();
    assert!(error.to_string().contains("libxcb.so.1"), "{error}");
}
