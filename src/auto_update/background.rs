//! Looking for a newer release while Zetta runs.
//!
//! One check soon after startup and one every few hours, for release
//! installations of builds that carry signing keys, unless `check_for_updates`
//! is off. A check only reads the signed manifest; it downloads and changes
//! nothing. What it finds is process state that every window's banner shows
//! (see [`super::banner`]), until it is dismissed or installed.

use std::{path::PathBuf, time::Duration};

use anyhow::Result;
use gpui::{App, AppContext as _, Global};
use semver::Version;

use super::install::{Installation, ZETTA};
use super::manifest::{self, Offer};
use super::{BUILD_TARGET, fetch_release, installed};
use crate::{ZettaProcessState, startup::process_zetta_entities};

/// Late enough to stay out of the way of what startup itself reads.
const FIRST_CHECK: Duration = Duration::from_secs(45);
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// What the background checks have found, for every window of this process.
struct UpdateChecks {
    /// The installation this process was started from. Kept rather than looked
    /// up again, because once an update has replaced the installation, the
    /// running executable is in the old one that was moved aside.
    root: PathBuf,
    offered: Option<Version>,
    dismissed: Option<Version>,
}

impl Global for UpdateChecks {}

/// Starts the background checks, if this process runs from an installation
/// that `zetta update` could update.
pub(crate) fn start_update_checks(cx: &mut App) {
    cx.spawn(async move |cx| {
        let Some(root) = cx
            .background_spawn(async { updatable_installation() })
            .await
        else {
            return;
        };
        cx.update(|cx| {
            cx.set_global(UpdateChecks {
                root: root.clone(),
                offered: None,
                dismissed: None,
            });
        });
        let mut delay = FIRST_CHECK;
        loop {
            cx.background_executor().timer(delay).await;
            delay = CHECK_INTERVAL;
            if !cx.update(|cx| checks_enabled(cx)) {
                continue;
            }
            let checked = root.clone();
            match cx.background_spawn(async move { check(checked) }).await {
                Ok(offered) => cx.update(|cx| set_offered(offered, cx)),
                // Being offline is the usual reason, and the next check is not
                // far off, so this is not worth a banner.
                Err(error) => log::warn!("could not check for a newer release: {error:#}"),
            }
        }
    })
    .detach();
}

/// The version to offer in a banner, if there is one the user has not
/// dismissed.
pub(crate) fn available_update(cx: &App) -> Option<Version> {
    if !checks_enabled(cx) {
        return None;
    }
    let checks = cx.try_global::<UpdateChecks>()?;
    offer_to_show(checks.offered.as_ref(), checks.dismissed.as_ref()).cloned()
}

/// Stops offering the version being offered, in every window, until this
/// process is restarted. A newer one is offered again.
pub(crate) fn dismiss_available_update(cx: &mut App) {
    if cx.has_global::<UpdateChecks>() {
        let checks = cx.global_mut::<UpdateChecks>();
        checks.dismissed = checks.offered.clone();
        notify_windows(cx);
    }
}

/// The command that installs the offered version. By its full path, because
/// not every installation is on `PATH`.
pub(crate) fn update_command(cx: &App) -> Option<Vec<String>> {
    let zetta = cx.try_global::<UpdateChecks>()?.root.join(ZETTA);
    Some(vec![zetta.to_str()?.to_owned(), "update".to_owned()])
}

fn checks_enabled(cx: &App) -> bool {
    cx.try_global::<ZettaProcessState>()
        .is_some_and(|process| process.config.check_for_updates)
}

fn set_offered(offered: Option<Version>, cx: &mut App) {
    let checks = cx.global_mut::<UpdateChecks>();
    if checks.offered != offered {
        checks.offered = offered;
        notify_windows(cx);
    }
}

fn notify_windows(cx: &mut App) {
    for zetta in process_zetta_entities(cx) {
        zetta.update(cx, |_, cx| cx.notify());
    }
}

fn offer_to_show<'a>(
    offered: Option<&'a Version>,
    dismissed: Option<&Version>,
) -> Option<&'a Version> {
    offered.filter(|offered| dismissed != Some(*offered))
}

fn updatable_installation() -> Option<PathBuf> {
    if !manifest::embedded_keys().is_ok_and(|keys| !keys.is_empty()) {
        return None;
    }
    let installation = Installation::current().ok()?;
    installation.check_replaceable(BUILD_TARGET, false).ok()?;
    Some(installation.root)
}

/// The version newer than the installation at `root`, if there is one. Reads
/// the installation again each time: another `zetta update` may have replaced
/// it since the last check.
fn check(root: PathBuf) -> Result<Option<Version>> {
    let installation = Installation::at(root)?;
    let installed = installed(&installation);
    let release = fetch_release(&installed.version)?;
    let offer = manifest::offer(
        &release,
        &installed,
        BUILD_TARGET,
        installation.format()?,
        false,
    )?;
    Ok(match offer {
        Offer::Current => None,
        Offer::Update(_) => Some(release.version),
    })
}

#[cfg(test)]
#[path = "../tests/auto_update/background.rs"]
mod tests;
