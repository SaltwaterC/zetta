use super::*;

#[test]
fn only_a_remote_overflow_entry_carries_the_server_icon() {
    let entry = |remote| TabOverflowEntry {
        index: 3,
        label: "htop".into(),
        remote,
    };

    assert_eq!(entry(true).icon(), Some(IconName::Server));
    assert_eq!(entry(false).icon(), None);
}

#[test]
fn compact_neighbor_control_mask_covers_the_tab_wing() {
    let background = gpui::white();
    let mut mask = compact_tab_neighbor_control_mask(background);
    let style = mask.style();

    assert_eq!(
        style.background.as_ref().and_then(gpui::Fill::color),
        Some(background.into())
    );
}

#[test]
fn compact_new_tab_button_removes_the_left_gap_without_changing_its_footprint() {
    let mut container = new_tab_button_container(true, px(36.));
    let style = container.style();

    assert_eq!(
        style.margin.left,
        Some(gpui::Length::Definite(Pixels::ZERO.into()))
    );
    assert_eq!(
        style.margin.right,
        Some(gpui::Length::Definite(px(12.).into()))
    );
}

#[test]
fn title_bar_controls_hide_labels_before_they_crowd_the_window() {
    let none = OptionalTitleBarControls::default();
    let reconnect = OptionalTitleBarControls {
        reconnect: true,
        ..none
    };
    let every = OptionalTitleBarControls {
        keep_running: true,
        reconnect: true,
        pane_size: true,
        update: true,
    };
    for (controls, min_width) in [(none, 720.), (reconnect, 800.), (every, 1030.)] {
        let labelled = |width| title_bar_shows_control_labels(px(width), controls, false, false);
        assert!(labelled(min_width));
        assert!(!labelled(min_width - 1.));
    }
    // Turned off, however wide the window is.
    assert!(!title_bar_shows_control_labels(
        px(4000.),
        none,
        true,
        false
    ));
}

#[cfg(self_update)]
#[test]
fn the_update_offer_is_the_last_control_to_be_labelled() {
    let controls = OptionalTitleBarControls {
        update: true,
        ..Default::default()
    };
    let min_width = controls.labels_min_width();
    assert!(title_bar_shows_control_labels(
        min_width, controls, false, false
    ));
    assert!(!title_bar_shows_update_label(min_width, controls, true));
    let min_width = min_width + TITLE_BAR_UPDATE_LABEL_WIDTH;
    assert!(title_bar_shows_update_label(min_width, controls, true));
    // Compact mode, or labels turned off.
    assert!(!title_bar_shows_update_label(px(4000.), controls, false));
}

#[test]
fn compact_mode_hides_labels_and_regular_title_bar_buttons() {
    assert!(!title_bar_shows_control_labels(
        px(4000.),
        OptionalTitleBarControls::default(),
        false,
        true
    ));
    assert!(!title_bar_buttons_visible(true, false));
    assert!(title_bar_buttons_visible(false, false));
    assert!(!title_bar_buttons_visible(false, true));
    assert!(title_bar_keep_running_visible(true, true));
    assert!(!title_bar_keep_running_visible(false, true));
    assert!(!title_bar_keep_running_visible(true, false));
}

#[test]
fn compact_chrome_keeps_windowed_reservations() {
    assert_eq!(
        macos_title_bar_reservations_enabled(false),
        cfg!(target_os = "macos")
    );
    assert!(!compact_leading_controls_reservation_enabled(false, false));
    assert_eq!(
        compact_leading_controls_reservation_enabled(true, false),
        cfg!(target_os = "macos")
    );
    assert!(compact_drag_area_visible(true, false));
    assert_eq!(
        compact_drag_area_reserve_width(compact_drag_area_visible(true, false)),
        COMPACT_DRAG_AREA_MIN_WIDTH
    );
}

