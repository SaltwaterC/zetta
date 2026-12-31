use super::*;

const BOTH: Backends = Backends {
    wayland: true,
    x11: true,
};
const WAYLAND_ONLY: Backends = Backends {
    wayland: true,
    x11: false,
};
const X11_ONLY: Backends = Backends {
    wayland: false,
    x11: true,
};

fn environment(wayland: Option<&str>, x11: Option<&str>) -> GraphicalEnvironment {
    GraphicalEnvironment {
        wayland_display: wayland.map(Into::into),
        x11_display: x11.map(Into::into),
        ..Default::default()
    }
}

#[test]
fn a_display_server_the_build_supports_is_enough() {
    for (backends, wayland, x11) in [
        (BOTH, Some("wayland-0"), None),
        (BOTH, None, Some(":0")),
        (WAYLAND_ONLY, Some("wayland-0"), Some(":0")),
        (X11_ONLY, Some("wayland-0"), Some(":0")),
    ] {
        check_environment(&environment(wayland, x11), backends).unwrap();
    }
}

#[test]
fn a_missing_display_server_is_named() {
    for (backends, wayland, x11, expected) in [
        (BOTH, None, None, "neither WAYLAND_DISPLAY nor DISPLAY"),
        // Set but empty, as GPUI reads it, is not set.
        (
            BOTH,
            Some(""),
            Some(""),
            "neither WAYLAND_DISPLAY nor DISPLAY",
        ),
        (WAYLAND_ONLY, None, None, "WAYLAND_DISPLAY is not set"),
        (X11_ONLY, None, None, "DISPLAY is not set"),
        (WAYLAND_ONLY, None, Some(":0"), "supports only Wayland"),
        (X11_ONLY, Some("wayland-0"), None, "supports only X11"),
    ] {
        let error = check_environment(&environment(wayland, x11), backends).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}
