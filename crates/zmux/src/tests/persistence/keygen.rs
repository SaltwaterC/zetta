use super::*;

#[test]
fn a_new_identity_opens_what_is_sealed_to_the_recipient_it_returns() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("age-identity.txt");

    let recipient = write_new_identity(&path).unwrap().to_string();
    assert!(recipient.starts_with(POST_QUANTUM_RECIPIENT_PREFIX));

    let sealed = RecipientSet::parse(std::slice::from_ref(&recipient))
        .unwrap()
        .encrypt(b"sealed to a generated identity")
        .unwrap();
    // Read the way `zmux resume` and Zetta read a configured identity.
    let identities = IdentitySet::from_paths(std::slice::from_ref(&path)).unwrap();
    assert_eq!(
        *identities.decrypt(&sealed).unwrap(),
        b"sealed to a generated identity"
    );
    // The recipient can be read back out of the file, as from `age-keygen`'s.
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.lines()
            .any(|line| line == format!("# public key: {recipient}")),
        "{text}"
    );
}

#[test]
fn each_identity_is_new() {
    let directory = tempfile::tempdir().unwrap();
    let first = write_new_identity(&directory.path().join("one.txt")).unwrap();
    let second = write_new_identity(&directory.path().join("two.txt")).unwrap();
    assert_ne!(first, second);
}

#[test]
fn an_existing_file_is_never_replaced() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("age-identity.txt");
    fs::write(&path, b"AGE-SECRET-KEY-PQ-1 an identity already in use\n").unwrap();

    let error = format!("{:#}", write_new_identity(&path).unwrap_err());
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(
        fs::read(&path).unwrap(),
        b"AGE-SECRET-KEY-PQ-1 an identity already in use\n"
    );
}

#[cfg(unix)]
#[test]
fn a_link_at_the_path_is_refused_rather_than_written_through() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("elsewhere");
    let path = directory.path().join("age-identity.txt");
    std::os::unix::fs::symlink(&target, &path).unwrap();

    assert!(write_new_identity(&path).is_err());
    assert!(!target.exists());
}

#[cfg(unix)]
#[test]
fn the_file_and_the_directories_made_for_it_are_private() {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("config").join("zetta");
    let path = parent.join("age-identity.txt");
    write_new_identity(&path).unwrap();

    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(&parent), 0o700);
    assert_eq!(mode(&directory.path().join("config")), 0o700);
}

#[test]
fn the_file_is_built_without_reallocating_the_key() {
    let identity = MlKem768X25519Identity::generate();
    let contents = identity_file(&identity, &identity.to_recipient());
    assert_eq!(contents.capacity(), IDENTITY_FILE_CAPACITY);
    assert!(contents.ends_with(&format!("{identity}\n")));
}
