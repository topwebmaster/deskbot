//! Public GNOME window-to-AT-SPI binding contract tests.
//! Test-ID: DB-BIND-001.

use deskbot_platform::{
    A11yCandidate, BindingQuality, PlatformError, PlatformWindowHandle, WindowA11yBinder,
    WindowRecord,
};
use deskbot_platform_gnome::GnomeA11yBinder;
use deskbot_protocol::WindowKind;
use std::collections::BTreeMap;

fn window(hints: bool) -> WindowRecord {
    WindowRecord {
        provider_epoch: 11,
        revision: 7,
        handle: PlatformWindowHandle::new("private-epoch:44").unwrap(),
        kind: WindowKind::Normal,
        backend: "wayland".into(),
        pid: Some(42_000),
        title: Some("Calculator".into()),
        workspace: Some(0),
        minimized: Some(false),
        focused: true,
        identity: vec![],
        a11y_hints: if hints {
            BTreeMap::from([
                ("dbus_name".into(), ":1.200".into()),
                (
                    "object_path".into(),
                    "/org/gnome/Calculator/a11y/window".into(),
                ),
            ])
        } else {
            BTreeMap::new()
        },
    }
}

fn candidate(bus: &str, path: &str, pid: u32, title: &str) -> A11yCandidate {
    A11yCandidate {
        bus_name: bus.into(),
        object_path: path.into(),
        pid: Some(pid),
        role: Some("window".into()),
        title: Some(title.into()),
    }
}

#[test]
fn authoritative_hint_pair_is_exact_and_preserves_private_target() {
    let binding = GnomeA11yBinder
        .bind(
            &window(true),
            &[
                candidate(":1.200", "/wrong", 42_000, "Calculator"),
                candidate(
                    ":1.200",
                    "/org/gnome/Calculator/a11y/window",
                    42_000,
                    "Unrelated title is not consulted for authoritative hints",
                ),
            ],
        )
        .unwrap();

    assert_eq!(binding.quality, BindingQuality::Authoritative);
    assert_eq!(binding.application_bus_name, ":1.200");
    assert_eq!(
        binding.top_level_object_path,
        "/org/gnome/Calculator/a11y/window"
    );
}

#[test]
fn authoritative_hint_pair_remains_valid_for_partial_discovery() {
    let binding = GnomeA11yBinder
        .bind_discovered(
            &window(true),
            &[candidate(
                ":1.200",
                "/org/gnome/Calculator/a11y/window",
                42_000,
                "Calculator",
            )],
            false,
        )
        .unwrap();
    assert_eq!(binding.quality, BindingQuality::Authoritative);
}

#[test]
fn calculator_candidate_shape_uses_unique_pid_and_exact_title_fallback() {
    let binding = GnomeA11yBinder
        .bind(
            &window(false),
            &[
                candidate(":1.199", "/other", 41_000, "Deskbot — Settings"),
                candidate(
                    ":1.200",
                    "/org/gnome/Calculator/a11y/window",
                    42_000,
                    "  CALCULATOR  ",
                ),
            ],
        )
        .unwrap();

    assert_eq!(binding.quality, BindingQuality::VerifiedFallback);
    assert_eq!(binding.application_bus_name, ":1.200");
}

#[test]
fn calculator_fallback_waits_for_complete_candidate_discovery() {
    let result = GnomeA11yBinder.bind_discovered(
        &window(false),
        &[candidate(
            ":1.200",
            "/org/gnome/Calculator/a11y/window",
            42_000,
            "Calculator",
        )],
        false,
    );
    assert_eq!(result, Err(PlatformError::BindingTemporarilyUnavailable));
}

#[test]
fn equally_verified_candidates_fail_closed() {
    let result = GnomeA11yBinder.bind(
        &window(false),
        &[
            candidate(":1.200", "/window/one", 42_000, "Calculator"),
            candidate(":1.200", "/window/two", 42_000, "Calculator"),
        ],
    );

    assert_eq!(result, Err(PlatformError::AmbiguousBinding));
}

#[test]
fn near_title_or_wrong_pid_never_becomes_a_fallback() {
    let result = GnomeA11yBinder.bind(
        &window(false),
        &[
            candidate(":1.200", "/near-title", 42_000, "Calculator — Copy"),
            candidate(":1.201", "/wrong-pid", 42_001, "Calculator"),
        ],
    );

    assert_eq!(result, Err(PlatformError::BindingTemporarilyUnavailable));
}
