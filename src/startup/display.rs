//! Refusing to start without a display server to open a window on.
//!
//! GPUI falls back to running headless, which for Zetta is a process with no
//! window and nothing to say why. This asks the question GPUI's
//! `select_backend` does, of the same environment, before starting it.

use anyhow::{Result, bail};
use gpui::GraphicalEnvironment;

/// The display servers this build can connect to.
#[derive(Clone, Copy)]
struct Backends {
    wayland: bool,
    x11: bool,
}

const BACKENDS: Backends = Backends {
    wayland: cfg!(feature = "wayland"),
    x11: cfg!(feature = "x11"),
};

/// Fails, saying what is missing, if this process has no display server that
/// this build supports.
pub(super) fn require_display() -> Result<()> {
    // GPUI's own switch for running without one.
    if std::env::var_os("ZED_HEADLESS").is_some() {
        return Ok(());
    }
    check_environment(&GraphicalEnvironment::detect(), BACKENDS)
}

fn check_environment(environment: &GraphicalEnvironment, backends: Backends) -> Result<()> {
    let is_set = |value: &Option<std::ffi::OsString>| {
        value
            .as_deref()
            .is_some_and(|value: &std::ffi::OsStr| !value.is_empty())
    };
    let wayland = is_set(&environment.wayland_display);
    let x11 = is_set(&environment.x11_display);
    if (backends.wayland && wayland) || (backends.x11 && x11) {
        return Ok(());
    }
    if x11 {
        bail!(
            "this is an X11 session, and this build of Zetta supports only Wayland; use a release package, or build with X11=1"
        );
    }
    if wayland {
        bail!("this is a Wayland session, and this build of Zetta supports only X11");
    }
    let variables = match (backends.wayland, backends.x11) {
        (true, false) => "WAYLAND_DISPLAY is not set",
        (false, true) => "DISPLAY is not set",
        _ => "neither WAYLAND_DISPLAY nor DISPLAY is set",
    };
    bail!("there is no display to open a window on: {variables}. Start it from a desktop session")
}

#[cfg(test)]
#[path = "../tests/startup/display.rs"]
mod tests;
