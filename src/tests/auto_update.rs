use super::*;

fn parse(arguments: &[&str]) -> Result<UpdateCommand> {
    parse_update_args(arguments.iter().map(OsString::from))
}

#[test]
fn update_options_parse_in_both_spellings() {
    assert_eq!(parse(&[]).unwrap(), UpdateCommand::default());
    for check in ["--check", "-c"] {
        assert!(parse(&[check]).unwrap().check_only);
    }
    for migrate in ["--migrate", "-m"] {
        assert!(parse(&[migrate]).unwrap().migrate);
    }
}

#[test]
fn update_refuses_repeats_and_unknown_arguments() {
    assert!(parse(&["--check", "-c"]).is_err());
    assert!(parse(&["--force"]).is_err());
    assert!(parse(&["now"]).is_err());
}

#[test]
fn update_help_lists_every_option() {
    let help = update_help();
    for option in [
        "-c, --check",
        "-m, --migrate",
        "-h, --help",
        MANIFEST_URL_VARIABLE,
    ] {
        assert!(help.contains(option), "{option} missing from:\n{help}");
    }
}

#[test]
fn the_build_target_is_a_triple_of_this_platform() {
    let system = match std::env::consts::OS {
        "macos" => "-apple-darwin",
        system => system,
    };
    assert!(BUILD_TARGET.contains(system), "{BUILD_TARGET}");
}

/// What the update site and every installed copy have to agree on.
#[test]
fn each_version_asks_its_own_channel() {
    for (version, url) in [
        (
            "0.1.0",
            "https://zetta.saltwaterc.net/stable/zetta-update.json",
        ),
        (
            "0.1.0-beta1",
            "https://zetta.saltwaterc.net/beta/zetta-update.json",
        ),
    ] {
        assert_eq!(manifest_url(&Version::parse(version).unwrap()), url);
    }
}