#[cfg(target_os = "macos")]
#[test]
fn macos_fullscreen_compact_chrome_removes_reservations() {
    assert!(!macos_title_bar_reservations_enabled(true));
    assert!(!compact_leading_controls_reservation_enabled(true, true));
    assert!(!compact_drag_area_visible(true, true));
    assert_eq!(
        compact_drag_area_reserve_width(compact_drag_area_visible(true, true)),
        px(0.)
    );
}

#[cfg(not(target_os = "macos"))]
#[test]
fn non_macos_fullscreen_compact_chrome_keeps_reservations() {
    // The chrome assembly's platform-qualified fullscreen flag is always false
    // off macOS, even when the window itself is fullscreen.
    let is_macos_fullscreen = false;

    assert!(!macos_title_bar_reservations_enabled(is_macos_fullscreen));
    assert!(!compact_leading_controls_reservation_enabled(
        true,
        is_macos_fullscreen
    ));
    assert!(compact_drag_area_visible(true, is_macos_fullscreen));
    assert_eq!(
        compact_drag_area_reserve_width(compact_drag_area_visible(true, is_macos_fullscreen,)),
        COMPACT_DRAG_AREA_MIN_WIDTH
    );
}

#[test]
fn hiding_title_bar_buttons_hides_broadcast_in_compact_mode() {
    assert!(title_bar_broadcast_visible(false));
    assert!(!title_bar_broadcast_visible(true));
    assert!(title_bar_silent_visible(false));
    assert!(!title_bar_silent_visible(true));
}

#[test]
fn silent_title_bar_control_uses_the_bell_state_icons() {
    assert_eq!(title_bar_silent_icon(false), IconName::Bell);
    assert_eq!(title_bar_silent_icon(true), IconName::BellOff);
}

#[test]
fn reconnect_control_moves_to_the_right_when_title_bar_buttons_are_hidden() {
    assert!(title_bar_background_indicator_on_right(true, false, 1));
    assert!(title_bar_background_indicator_on_right(true, true, 1));
    assert!(title_bar_background_indicator_on_right(false, true, 1));
    assert!(!title_bar_background_indicator_on_right(false, false, 1));
    assert!(!title_bar_background_indicator_on_right(true, true, 0));
}

#[test]
fn compact_mode_hides_pane_size() {
    assert!(!title_bar_pane_size_visible(true, false));
    assert!(title_bar_pane_size_visible(false, false));
    assert!(!title_bar_pane_size_visible(false, true));
}

#[test]
fn zetta_title_bar_label_is_visible_only_outside_compact_mode() {
    assert!(title_bar_app_label_visible(false));
    assert!(!title_bar_app_label_visible(true));
}

#[test]
fn title_bar_menu_visibility_is_platform_specific() {
    assert_eq!(
        title_bar_menus_visible(true, false),
        cfg!(not(target_os = "macos"))
    );
    assert!(title_bar_menus_visible(false, false));
}

#[cfg(target_os = "macos")]
#[test]
fn macos_fullscreen_temporarily_shows_hidden_title_bar_menus() {
    assert!(!title_bar_menus_visible(true, false));
    assert!(title_bar_menus_visible(true, true));
    assert!(title_bar_menus_visible(false, true));
    assert!(!title_bar_menus_visible(true, false));
}

#[test]
fn fallback_reconnect_control_is_icon_only() {
    assert_eq!(reconnect_control_label(false), "");
    assert_eq!(reconnect_control_label(true), "Reconnect");
}

#[test]
fn tab_container_keeps_responsive_flex_constraints() {
    let mut container = responsive_tab_container(div(), false, px(32.), false);
    let style = container.style();

    assert_eq!(style.size.width, Some(TAB_MAX_WIDTH.into()));
    assert_eq!(style.min_size.width, Some(TAB_MIN_WIDTH.into()));
    assert_eq!(style.max_size.width, Some(TAB_MAX_WIDTH.into()));
    assert_eq!(style.flex_shrink, Some(1.));
}

