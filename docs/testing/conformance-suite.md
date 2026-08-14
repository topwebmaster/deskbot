---
title: Deskbot conformance test registry
status: normative
version: 0.1.0
---

# Conformance test registry

This is the normative mapping from acceptance test ID to an executable test or
live harness anchor. The acceptance table decides whether the recorded tier is
sufficient; presence here alone never means release acceptance. `gap` rows are
intentional stop conditions: their IDs must remain `partial` in acceptance until
an executable anchor and result are added.

Rust anchors use `path::test_function`; Python live anchors use the stable PASS
token emitted only after all assertions and exact-fixture teardown. JavaScript
anchors use the full test name prefix. If a function is renamed, this registry
and the requirement/acceptance/evidence change in the same slice.

| Test ID | Tier/status | Primary executable anchor | Reproduction |
|---|---|---|---|
| DB-GNOME-001 | live passed | `tests/gnome/live_extension_events_e2e.py::PASS_EXTENSION_EVENT_LIFECYCLE` | `python3 tests/gnome/live_extension_events_e2e.py` |
| DB-ATSPI-001 | source passed | `crates/deskbot-atspi/src/snapshot_worker.rs::private_snapshot_round_trip_is_exact_and_bounded` | `cargo test -p deskbot-atspi snapshot_worker::tests::private_snapshot_round_trip_is_exact_and_bounded` |
| DB-ATSPI-010 | source and live passed | `tests/security/runtime_contracts.rs::exact_published_provider_action_is_used_and_client_cannot_replace_it` | `cargo test --test runtime_contracts exact_published_provider_action_is_used_and_client_cannot_replace_it` |
| DB-MCP-001 | installed passed | `crates/deskbot-mcp/src/lib.rs::exposes_additive_v1_application_catalog_tool` | `cargo test -p deskbot-mcp exposes_additive_v1_application_catalog_tool`; installed initialize is in behavior evidence |
| DB-LAUNCH-001 | development-host installed passed; final package refresh pending | `tests/integration/live_installed_mcp_smoke.py::PASS_INSTALLED_MCP_SMOKE` | `python3 tests/integration/live_installed_mcp_smoke.py`; GIO acceptance is followed by authorized window observation |
| DB-UI-001 | source/rendered/development-host passed | `tests/ui/ui-structure.test.mjs::DB-UI-001 exposes the four required screens` | `node --test tests/ui/ui-structure.test.mjs && node tests/ui/rendered-e2e.mjs` |
| DB-APPINV-001 | source/development-host passed | `crates/deskbot-core/src/application_catalog.rs::default_scope_only_discloses_launch_authorized_entries` | `cargo test -p deskbot-core application_catalog::tests` plus installed MCP observation |
| DB-WAIT-001 | source and development-host installed passed | `crates/deskbotd/src/lib.rs::cancelled_wait_stops_before_window_provider_access` | `cargo test -p deskbotd cancelled_wait_stops_before_window_provider_access`; positive focus wait is in installed MCP smoke |
| DB-CONSENT-001 | source passed, installed refresh pending | `crates/deskbotd/src/config.rs::inventory_consent_persists_without_changing_policy` | `cargo test -p deskbotd config::tests::inventory_consent_persists_without_changing_policy` plus UI source toggle test |
| DB-SEC-001 | source/live negative passed | `crates/deskbotd/src/window_inventory.rs::blocked_window_and_focus_are_both_absent` | `cargo test -p deskbotd window_inventory::tests::blocked_window_and_focus_are_both_absent` |
| DB-SEC-002 | source passed, real-lock VM gap | `crates/deskbotd/src/session.rs::missing_or_failed_required_watcher_keeps_gate_closed` | `cargo test -p deskbotd session::tests` |
| DB-SEC-003 | source and role-detection passed | `crates/deskbot-atspi/src/snapshot.rs::protected_node_value_is_never_requested` | `cargo test -p deskbot-atspi snapshot::tests::protected_node_value_is_never_requested` |
| DB-IPC-010 | source/development-host passed | `crates/deskbotd/src/lib.rs::socket_is_mode_0600_and_wrong_uid_peer_is_rejected` | `cargo test -p deskbotd socket_is_mode_0600_and_wrong_uid_peer_is_rejected`; installed socket modes are separate evidence |
| DB-AUDIT-001 | source/live passed | `crates/deskbotd/src/audit.rs::rotation_is_bounded_and_list_rejects_malformed_rows` | `cargo test -p deskbotd audit::tests` plus semantic action audit observation |
| DB-BIND-001 | source authoritative contract and native-Wayland verified-fallback live passed | `tests/gnome/live_xwayland_calculator_e2e.py::PASS_WAYLAND_REAL_SEMANTIC_ACTION` | `python3 tests/gnome/live_wayland_calculator_e2e.py` wraps the shared strict harness; authoritative hint selection remains source-tested by `authoritative_hint_wins` |
| DB-APPINV-010 | source/development-host passed | `crates/deskbot-mcp/src/lib.rs::application_catalog_accepts_no_model_selected_scope_or_native_metadata` | `cargo test -p deskbot-mcp application_catalog_accepts_no_model_selected_scope_or_native_metadata` |
| DB-WORKER-001 | source passed | `crates/deskbot-atspi/src/process_worker.rs::post_dispatch_timeout_is_unknown_and_circuit_is_per_application` | `cargo test -p deskbot-atspi process_worker::tests -- --test-threads=1` |
| DB-CACHE-001 | source passed | `crates/deskbot-atspi/src/cache.rs::sequence_gap_or_listener_loss_invalidates_and_clears` | `cargo test -p deskbot-atspi cache::tests` |
| DB-IPC-020 | source passed, wrong-UID live gap | `crates/deskbotd/src/lib.rs::malformed_and_partial_ipc_frames_are_rejected` | `cargo test -p deskbotd malformed_and_partial_ipc_frames_are_rejected` plus protocol framing tests |
| DB-RUNTIME-001 | source passed | `crates/deskbotd/src/lib.rs::peer_wait_limit_is_sixteen_and_releases_capacity` | `cargo test -p deskbotd`; includes token buckets, peer wait RAII, cancellation, idempotency and framing negatives |
| DB-PERF-001 | source deadline passed, latency distribution gap | `crates/deskbot-atspi/src/snapshot_worker.rs::hung_snapshot_worker_is_killed_at_deadline` | `cargo test -p deskbot-atspi snapshot_worker::tests::hung_snapshot_worker_is_killed_at_deadline` |
| DB-PERF-002 | source passed | `tests/security/runtime_contracts.rs::provider_cycle_returns_bounded_truthful_partial` | `cargo test --test runtime_contracts provider_cycle_returns_bounded_truthful_partial` |
| DB-PORT-001 | source passed | `crates/deskbot-platform-fake/src/lib.rs::starts_fail_closed_without_any_gnome_dependency` | `cargo test -p deskbot-platform-fake`; dependency-boundary review remains part of docs gate |
| DB-PORT-002 | source passed | `crates/deskbot-platform-fake/src/lib.rs::starts_fail_closed_without_any_gnome_dependency` | `cargo test -p deskbot-platform-fake` |
| DB-PACK-001 | package/development-host passed, clean VM gap | `tests/package/package-lifecycle.test.mjs::DB-PACK-001 package stages all declared entrypoints` | `sh tests/package/run-static.sh` |
| DB-PACK-002 | package passed | `tests/package/package-lifecycle.test.mjs::DB-PACK-002 maintainer scripts never enable user integration` | `node --test tests/package/package-lifecycle.test.mjs` |
| DB-PACK-LIFECYCLE-001 | isolated dpkg root passed | `tests/package/package-lifecycle.sh::DB-PACK-LIFECYCLE-001 disposable install/upgrade/remove/reinstall passed` | Run the script as root; this is not a clean VM |
| DB-PACK-REPRO-001 | fixture passed, final-real-binary gap | `tests/package/package-reproducibility.sh::DB-PACK-REPRO-001 fixture package reproduced` | `sh tests/package/package-reproducibility.sh` |
| DB-XWAYLAND-001 | live fixture passed | `tests/gnome/live_xwayland_calculator_e2e.py::PASS_XWAYLAND_REAL_SEMANTIC_ACTION` | `python3 tests/gnome/live_xwayland_calculator_e2e.py` |
| DB-SNAP-001 | live unsupported result passed | `tests/gnome/live_snap_firefox_probe.py::PASS_SNAP_FIREFOX_READ_ONLY_PROBE` | `python3 tests/gnome/live_snap_firefox_probe.py` |

## Result recording

Source evidence records command, test counts, ignored tests and environment.
Live evidence additionally records target image, desktop/session version,
fixture ownership/teardown and stable PASS token. A skipped live test does not
fall back to its source anchor. Package lifecycle using `--force-depends` is
always labelled isolated dpkg root, never clean install.
