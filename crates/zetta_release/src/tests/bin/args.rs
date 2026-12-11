use super::*;

fn parse_words(words: &[&str]) -> Result<Command> {
    parse(words.iter().map(|&word| word.to_owned()).collect())
}

fn error_of(words: &[&str]) -> String {
    format!("{:#}", parse_words(words).unwrap_err())
}

const SIGN: &[&str] = &[
    "sign",
    "--key",
    "key.json",
    "-p",
    "a=b",
    "--version=1.2.3",
    "-t",
    "v1.2.3",
    "--base-url",
    "https://example.com/r",
    "-o",
    "zetta-update.json",
    "zetta-1.2.3-x86_64-unknown-linux-gnu.tar.gz",
    "zetta-1.2.3-aarch64-unknown-linux-gnu.tar.gz",
];

#[test]
fn no_command_or_help_prints_usage() {
    for words in [&[][..], &["--help"], &["-h"], &["help"]] {
        let Command::Help(text) = parse_words(words).unwrap() else {
            panic!("{words:?} is not help");
        };
        assert!(text.contains("keygen") && text.contains("verify"), "{text}");
    }
    for command in ["keygen", "sign", "verify"] {
        assert!(matches!(
            parse_words(&[command, "--help"]).unwrap(),
            Command::Help(_)
        ));
    }
}

#[test]
fn keygen_takes_an_id_and_a_path_in_either_spelling() {
    for words in [
        &["keygen", "--key-id", "release-1", "--out", "k.json"][..],
        &["keygen", "-i", "release-1", "-o", "k.json"],
        &["keygen", "--key-id=release-1", "--out=k.json"],
    ] {
        let Command::Keygen(args) = parse_words(words).unwrap() else {
            panic!("{words:?}");
        };
        assert_eq!(args.key_id, "release-1");
        assert_eq!(args.out, PathBuf::from("k.json"));
    }
    assert!(error_of(&["keygen", "-i", "release-1"]).contains("--out"));
    assert!(error_of(&["keygen", "-o", "k.json"]).contains("--key-id"));
}

#[test]
fn sign_reads_every_option_and_its_packages() {
    let Command::Sign(args) = parse_words(SIGN).unwrap() else {
        panic!("not sign");
    };
    assert_eq!(args.version, Version::new(1, 2, 3));
    assert_eq!(args.tag, "v1.2.3");
    assert_eq!(args.public_keys, "a=b");
    assert_eq!(args.packages.len(), 2);
    assert_eq!(args.expires_days, DEFAULT_EXPIRES_DAYS);
    assert_eq!(args.sequence, None);
    assert_eq!(args.commit, None);

    let mut words = SIGN.to_vec();
    words.extend(["-s", "42", "-e", "30", "-c", "abc", "-r", "https://notes"]);
    let Command::Sign(args) = parse_words(&words).unwrap() else {
        panic!("not sign");
    };
    assert_eq!(args.sequence, Some(42));
    assert_eq!(args.expires_days, 30);
    assert_eq!(args.commit.as_deref(), Some("abc"));
    assert_eq!(args.release_notes.as_deref(), Some("https://notes"));
}

#[test]
fn sign_refuses_a_missing_or_repeated_option() {
    let without_tag: Vec<_> = SIGN
        .iter()
        .copied()
        .filter(|word| !matches!(*word, "-t" | "v1.2.3"))
        .collect();
    assert!(error_of(&without_tag).contains("--tag"));

    let mut repeated = SIGN.to_vec();
    repeated.extend(["--tag", "v9"]);
    assert!(error_of(&repeated).contains("--tag may only be specified once"));

    // A repeat is reported as one even when its value is also missing.
    let mut repeated_without_value = SIGN.to_vec();
    repeated_without_value.push("-t");
    assert!(error_of(&repeated_without_value).contains("only be specified once"));

    let packages_only: Vec<_> = SIGN.iter().copied().take(12).collect();
    assert!(error_of(&packages_only).contains("PACKAGE"));
}

#[test]
fn sign_refuses_a_bad_value() {
    let mut words = SIGN.to_vec();
    words.extend(["--sequence", "soon"]);
    assert!(error_of(&words).contains("whole number"));
    let mut words: Vec<_> = SIGN.to_vec();
    words[5] = "--version=one";
    assert!(error_of(&words).contains("not a version"));
}

#[test]
fn a_word_after_a_double_dash_is_a_package() {
    let mut words = SIGN.to_vec();
    words.extend(["--", "--odd-name.tar.gz"]);
    let Command::Sign(args) = parse_words(&words).unwrap() else {
        panic!("not sign");
    };
    assert_eq!(
        args.packages.last().unwrap(),
        &PathBuf::from("--odd-name.tar.gz")
    );
}

#[test]
fn verify_takes_the_key_list_and_one_manifest() {
    let Command::Verify(args) = parse_words(&["verify", "-p", "a=b", "zetta-update.json"]).unwrap()
    else {
        panic!("not verify");
    };
    assert_eq!(args.public_keys, "a=b");
    assert_eq!(args.manifest, PathBuf::from("zetta-update.json"));
    assert!(error_of(&["verify", "-p", "a=b", "one.json", "two.json"]).contains("once"));
    assert!(error_of(&["verify", "one.json"]).contains("--public-keys"));
}

#[test]
fn an_unknown_command_or_option_is_refused() {
    assert!(error_of(&["publish"]).contains("unknown command"));
    assert!(error_of(&["keygen", "--force"]).contains("no option --force"));
    assert!(error_of(&["verify", "--now", "1"]).contains("no option --now"));
    assert!(error_of(&["keygen", "stray"]).contains("no argument"));
}

#[test]
fn help_tables_list_both_spellings_of_every_option() {
    for (help, options) in [
        (keygen_help(), &["-i, --key-id", "-o, --out"][..]),
        (
            sign_help(),
            &[
                "-k, --key",
                "-p, --public-keys",
                "-v, --version",
                "-t, --tag",
                "-c, --commit",
                "-b, --base-url",
                "-r, --release-notes",
                "-s, --sequence",
                "-e, --expires-days",
                "-o, --output",
            ],
        ),
        (verify_help(), &["-p, --public-keys"]),
    ] {
        for option in options {
            assert!(help.contains(option), "{option} missing from:\n{help}");
        }
        assert!(help.lines().all(|line| line == line.trim_end()), "{help}");
    }
}
