# GNOME 50 live evidence — 2026-08-14

This record separates installed/live observations from static contract tests.
It was collected on Ubuntu 26.04 amd64, GNOME Shell 50.1, in a native Wayland
user session. Runtime D-Bus unique names, Mutter handles, opaque Deskbot refs,
and the numeric fixture PIDs are intentionally omitted.

| Evidence ID | Harness/result |
| --- | --- |
| `DB-GNOME-001` | `live_extension_events_e2e.py` / `PASS_EXTENSION_EVENT_LIFECYCLE` |
| `DB-GNOME-LIFECYCLE-001` | `live_extension_lifecycle_e2e.py` / `PASS_EXTENSION_LIFECYCLE` |
| `DB-XWAYLAND-001` | `live_xwayland_calculator_e2e.py` / `PASS_XWAYLAND_REAL_SEMANTIC_ACTION` |
| `DB-BIND-001` | `live_wayland_calculator_e2e.py` / `PASS_WAYLAND_REAL_SEMANTIC_ACTION` |
| `DB-SNAP-001` | `live_snap_firefox_probe.py` / `PASS_SNAP_FIREFOX_READ_ONLY_PROBE` |

## Installed extension and owner

- `gnome-extensions info deskbot@deskbot` reported `Enabled: Yes` and
  `State: ACTIVE`.
- `dev.deskbot.Shell` and `org.gnome.Shell` resolved to the same unique D-Bus
  owner.
- The installed and workspace `extension.js` files were byte-identical, with
  SHA-256 `325cde5047d627763441a0ac8bd6ebf7ce7e1f424befc0276fe90ef82c00603b`.
- `GetSnapshot` returned schema version 1, a provider epoch, a monotonic
  revision, the focused handle, and the current eligible inventory.

This proves the installed file and owner boundary. It does not by itself prove
that GNOME Shell evaluated the current file; the reload observation below is a
separate gate.

## Provider lifecycle

`tests/gnome/live_extension_lifecycle_e2e.py` performed one controlled
disable/enable cycle without manipulating any user window:

- the D-Bus owner disappeared after disable and returned after enable;
- the provider epoch changed;
- a handle from the previous epoch was rejected as
  `dev.deskbot.Error.TargetUnavailable`;
- the extension returned to `ACTIVE`.

Result: `PASS_EXTENSION_LIFECYCLE`.

GNOME Shell 50 did not reevaluate the updated JavaScript module during that
cycle. The re-enabled live module still emitted Shell's transient
`window:<sequence>` tracker ID for one window, although both the installed and
workspace sources normalize that value to null. The Rust GNOME adapter also
normalizes this value before creating identity evidence, so it cannot
authorize a target. Nevertheless, live verification of the JavaScript fix
requires a new GNOME Shell process started after the fixed package is present.
Disable/enable is not accepted as source-reload evidence.

## Inventory and event lifecycle

`tests/gnome/live_extension_events_e2e.py` created one uniquely titled
`xmessage` fixture and manipulated only that fixture. It verified:

- `WindowAdded` on creation and `WindowRemoved` after exact-PID teardown;
- `Activate` returned true only after the fixture became the focused Mutter
  window;
- `WindowChanged` and reconciled snapshots reflected X11 iconification,
  title change, and a move to an alternate workspace;
- `FocusChanged` was emitted;
- revisions never regressed and advanced across the lifecycle;
- the fixture was classified `xwayland` exclusively from Mutter client type.

Observed signal counts were one `WindowAdded`, six `WindowChanged`, one
`WindowRemoved`, and two `FocusChanged`. Counts are evidence for this run, not
an API promise: signals are invalidation hints and clients still reconcile
through `GetSnapshot`.

Result: `PASS_EXTENSION_EVENT_LIFECYCLE`.

## Native Wayland semantic E2E

`tests/gnome/live_wayland_calculator_e2e.py` runs the same strict MCP harness
as the XWayland fixture but removes any inherited `GDK_BACKEND` override and
requires Mutter to report `backend=wayland`.

Against the finally installed candidate package it observed:

- exactly one policy-authorized Calculator window with native Wayland backend;
- a complete, non-truncated snapshot at generation 6;
- exactly one button named `7` with one advertised `invoke` action;
- a confirmed semantic interaction;
- a complete later snapshot at generation 8 whose result textbox changed from
  no value to `7`;
- `STALE_SNAPSHOT` for the old generation and action ref;
- a final generation 9 with the value still `7`, proving no second effect;
- exact executable/PID/start-time teardown of the owned Calculator fixture.

Result: `PASS_WAYLAND_REAL_SEMANTIC_ACTION` (`DB-BIND-001`).

Calculator again published no complete Mutter accessibility hint pair. This
therefore proves the candidate native-Wayland path through the PID-scoped,
exact-title `verified_fallback`; it does not prove the authoritative hint path
or support for unrelated Wayland toolkits.

## Deterministic XWayland semantic E2E

`tests/gnome/live_xwayland_calculator_e2e.py` launched a dedicated Calculator
with `GDK_BACKEND=x11`. Before launch, MCP confirmed that no authorized
Calculator window existed. The harness recorded the fixture PID and Linux
process start time and later terminated only that exact process.

