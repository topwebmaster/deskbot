# GNOME 50 platform adapter

This directory describes the first Deskbot desktop-platform implementation:
Ubuntu 26.04, GNOME Shell 50, and a Wayland session. It is an adapter to the
portable contracts, not a definition of those contracts.

## Components

- `extension/extension.js` runs inside GNOME Shell and owns
  `dev.deskbot.Shell` on the user session bus.
- `deskbot-platform-gnome` validates the D-Bus owner, converts the private
  Shell inventory into `deskbot-platform` records, and binds windows to AT-SPI
  top-level objects.
- The shared AT-SPI provider performs tree traversal and semantic actions. The
  extension never reads accessibility content and never performs input.

The extension is deliberately available only in the `user` session mode. It
does not run in GDM or `unlock-dialog`. Losing the D-Bus owner makes the
provider unavailable and invalidates all handles in the daemon. A newly
enabled extension generates a new random provider epoch.

## Trust boundary

`dev.deskbot.Shell` is not trusted merely because that well-known name exists.
The Rust adapter resolves both `dev.deskbot.Shell` and `org.gnome.Shell` through
`org.freedesktop.DBus.GetNameOwner` and accepts the provider only when both
names have the same unique owner. This equality is checked before and after
every snapshot and activation request, so a name-owner transition during an
operation fails closed. Unix process identity and allowlist matching remain
daemon responsibilities.

GNOME metadata is evidence, not authorization:

- `desktop_id` comes from `Shell.WindowTracker` only when it identifies an XDG
  desktop entry. Shell's transient `window:<sequence>` fallback is private
  compositor state and is normalized to null rather than published as identity;
- GTK application ID, WM class and sandboxed application ID come from Mutter;
- PID is revalidated by the daemon against process start time, executable, UID,
  cgroup and sandbox evidence before model-visible access or side effects;
- WM class alone is never strong identity evidence.

No native Mutter object or stable sequence is exposed to MCP clients. The
private platform handle has the form `<random-epoch>:<stable-sequence>` and is
accepted only during that extension epoch.

## Inventory semantics

The provider calls `global.display.list_all_windows()` so minimized windows are
included. Only `NORMAL`, `DIALOG`, and `MODAL_DIALOG` windows that are not
skip-taskbar are tracked. Popups, desktop, dock, override-redirect, Shell UI and
lock-screen surfaces are excluded.

`GetSnapshot` is the source of truth. It returns one JSON document with:

- `protocol_version`;
- random `provider_epoch`;
- monotonic `revision` within that epoch;
- `focused_window_id`, or null when focus is outside the eligible inventory;
- a complete normalized window list.

Signals are invalidation hints. Consumers must fetch `GetSnapshot` after a
signal rather than construct authoritative state from deltas alone. This makes
missed or reordered D-Bus signals recoverable. The tracked invalidations are:

- window creation and unmanage;
- title and minimized property changes;
- workspace changes;
- global focus changes.

`Activate` accepts only a handle currently owned by this extension instance.
It calls GNOME Shell's normal activation path and waits up to one second for
`global.display.focus_window` to equal the target. Accepted activation without
verified focus is reported as `dev.deskbot.Error.FocusDenied`.

## Window-to-AT-SPI binding

The binder has two fail-closed paths:

1. When both `a11y-dbus-name` and `a11y-object-path` are present, an exact
   candidate match is authoritative. A conflicting known PID rejects it.
2. If the complete hint pair is absent, the only v0.1 fallback requires the
   same PID and an exact normalized title, with exactly one candidate.

Zero candidates are temporarily unavailable. Multiple candidates are
ambiguous. Missing PID/title fallback evidence is unsupported. Geometry,
window order, fuzzy titles and a "best" candidate are never used. The daemon
must still bind before reading an accessibility tree or acting.

Candidate discovery completeness is part of the GNOME binding precondition.
An exact Mutter bus-name/object-path hint may bind when discovery is partial:
the object reference itself is authoritative and unrelated omitted
applications cannot create a second equal reference. PID plus title is only a
verified fallback when discovery is complete for applications that could be
the target. The provider first obtains each application root's PID from the
AT-SPI D-Bus daemon. A root with a known different PID is excluded without
walking its children and cannot make target discovery incomplete. A same-PID
root that cannot be enumerated, an unknown-PID root, or the candidate bound
being reached still closes the fallback as temporarily unavailable. Missing
target PID or title remains unsupported rather than being invented or retried
as weaker evidence.

### AT-SPI candidate discovery contract