#[test]
fn renaming_tab_restores_its_original_width() {
    let mut container = responsive_tab_container(div(), false, px(32.), true);
    let style = container.style();

    assert_eq!(style.min_size.width, Some(TAB_MAX_WIDTH.into()));
    assert_eq!(style.max_size.width, Some(TAB_MAX_WIDTH.into()));
    assert_eq!(style.flex_shrink, Some(0.));
}

#[test]
fn tabs_grow_to_fill_the_bar_in_compact_mode() {
    let mut container = responsive_tab_container(div(), true, px(32.), false);
    let style = container.style();

    assert_eq!(style.min_size.width, Some(TAB_MIN_WIDTH.into()));
    assert_eq!(style.max_size.width, Some(TAB_MAX_WIDTH.into()));
    assert_eq!(style.flex_grow, Some(1.));
    assert_eq!(style.flex_shrink, Some(1.));
}

#[test]
fn a_renamed_tab_does_not_grow_even_in_compact_mode() {
    let mut container = responsive_tab_container(div(), true, px(32.), true);
    let style = container.style();

    assert_eq!(style.max_size.width, Some(TAB_MAX_WIDTH.into()));
    assert_eq!(style.flex_grow, None);
    assert_eq!(style.flex_shrink, Some(0.));
}

#[test]
fn pinned_tab_container_uses_a_fixed_indicator_slot_and_expands_for_rename() {
    let mut container = pinned_tab_container(div(), false, px(32.), false);
    let style = container.style();
    assert_eq!(style.size.width, Some(PINNED_TAB_WIDTH.into()));
    assert_eq!(style.min_size.width, Some(PINNED_TAB_WIDTH.into()));
    assert_eq!(style.max_size.width, Some(PINNED_TAB_WIDTH.into()));
    assert_eq!(style.flex_grow, Some(0.));
    assert_eq!(style.flex_shrink, Some(0.));

    let mut renamed = pinned_tab_container(div(), false, px(32.), true);
    let renamed_style = renamed.style();
    assert_eq!(renamed_style.size.width, Some(TAB_MAX_WIDTH.into()));
    assert_eq!(renamed_style.min_size.width, Some(TAB_MAX_WIDTH.into()));
    assert_eq!(renamed_style.max_size.width, Some(TAB_MAX_WIDTH.into()));
}

#[test]
fn tab_overflow_reserves_room_for_the_trigger() {
    assert_eq!(tab_bar_visible_tab_range(px(520.), 6, 0, false, None), 0..5);
    assert_eq!(tab_bar_visible_tab_range(px(520.), 5, 0, false, None), 0..5);
    assert_eq!(tab_bar_visible_tab_range(px(160.), 4, 0, false, None), 0..1);
    assert_eq!(tab_bar_visible_tab_range(px(520.), 0, 0, false, None), 0..0);
}

#[test]
fn pinned_tabs_can_leave_all_unpinned_tabs_in_overflow() {
    assert_eq!(
        tab_bar_visible_tab_range_with_pinned_tabs(px(0.), 3, 0, false, None, true),
        0..0
    );
    assert_eq!(
        tab_bar_visible_tab_range_with_pinned_tabs(px(160.), 3, 0, false, None, true),
        0..1
    );
}

#[test]
fn tab_icons_hide_when_tabs_start_shrinking() {
    assert!(!tab_bar_tabs_are_shrinking(px(764.), false, 4));
    assert!(tab_bar_tabs_are_shrinking(px(763.), false, 4));
    assert!(tab_bar_tabs_are_shrinking(px(1000.), true, 5));
    assert!(!tab_bar_tabs_are_shrinking(px(1000.), false, 0));
}

#[test]
fn renaming_tab_reserves_its_full_width() {
    assert_eq!(tab_bar_visible_tab_range(px(520.), 6, 5, true, None), 2..6);
    assert_eq!(tab_bar_visible_tab_range(px(520.), 3, 0, true, None), 0..3);
    assert_eq!(tab_bar_visible_tab_range(px(160.), 4, 0, true, None), 0..1);
}

