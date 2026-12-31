use super::*;

#[test]
fn the_installer_is_told_where_this_installation_is() {
    let arguments = arguments(
        Path::new(r"C:\Users\A B\Zetta"),
        Path::new(r"C:\Users\A B\Zetta\setup.log"),
    );
    assert!(arguments.contains(&OsString::from("/VERYSILENT")));
    // One argument each, so a space in the path cannot end it early.
    assert!(arguments.contains(&OsString::from(r"/DIR=C:\Users\A B\Zetta")));
    assert!(arguments.contains(&OsString::from(r"/LOG=C:\Users\A B\Zetta\setup.log")));
}

#[test]
fn only_the_end_of_a_long_log_is_shown() {
    assert_eq!(last_lines("a\nb\nc", 2), "b\nc");
    assert_eq!(last_lines("a", 2), "a");
    assert_eq!(last_lines("", 2), "");
}