On GNOME 50 the AT-SPI bus address is returned by
`org.a11y.Bus.GetAddress()` at `/org/a11y/bus` on the user session bus. The
candidate provider reads
`org.a11y.atspi.Accessible.GetChildren()` from
`org.a11y.atspi.Registry:/org/a11y/atspi/accessible/root`; each returned
application reference is queried for its accessible children. Candidate PID is
obtained from `org.freedesktop.DBus.GetConnectionUnixProcessID` on that AT-SPI
bus, while top-level title and role come from the object's
`org.a11y.atspi.Accessible` interface. Unique bus names and object paths are
runtime-only values and must never be persisted or exposed through MCP.

A live native-Wayland Calculator observation on Ubuntu 26.04 / GNOME 50.1
produced one window with PID `676503` and title `Calculator`, and one AT-SPI
top-level with the same PID and exact title and role `window`. Mutter did not
publish its accessibility hint pair in that run, so this observation proves
the verified fallback mechanism, not authoritative binding. The observed
unique bus name and generated object UUID were deliberately not recorded as a
portable fixture because both change between processes.

The installed candidate later completed a strict native-Wayland MCP E2E using
a separately tracked Calculator: complete snapshot, semantic `invoke` of the
unique `7` button, result textbox change to `7` in a newer generation, stale
ref rejection without a second effect, and exact PID/start-time teardown. This
is live evidence for the verified fallback on that fixture, not for the
authoritative hint path or every Wayland application.

A deterministic XWayland Calculator fixture also completed the full
inventory, verified-fallback binding, bounded snapshot, semantic action, and
stale-generation negative path. A same-version Snap Firefox fixture exposed a
same-PID AT-SPI application root but denied `GetChildren`, so Firefox remains
honestly unsupported for accessibility on that image. See
[the dated live evidence](live-evidence-2026-08-14.md) for exact scope and
reproduction commands.

A separate uniquely titled X11 fixture live-verified create, reconciled
change, focus confirmation, minimize, workspace, title, remove, monotonic
revision, and all four invalidation signal families. Signal counts are not
contractual; the full snapshot remains authoritative.

## Private D-Bus contract

The canonical introspection XML is `extension/dev.deskbot.Shell1.xml`.

| Member | Contract |
| --- | --- |
| `GetSnapshot() -> s` | JSON snapshot, schema version 1. |
| `Activate(s) -> b` | Activates a current private handle; true means focus was observed. |
| `WindowAdded(s)` | Window JSON invalidation hint. |
| `WindowChanged(s)` | Window JSON invalidation hint. |
| `WindowRemoved(s)` | Removed private handle. |
| `FocusChanged(s)` | Current eligible handle, or empty string. |
| `InventoryReset(s,t)` | New epoch and its current revision. |

The JSON wire format is private to this adapter. Portable crates must depend on
`deskbot-platform` types rather than deserialize it themselves.

## Installation lifecycle

The Debian target installs the extension into:

```text
/usr/share/gnome-shell/extensions/deskbot@deskbot/
```

Package installation must not enable it. The GUI performs an explicit,
user-approved `gnome-extensions enable deskbot@deskbot` operation. An extension
installed through extensions.gnome.org can normally be registered without
logout. This local package is different: when its previously unknown system
extension is installed after GNOME Shell 50 has already started, the running
Shell scans neither the system directory nor a force-installed local copy
again. GNOME 50 also reports `ReloadExtension` as deprecated and unsupported.
In that specific case a new Shell/session is required before
`gnome-extensions enable` can find the UUID. GNOME Shell cannot be restarted in
place during a native Wayland session; documentation and UI must never
recommend Alt+F2 `r`.

Disable/enable, D-Bus name loss, logout/login, and extension upgrade are normal
lifecycle events. Every return creates a new epoch, forcing a full inventory
and invalidating old Deskbot snapshot references.

## Verification tiers

Static and Rust tests establish only schema/conversion/binding behavior:

```bash
python3 -m unittest discover -s tests/gnome -p 'test_*.py'
cargo test -p deskbot-platform-gnome
```

The following are separate live release evidence and must run in a clean Ubuntu
26.04 GNOME 50 Wayland session:

1. Install and explicitly enable the extension.
2. Verify that the two well-known D-Bus names resolve to the same unique owner.
3. Exercise initial inventory, creation, minimize, workspace, title, focus and
   unmanage with native Wayland and deterministic XWayland fixtures.
4. Disable/enable the extension and prove epoch replacement and stale-handle
   rejection.
5. Lock during snapshot/activation and prove daemon-level fail-closed behavior.
6. Bind GTK fixtures through authoritative hints; exercise the documented
   verified fallback separately.

No local static result may be recorded as live GNOME, installed-package, or
XWayland evidence.

See [limitations](limitations.md) for capabilities that remain unproven or
intentionally unsupported.
