use super::*;
use crate::config::visible_profile_count;

fn base_config() -> Config {
    Config::defaults(None, None)
}

#[test]
fn project_config_overlays_curated_fields_and_defaults_to_project_root() {
    let temporary = tempfile::tempdir().unwrap();
    let work = temporary.path().join("work");
    fs::create_dir(&work).unwrap();

    let project = ProjectConfig::parse(
        r#"{
            "theme": "One Dark",
            "dark_theme": "Dracula",
            "working_directory": "work",
            "env": { "RUST_LOG": "debug" },
            "inactive_pane_opacity": 0.6,
            "initial_split": "three-right"
        }"#,
        temporary.path(),
        &base_config(),
    )
    .unwrap();

    assert_eq!(project.root, fs::canonicalize(temporary.path()).unwrap());
    assert_eq!(project.effective.theme.as_deref(), Some("One Dark"));
    assert_eq!(project.effective.dark_theme.as_deref(), Some("Dracula"));
    assert_eq!(project.theme.as_deref(), Some("One Dark"));
    assert_eq!(project.dark_theme.as_deref(), Some("Dracula"));
    assert_eq!(
        project.effective.working_directory.as_deref(),
        Some(fs::canonicalize(&work).unwrap().as_path())
    );
    assert!(project.effective.working_directory_configured);
    assert_eq!(project.environment["RUST_LOG"], "debug");
    assert_eq!(project.initial_split.as_deref(), Some("three-right"));

    let defaulted = ProjectConfig::parse("{}", temporary.path(), &base_config()).unwrap();
    assert_eq!(defaulted.theme, None);
    assert_eq!(defaulted.dark_theme, None);
    assert_eq!(
        defaulted.effective.working_directory.as_deref(),
        Some(defaulted.root.as_path())
    );
}

#[test]
fn project_config_rejects_unsafe_or_global_only_fields() {
    let temporary = tempfile::tempdir().unwrap();
    assert!(
        ProjectConfig::parse(
            r#"{"working_directory":"../outside"}"#,
            temporary.path(),
            &base_config(),
        )
        .unwrap_err()
        .to_string()
        .contains("stay inside")
    );
    assert!(
        ProjectConfig::parse(
            r#"{"env":{"ZETTA_PROCESS_ID":"spoof"}}"#,
            temporary.path(),
            &base_config(),
        )
        .unwrap_err()
        .to_string()
        .contains("reserved")
    );
    assert!(
        ProjectConfig::parse(r#"{"compact_mode":true}"#, temporary.path(), &base_config(),)
            .unwrap_err()
            .to_string()
            .contains("unknown field `compact_mode`")
    );
    assert!(
        ProjectConfig::parse(
            r#"{"initial_split":"missing"}"#,
            temporary.path(),
            &base_config(),
        )
        .unwrap_err()
        .to_string()
        .contains("not an available")
    );
}

#[test]
fn registry_round_trips_and_uses_the_deepest_ancestor() {
    let temporary = tempfile::tempdir().unwrap();
    let outer = temporary.path().join("outer");
    let inner = outer.join("inner");
    let child = inner.join("src");
    fs::create_dir_all(&child).unwrap();
    let registry_path = temporary.path().join("config").join("projects.json");
    let mut registry = ProjectRegistry::load_from(registry_path.clone()).unwrap();

    assert!(registry.add(&outer).unwrap());
    assert!(!registry.add(&outer).unwrap());
    assert!(registry.add(&inner).unwrap());
    registry.save().unwrap();

    let mut loaded = ProjectRegistry::load_from(registry_path).unwrap();
    assert_eq!(
        loaded.matching_root(&child),
        Some(&fs::canonicalize(&inner).unwrap())
    );
    assert_eq!(
        loaded.remove(&child),
        Some(fs::canonicalize(&inner).unwrap())
    );
    assert_eq!(
        loaded.matching_root(&child),
        Some(&fs::canonicalize(&outer).unwrap())
    );
}

#[test]
fn registry_matching_resolves_symlinked_query_paths() {
    let temporary = tempfile::tempdir().unwrap();
    let real = temporary.path().join("real");
    let link = temporary.path().join("link");
    fs::create_dir_all(real.join("src")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&real, &link).unwrap();
    // A junction, because a symlink needs a privilege.
    #[cfg(windows)]
    assert!(
        std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([&link, &real])
            .output()
            .unwrap()
            .status
            .success()
    );

    let mut registry = ProjectRegistry::empty();
    registry.add(&real).unwrap();
    assert_eq!(
        registry.matching_root(&link.join("src")),
        Some(&fs::canonicalize(&real).unwrap())
    );
    assert_eq!(
        registry.remove(&link.join("src")),
        Some(fs::canonicalize(&real).unwrap())
    );
    assert_eq!(registry.matching_root(&link.join("src")), None);
}

#[test]
fn discovery_stops_at_the_repository_root_and_config_creation_is_non_destructive() {
    let temporary = tempfile::tempdir().unwrap();
    let nested = temporary.path().join("src").join("nested");
    fs::create_dir_all(&nested).unwrap();
    let nested = fs::canonicalize(nested).unwrap();
    fs::create_dir(temporary.path().join(".git")).unwrap();
    assert_eq!(discover_project_config_canonical(&nested).unwrap(), None);

    let path = ensure_project_config(temporary.path()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}\n");
    fs::write(&path, "{\"theme\":\"One Dark\"}\n").unwrap();
    ensure_project_config(temporary.path()).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\"theme\":\"One Dark\"}\n"
    );
    assert_eq!(
        discover_project_config_canonical(&nested).unwrap(),
        Some(fs::canonicalize(temporary.path()).unwrap())
    );
}

