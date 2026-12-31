//! The title bar's offer of a newer release, and the tab its button updates in.
//!
//! In the title bar rather than in a banner under it, because the title bar
//! keeps its height: an offer that turns up while someone is working must not
//! resize their terminals.

use gpui::{
    AnyElement, App, ClickEvent, Context, IntoElement as _, WeakEntity, Window, div, prelude::*,
};
use semver::Version;
use theme::ActiveTheme as _;
use ui::{
    Button, ButtonCommon as _, ButtonSize, ButtonStyle, Clickable as _, Color, Icon, IconButton,
    IconName, IconSize, LabelSize, Tooltip, h_flex,
};

use super::background::{available_update, dismiss_available_update, update_command};
use crate::{
    Zetta,
    app::{NewTabOrigin, NewTabRequest},
    is_wsl_shell,
};

impl Zetta {
    /// The offer of a newer release, or `None` while there is none to make.
    /// Shown whatever else is hidden from the title bar: `check_for_updates`
    /// is what turns it off.
    pub(crate) fn render_update_control(
        show_label: bool,
        handle: &WeakEntity<Zetta>,
        cx: &App,
    ) -> Option<AnyElement> {
        let version = available_update(cx)?;
        let handle = handle.clone();
        Some(update_control(
            &version,
            show_label,
            move |_, window, cx| {
                handle
                    .update(cx, |this, cx| this.open_update_tab(window, cx))
                    .ok();
            },
            |_, _, cx| dismiss_available_update(cx),
            cx,
        ))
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

/// One outlined control with two halves, the way Zed draws its own: update, and
/// dismiss.
fn update_control(
    version: &Version,
    show_label: bool,
    on_update: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let border_color = cx.theme().colors().text.opacity(0.15);
    let update = format!("Update to Zetta {version}");
    h_flex()
        .id("title-bar-update")
        .debug_selector(|| "title-bar-update".to_owned())
        // Keep it out of the draggable title-bar region, like the other controls.
        .occlude()
        .flex_none()
        .mx_1()
        .rounded_sm()
        .border_1()
        .border_color(border_color)
        .child(
            Button::new("install-update", if show_label { "Update" } else { "" })
                .start_icon(
                    Icon::new(IconName::Download)
                        .size(IconSize::Small)
                        .color(Color::Accent),
                )
                .style(ButtonStyle::Subtle)
                .size(ButtonSize::Default)
                .label_size(LabelSize::Small)
                .aria_label(update.clone())
                .tooltip(Tooltip::text(update))
                .on_click(on_update),
        )
        .child(
            div().border_l_1().border_color(border_color).child(
                IconButton::new("dismiss-update", IconName::Close)
                    .icon_size(IconSize::Indicator)
                    .aria_label("Dismiss the update")
                    .tooltip(Tooltip::text("Dismiss until Zetta restarts"))
                    .on_click(on_dismiss),
            ),
        )
        .into_any_element()
}

#[cfg(test)]
#[path = "../tests/auto_update/title_bar.rs"]
mod tests;