#[test]
fn renaming_a_hidden_tab_temporarily_renders_it_in_the_tab_bar() {
    assert_eq!(tab_bar_visible_tab_range(px(520.), 6, 5, true, None), 2..6);
    assert_eq!(tab_bar_visible_tab_range(px(520.), 6, 0, true, None), 0..4);
}

#[test]
fn overflow_selection_places_tabs_at_the_selected_side() {
    assert_eq!(
        tab_bar_visible_tab_range(px(520.), 10, 7, false, Some(true)),
        3..8
    );
    assert_eq!(
        tab_bar_visible_tab_range(px(520.), 10, 2, false, Some(false)),
        2..7
    );
}

struct TitleBarLayoutHarness {
    zetta: gpui::Entity<crate::app::Zetta>,
    compact_mode: bool,
}

impl Render for TitleBarLayoutHarness {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact_mode = self.compact_mode;
        let left_window_controls = div()
            .h_full()
            .w(px(80.))
            .flex_none()
            .debug_selector(|| "title-bar-test-left".to_owned())
            .into_any_element();
        let compact_tab_bar = compact_mode.then(|| {
            div()
                .h_full()
                .min_w_0()
                .flex_1()
                .debug_selector(|| "title-bar-middle".to_owned())
                .into_any_element()
        });
        let right_title_bar_controls = h_flex()
            .h_full()
            .w(px(120.))
            .flex_none()
            .ml_auto()
            .debug_selector(|| "title-bar-test-right".to_owned())
            .into_any_element();
        let layout = TitleBarLayout {
            title_bar_height: px(40.),
            title_bar_background: gpui::white(),
            rounded_top_left: false,
            rounded_top_right: false,
            corner_radius: px(0.),
            compact_mode,
            is_macos_fullscreen: false,
            compact_tab_bar,
            left_window_controls,
            right_title_bar_controls,
            show_title_bar_menus: true,
            sidebar_toggle: None,
            application_menu: div().h_full().w(px(48.)).flex_none().into_any_element(),
            profile_menu: div().h_full().w(px(32.)).flex_none().into_any_element(),
            show_title_bar_buttons: false,
            show_title_bar_control_labels: false,
            no_mux: false,
            auto_background_tab: false,
            auto_background_protected: false,
            reconnect_control: None,
            show_broadcast_control: false,
            broadcast_input: false,
            show_silent_control: false,
            silent_mode: false,
            system_silent: false,
            focus_status_access: FocusStatusAccess::Unknown,
            update_control: Some(
                div()
                    .h_full()
                    .w(px(50.))
                    .flex_none()
                    .debug_selector(|| "title-bar-test-update".to_owned())
                    .into_any_element(),
            ),
            active_pane_size: None,
        };
        let title_bar = self
            .zetta
            .update(cx, |zetta, cx| zetta.render_title_bar(layout, cx));
        div().size_full().child(title_bar)
    }
}

