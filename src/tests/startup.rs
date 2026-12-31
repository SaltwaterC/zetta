use super::*;

#[gpui::test]
fn application_and_terminal_versions_match_the_cli(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        initialize_application_version(cx);
        let version = release_channel::AppVersion::global(cx);
        assert_eq!(version.to_string(), env!("CARGO_PKG_VERSION"));
        assert_eq!(
            cli_help::version_text().lines().next(),
            Some(format!("Zetta {version}").as_str())
        );

        let mut environment = HashMap::new();
        terminal::insert_zetta_terminal_env(&mut environment, &version);
        assert_eq!(
            environment["TERM_PROGRAM_VERSION"],
            env!("CARGO_PKG_VERSION")
        );
    });
}

#[test]
fn terminal_rendering_profiler_launches_the_current_executable() {
    let executable = Path::new(if cfg!(windows) {
        r"C:\tools\zetta.exe"
    } else {
        "/usr/local/bin/zetta"
    });
    let config = terminal_rendering_profile_config(executable, PerformanceWorkload::Standard);

    assert_eq!(config.profiles.len(), 1);
    assert_eq!(config.default_profile, 0);
    assert_eq!(
        config.profiles[0].command,
        Shell::WithArguments {
            program: executable.to_string_lossy().into_owned(),
            args: vec![
                "benchmark".to_owned(),
                "--terminal-render-workload".to_owned(),
            ],
            title_override: Some("Terminal rendering profiler".to_owned()),
        }
    );
}

#[test]
fn checkerboard_profiler_launches_the_background_workload() {
    let executable = Path::new("/path/to/zetta");
    let config =
        terminal_rendering_profile_config(executable, PerformanceWorkload::CheckerboardBackground);

    assert_eq!(
        config.profiles[0].command,
        Shell::WithArguments {
            program: executable.to_string_lossy().into_owned(),
            args: vec![
                "benchmark".to_owned(),
                "--terminal-checkerboard-workload".to_owned(),
            ],
            title_override: Some("Terminal rendering profiler".to_owned()),
        }
    );
}

#[test]
fn sparse_update_profiler_launches_the_sparse_workload() {
    let executable = Path::new("/path/to/zetta");
    let config = terminal_rendering_profile_config(executable, PerformanceWorkload::SparseUpdates);

    assert_eq!(
        config.profiles[0].command,
        Shell::WithArguments {
            program: executable.to_string_lossy().into_owned(),
            args: vec![
                "benchmark".to_owned(),
                "--terminal-sparse-update-workload".to_owned(),
            ],
            title_override: Some("Terminal rendering profiler".to_owned()),
        }
    );
}

#[test]
fn linux_desktop_entry_matches_app_id() {
    let desktop_entry = include_str!("../../resources/linux/Zetta.desktop");
    let makefile = include_str!("../../Makefile");
    assert!(desktop_entry.contains(&format!("\nIcon={ZETTA_APP_ID}\n")));
    assert!(desktop_entry.contains(&format!("\nStartupWMClass={ZETTA_APP_ID}\n")));
    assert!(desktop_entry.contains("# ZETTA MANAGED PROFILE ACTIONS BEGIN"));
    assert!(desktop_entry.contains("# ZETTA MANAGED PROFILE ACTIONS END"));
    assert!(desktop_entry.contains("\nActions=new-window;\n"));
    assert!(desktop_entry.contains("\nExec=zetta\n"));
    assert!(
        desktop_entry
            .contains("[Desktop Action new-window]\nName=New Window\nExec=zetta --new-window\n")
    );
    // What it does to an entry is tested by scripts/test-install.sh.
    let installer = include_str!("../../scripts/install-desktop-entry.sh");
    assert!(makefile.contains(
        "sh scripts/install-desktop-entry.sh \"resources/linux/$(APP_ID).desktop\" \"$(BINDIR)/zetta\""
    ));
    assert!(installer.contains("-e \"s|^Exec=[^[:space:]]*\\(.*\\)$|Exec=$zetta\\1|\""));
    assert!(installer.contains("ZETTA MANAGED PROFILE ACTIONS BEGIN"));
    assert!(installer.contains("ZETTA MANAGED PROFILE GROUPS BEGIN"));
    assert!(installer.contains("source=$entry"));
    assert!(installer.contains("[ -f \"$entry\" ] && cmp -s \"$new\" \"$entry\""));
    assert!(installer.contains("mv -f \"$new\" \"$entry\""));
}
