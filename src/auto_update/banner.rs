//! The banner that offers a newer release, and the tab its button updates in.

use gpui::{Context, IntoElement as _, WeakEntity, Window, prelude::*};
use theme::ThemeColors;
use ui::{
    Banner, Button, ButtonCommon as _, ButtonStyle, Clickable as _, Color, Label, LabelCommon as _,
    LabelSize, Severity, h_flex,
};

use super::background::{available_update, dismiss_available_update, update_command};
use crate::{
    Zetta,
    app::{NewTabOrigin, NewTabRequest},
    is_wsl_shell,
};

impl Zetta {
    /// The offer of a newer release, or `None` while there is none to make.
    pub(crate) fn render_update_banner(
        colors: &ThemeColors,
        handle: &WeakEntity<Zetta>,
        cx: &gpui::App,
    ) -> Option<Banner> {
        let version = available_update(cx)?;
        let update_handle = handle.clone();
        Some(
            Banner::new()
                .severity(Severity::Info)
                .child(Label::new(format!("Zetta {version} is available.")).size(LabelSize::Small))
                .action_slot(
                    h_flex()
                        .flex_none()
                        .gap_1()
                        .child(
                            Button::new("dismiss-update", "Dismiss")
                                .style(ButtonStyle::Outlined)
                                .color(Color::Custom(colors.text))
                                .on_click(|_, _, cx| dismiss_available_update(cx)),
                        )
                        .child(
                            Button::new("install-update", "Update")
                                .style(ButtonStyle::Filled)
                                .color(Color::Custom(colors.text))
                                .on_click(move |_, window, cx| {
                                    update_handle
                                        .update(cx, |this, cx| this.open_update_tab(window, cx))
                                        .ok();
                                }),
                        )
                        .into_any_element(),
                ),
        )
    }

    /// Runs `zetta update` in a new tab, where its output stays readable and
    /// `sudo` can ask for a password.
    fn open_update_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = update_command(cx) else {
            return;
        };
        // The updater belongs to this system, not to a distribution under it.
        let default = self.profiles.get(self.launch_config.default_profile);
        let Some(profile) = default
            .into_iter()
            .chain(&self.profiles)
            .find(|profile| !is_wsl_shell(&profile.command))
            .cloned()
        else {
            return;
        };
        self.open_tab_with_profile_context(
            NewTabRequest {
                pending_command: Some(command),
                ..NewTabRequest::new(profile, None, NewTabOrigin::CurrentSession)
            },
            window,
            cx,
        );
        cx.defer(dismiss_available_update);
    }
}