fn assert_title_bar_layout(compact_mode: bool, cx: &mut gpui::TestAppContext) {
    let (_root, cx) = cx.add_window_view(|window, cx| {
        let mut config = crate::config::Config::defaults(None, None);
        // An empty profile list keeps this test entity from opening a terminal.
        config.profiles.clear();
        let zetta = cx.new(|cx| {
            crate::app::Zetta::new(
                config,
                None,
                crate::app::ZettaLaunchOptions {
                    no_mux: true,
                    ..Default::default()
                },
                window,
                cx,
            )
        });
        TitleBarLayoutHarness {
            zetta,
            compact_mode,
        }
    });
    cx.simulate_resize(gpui::size(px(640.), px(120.)));
    cx.run_until_parked();

    let viewport = cx.update(|window, _| window.viewport_size());
    let left = cx
        .debug_bounds("title-bar-test-left")
        .expect("left title-bar controls should be laid out");
    let middle = cx
        .debug_bounds("title-bar-middle")
        .expect("title-bar middle should be laid out");
    let right = cx
        .debug_bounds("title-bar-test-right")
        .expect("right title-bar controls should be laid out");
    let right_edge = |bounds: gpui::Bounds<Pixels>| bounds.origin.x + bounds.size.width;

    assert_eq!(
        left.origin.x,
        px(0.),
        "left controls should start at the edge"
    );
    assert_eq!(
        right_edge(right),
        viewport.width,
        "right controls should end at the viewport edge"
    );
    assert!(
        middle.size.width > px(0.),
        "the middle area should stay flexible"
    );
    assert!(
        right_edge(left) <= middle.origin.x && right_edge(middle) <= right.origin.x,
        "the flexible middle area should remain between the left and right controls"
    );
    let update = cx
        .debug_bounds("title-bar-test-update")
        .expect("the update control should be laid out");
    assert!(
        right_edge(middle) <= update.origin.x && right_edge(update) <= right.origin.x,
        "the update control should take its room from the middle, not from the controls"
    );
}

#[gpui::test]
fn right_title_bar_controls_stay_at_the_window_edge_in_both_modes(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme_settings::init(theme::LoadThemes::JustBase, cx);
    });
    for compact_mode in [false, true] {
        assert_title_bar_layout(compact_mode, cx);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn profile_shortcut_alias_uses_unmapped_number_row_modifiers() {
    let keystroke = profile_shortcut_alias_keystroke(3);
    let inner = keystroke.inner();

    assert_eq!(inner.key, "3");
    assert!(inner.modifiers.control);
    assert!(inner.modifiers.shift);
    assert!(!inner.modifiers.platform);
}

#[cfg(target_os = "macos")]
#[test]
fn tenth_profile_shortcut_alias_uses_zero() {
    let keystroke = profile_shortcut_alias_keystroke(10);
    let inner = keystroke.inner();

    assert_eq!(inner.key, "0");
    assert!(inner.modifiers.control);
    assert!(inner.modifiers.shift);
    assert!(!inner.modifiers.platform);
}

/// The chrome renders inside a cached view, so `Zetta::render` has to state its
/// height rather than let layout measure it. This lays out the same rows the
/// chrome is built from and checks the number matches what they actually
/// occupy — the first version added the tab-bar row's borders on top of its
/// height and pushed every pane down by two pixels, because layout is
/// border-box and the borders were already inside it.
#[gpui::test]
fn title_bar_chrome_height_matches_the_rows_it_covers(cx: &mut gpui::TestAppContext) {
    struct ChromeRows {
        compact_mode: bool,
        title_bar_height: Pixels,
    }

    impl Render for ChromeRows {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let tab_bar = tab_bar_row_height(self.compact_mode, self.title_bar_height)
                .when(!self.compact_mode, |row| row.border_t_1().border_b_1());
            // The rows sit in a column that takes its natural height, the way
            // the chrome does above the tab body, rather than stretching to
            // fill the window as a root view would.
            div().size_full().flex().flex_col().child(
                div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .debug_selector(|| "chrome".to_owned())
                    .child(div().w_full().h(self.title_bar_height))
                    // Compact mode folds the tab bar into the title bar's row.
                    .when(!self.compact_mode, |column| column.child(tab_bar)),
            )
        }
    }

    for compact_mode in [false, true] {
        let (_view, cx) = cx.add_window_view(move |window, _| ChromeRows {
            compact_mode,
            title_bar_height: platform_title_bar_height(window),
        });
        cx.run_until_parked();

        let (title_bar_height, rem_size) =
            cx.update(|window, _| (platform_title_bar_height(window), window.rem_size()));
        assert_eq!(
            cx.debug_bounds("chrome").map(|bounds| bounds.size.height),
            Some(title_bar_chrome_height(
                compact_mode,
                title_bar_height,
                rem_size
            )),
            "compact_mode={compact_mode}"
        );
    }
}
