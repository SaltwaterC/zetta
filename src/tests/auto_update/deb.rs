use super::*;

#[test]
fn root_is_asked_for_in_the_way_this_session_can_answer() {
    let choose = |root, terminal, installed: &'static [&'static str]| {
        elevation(root, terminal, |program| installed.contains(&program))
    };
    let both = &["sudo", "pkexec"];
    assert_eq!(choose(true, true, &[]).unwrap(), Elevation::None);
    assert_eq!(choose(false, true, both).unwrap(), Elevation::Sudo);
    assert_eq!(choose(false, false, both).unwrap(), Elevation::Pkexec);
    assert_eq!(choose(false, true, &["pkexec"]).unwrap(), Elevation::Pkexec);
    let error = choose(false, false, &["sudo"]).unwrap_err();
    assert!(error.to_string().contains("sudo zetta update"), "{error}");
}

#[test]
fn apt_is_given_the_package_by_its_absolute_path() {
    // Without a slash, apt would look for a package of that name instead.
    let package = Path::new("/tmp/zetta-update-x/zetta.deb");
    for (elevation, expected) in [
        (
            Elevation::None,
            "apt-get install --yes /tmp/zetta-update-x/zetta.deb",
        ),
        (
            Elevation::Sudo,
            "sudo apt-get install --yes /tmp/zetta-update-x/zetta.deb",
        ),
        (
            Elevation::Pkexec,
            "pkexec apt-get install --yes /tmp/zetta-update-x/zetta.deb",
        ),
    ] {
        let command = install_command(elevation, package);
        assert_eq!(display_command(&command), expected);
    }
}