#[test]
fn wsl_paths_are_recognized_lexically() {
    assert!(is_wsl_unc_path(Path::new(r"\\wsl$\Ubuntu\home\me")));
    assert!(is_wsl_unc_path(Path::new(
        r"\\wsl.localhost\Ubuntu\home\me"
    )));
    assert!(!is_wsl_unc_path(Path::new("/home/me")));
}

#[test]
fn documented_project_configuration_example_stays_valid() {
    let temporary = tempfile::tempdir().unwrap();
    let project = ProjectConfig::parse(
        include_str!("../../project.config.example.json"),
        temporary.path(),
        &base_config(),
    )
    .unwrap();

    assert_eq!(project.initial_split.as_deref(), Some("development"));
    assert_eq!(project.environment["PROJECT_ENV"], "development");
    assert_eq!(project.commands["build"].command, "cargo build");
    assert_eq!(
        project.commands["check"].environment["COMMAND_NAME"],
        "check"
    );
    let leaves = project.effective.pane_split_templates["development"].pane_specifications();
    assert_eq!(
        leaves
            .iter()
            .map(|leaf| leaf.stack.len())
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
}

#[test]
fn project_profiles_extend_the_visible_profile_shortcut_slots() {
    let temporary = tempfile::tempdir().unwrap();
    let base = base_config();
    let base_slots = visible_profile_count(&base.profiles, &base.hidden_profiles);

    // One `ctrl-shift-{number}` shortcut is bound per visible profile, so a
    // project that adds one needs a slot the user configuration never had; see
    // `Zetta::refresh_profile_shortcuts`.
    let added = ProjectConfig::parse(
        r#"{ "profiles": [{ "name": "Project Runner", "program": "/bin/sh" }] }"#,
        temporary.path(),
        &base,
    )
    .unwrap();
    assert_eq!(
        visible_profile_count(&added.effective.profiles, &added.effective.hidden_profiles),
        base_slots + 1
    );
    assert_eq!(
        added
            .effective
            .profiles
            .last()
            .map(|profile| profile.name.as_str()),
        Some("Project Runner")
    );

    // Hiding an inherited profile shifts the slots the other way, which is the
    // same reason the shortcuts cannot be bound once at startup.
    let hidden_name = base.profiles[0].name.clone();
    let hidden = ProjectConfig::parse(
        &format!(r#"{{ "profiles": [{{ "name": "{hidden_name}", "hidden": true }}] }}"#),
        temporary.path(),
        &base,
    )
    .unwrap();
    assert_eq!(
        visible_profile_count(
            &hidden.effective.profiles,
            &hidden.effective.hidden_profiles
        ),
        base_slots - 1
    );
}

/// `paths_equal`'s Windows rules are behind a runtime `cfg!(windows)`, so they
/// are never exercised by a Linux or macOS test run unless called directly.
/// These pin the four ways Windows spells the same directory.
#[test]
fn windows_paths_equal_ignores_the_verbatim_prefix() {
    assert!(windows_paths_equal(
        r"\\?\C:\Users\stefan\project",
        r"C:\Users\stefan\project"
    ));
    assert!(windows_paths_equal(
        r"\\?\UNC\server\share\project",
        r"\\server\share\project"
    ));
}

#[test]
fn windows_paths_equal_ignores_separator_case_and_trailing_slash() {
    assert!(windows_paths_equal(r"C:\Users\Stefan", "c:/users/stefan"));
    assert!(windows_paths_equal(r"C:\Users\Stefan\", r"C:\Users\Stefan"));
    assert!(windows_paths_equal(
        r"C:\Users\Stefan//",
        r"C:\Users\Stefan"
    ));
}

#[test]
fn windows_paths_equal_still_separates_different_directories() {
    assert!(!windows_paths_equal(
        r"C:\Users\stefan",
        r"C:\Users\stefanie"
    ));
    assert!(!windows_paths_equal(r"C:\a\b", r"C:\a\c"));
    assert!(!windows_paths_equal(r"C:\a", r"D:\a"));
}

/// The streaming comparison has to agree with `path_identity`, which is what
/// the project registry sorts and prefix-matches by.
#[test]
fn windows_paths_equal_agrees_with_the_normalized_string() {
    for (left, right) in [
        (r"\\?\C:\A\B", r"c:/a/b/"),
        (r"C:\A\B", r"C:\A\B"),
        (r"C:\A", r"C:\B"),
    ] {
        let normalized = |value: &str| -> String { normalized_windows_chars(value).collect() };
        assert_eq!(
            windows_paths_equal(left, right),
            normalized(left) == normalized(right),
            "{left} vs {right}"
        );
    }
}