Observed path:

1. `deskbot_list_windows` returned exactly one policy-authorized Calculator,
   classified by Mutter as `backend=xwayland`.
2. `deskbot_get_state` returned a complete, non-truncated generation.
3. The snapshot contained exactly one button named `7` with an advertised
   `invoke` operation.
4. `deskbot_interact` invoked that operation through AT-SPI; no coordinate or
   synthetic input API was used.
5. A later complete generation exposed `7` in the Calculator result text.
6. Reusing the old generation and action ref with a new idempotency key
   returned `STALE_SNAPSHOT`.
7. A final snapshot remained `7`, not `77`, proving the stale request caused no
   second effect.
8. The tracked process was removed and no fixture window remained.

Result: `PASS_XWAYLAND_REAL_SEMANTIC_ACTION`.

This proves the development-candidate XWayland path for the deterministic GTK Calculator
fixture: extension inventory and classification, authorized identity,
PID-scoped exact-title binding, bounded snapshot, semantic action, generation
invalidation, and exact teardown. It does not imply that every X11 application
publishes usable AT-SPI semantics.

## Snap Firefox read-only feasibility

`tests/gnome/live_snap_firefox_probe.py` launched Snap Firefox 153.0.4-1,
revision 8754, with a unique temporary profile below Snap's user-common
directory. The existing user Firefox profile was not opened. No semantic
action was attempted.

The extension observed one native-Wayland window with:

- title `Mozilla Firefox`;
- desktop ID `firefox_firefox.desktop`;
- WM class `firefox_firefox`;
- sandbox ID `firefox_firefox`;
- no complete Mutter accessibility hint pair.

The AT-SPI registry exposed one application root whose D-Bus daemon PID
matched the exact tracked Firefox process. Calling
`org.a11y.atspi.Accessible.GetChildren` on that application returned
`Access denied`; therefore no top-level candidate could be verified and no
window-to-accessibility binding could be established. Deskbot correctly has no
coordinate, screenshot, OCR, XTest, libei, or synthetic fallback.

Result: `PASS_SNAP_FIREFOX_READ_ONLY_PROBE`, with support result
`unsupported_accessibility_application_denied_or_unavailable`.

Teardown used the exact transient systemd scope created for the fixture. The
scope, Firefox processes, fixture window, and temporary profile were absent
after the probe.

## Reproduction

Static and adapter contracts:

```bash
python3 -m unittest discover -s tests/gnome -p 'test_*.py'
CARGO_TARGET_DIR=/tmp/deskbot-gnome-target cargo test -p deskbot-platform-gnome
```

Live probes must run from the graphical user session after installing and
enabling Deskbot. Each probe refuses to reuse an existing target and owns its
fixture lifecycle:

```bash
python3 tests/gnome/live_extension_lifecycle_e2e.py
python3 tests/gnome/live_extension_events_e2e.py
python3 tests/gnome/live_wayland_calculator_e2e.py
python3 tests/gnome/live_xwayland_calculator_e2e.py
python3 tests/gnome/live_snap_firefox_probe.py
```

The Firefox probe is read-only with respect to UI semantics but creates and
removes a temporary Snap profile. The lifecycle probe briefly makes the
platform provider unavailable and therefore must not run while another
Deskbot operation is in flight.

## Capability manifest proposal

`docs/platforms/platform-capabilities.toml` is root-integrator owned and was
not modified by this slice. The live evidence supports the following exact
review proposal:

- promote `windows.enumerate` for this exact GNOME environment: initial
  snapshot plus tracked create/remove reconciliation is live-proven;
- add or promote `windows.events`, `windows.minimized`, `windows.workspace`,
  `windows.activate`, `windows.focus_verify`, and
  `windows.backend_classification` with the
  `PASS_EXTENSION_EVENT_LIFECYCLE` evidence. The mechanism is Mutter inventory
  plus D-Bus invalidation hints and full-snapshot reconciliation; focus success
  is observed, not inferred from request acceptance;
- change `windows.xwayland` from `unsupported` to `partial`, mechanism
  `Mutter X11 client classification plus PID-scoped AT-SPI binding`, quality
  `verified_fallback`, evidence `DB-XWAYLAND-001`, verified `2026-08-14`, and
  limit the claim to the deterministic GTK Calculator fixture;
- keep `applications.snap-firefox-a11y` `unsupported`, mechanism
  `same-PID AT-SPI application root denied GetChildren`, quality
  `unavailable`, evidence `DB-SNAP-001`, verified `2026-08-14`;
- add or update `a11y.bind_verified_fallback` as `supported` for the exact
  native Wayland and XWayland Calculator fixtures only, quality
  `verified_fallback`, evidence `DB-BIND-001` and `DB-XWAYLAND-001`, verified
  `2026-08-14`;
- keep `a11y.bind_authoritative` experimental: neither Calculator fixture
  published a complete Mutter hint pair, so the authoritative path remains
  contract-tested but not live-proven.

No broader statement such as “XWayland applications are supported” or “Snap
applications are unsupported” follows from these fixtures.
