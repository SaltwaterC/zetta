use super::*;

#[test]
fn a_dismissed_version_stays_dismissed_and_the_next_one_is_offered() {
    let (first, second) = (Version::new(0, 2, 0), Version::new(0, 3, 0));
    assert_eq!(offer_to_show(None, None), None);
    assert_eq!(offer_to_show(Some(&first), None), Some(&first));
    assert_eq!(offer_to_show(Some(&first), Some(&first)), None);
    assert_eq!(offer_to_show(Some(&second), Some(&first)), Some(&second));
}

#[gpui::test]
fn dismissing_an_offer_keeps_the_update_command(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        // Before a check has started, there is nothing to offer or dismiss.
        dismiss_available_update(cx);
        assert_eq!(update_command(cx), None);

        let root = PathBuf::from("zetta-root");
        cx.set_global(UpdateChecks {
            root: root.clone(),
            offered: None,
            dismissed: None,
        });
        set_offered(Some(Version::new(0, 2, 0)), cx);
        dismiss_available_update(cx);
        let checks = cx.global::<UpdateChecks>();
        assert_eq!(checks.dismissed, Some(Version::new(0, 2, 0)));
        assert_eq!(
            update_command(cx),
            Some(vec![
                root.join(ZETTA).to_str().unwrap().to_owned(),
                "update".to_owned()
            ])
        );
        // Without the process state there is no setting to have allowed it.
        assert_eq!(available_update(cx), None);
    });
}
