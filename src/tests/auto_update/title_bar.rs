use std::{cell::Cell, rc::Rc};

use gpui::{Render, TestAppContext, point, px, size};

use super::*;

struct Harness {
    show_label: bool,
    updated: Rc<Cell<bool>>,
    dismissed: Rc<Cell<bool>>,
}

impl Render for Harness {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (updated, dismissed) = (self.updated.clone(), self.dismissed.clone());
        h_flex().child(update_control(
            &Version::new(0, 2, 0),
            self.show_label,
            move |_, _, _| updated.set(true),
            move |_, _, _| dismissed.set(true),
            cx,
        ))
    }
}

#[gpui::test]
fn the_two_halves_update_and_dismiss_in_both_forms(cx: &mut TestAppContext) {
    cx.update(|cx| theme_settings::init(theme::LoadThemes::JustBase, cx));
    let mut widths = Vec::new();
    for show_label in [true, false] {
        let (updated, dismissed) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        let (_root, cx) = cx.add_window_view(|_, _| Harness {
            show_label,
            updated: updated.clone(),
            dismissed: dismissed.clone(),
        });
        cx.simulate_resize(size(px(400.), px(100.)));
        cx.run_until_parked();
        let control = cx.debug_bounds("title-bar-update").unwrap();
        // It shares a row with the tabs in compact mode, whose height is the
        // least the title bar ever has.
        assert!(control.size.height <= px(32.), "{control:?}");
        widths.push(control.size.width);

        let middle = control.center().y;
        cx.simulate_click(point(control.left() + px(10.), middle), Default::default());
        assert!(updated.get() && !dismissed.get());
        updated.set(false);
        cx.simulate_click(point(control.right() - px(6.), middle), Default::default());
        assert!(dismissed.get() && !updated.get());
    }
    assert!(widths[1] < widths[0], "{widths:?}");
}
