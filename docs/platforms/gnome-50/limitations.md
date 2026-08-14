# GNOME 50 limitations

- The implementation targets GNOME Shell 50 only. GNOME 49/51 compatibility is
  neither declared nor inferred from JavaScript syntax compatibility.
- Window enumeration and activation depend on a Shell extension because core
  Wayland protocols do not provide a global trusted window inventory.
- The extension is absent in `unlock-dialog` and GDM session modes. Global
  lock gating is owned by the daemon's independent session-state provider;
  extension disappearance is additionally treated as platform unavailable.
- `Meta.Window.get_client_type()` distinguishes native Wayland from X11 clients
  hosted by XWayland. It does not prove accessibility support.
- `Shell.WindowTracker` can initially return a transient `window:<sequence>`
  application ID for a native Wayland window. Deskbot treats it as unknown,
  not as a desktop ID; later title or focus events do not imply that a desktop
  entry association will become available.
- Snap Firefox and other sandboxed or multi-process applications can expose no
  usable AT-SPI tree or an ambiguous top-level. They must return unsupported or
  ambiguous; no coordinate click, screenshot, OCR, XTest or synthetic input
  fallback exists. Snap Firefox 153.0.4-1 revision 8754 was observed with a
  same-PID AT-SPI application root whose `GetChildren` call returned
  `Access denied`; this exact target is therefore unsupported on the verified
  image.
- PID plus normalized title fallback is intentionally conservative. Multiple
  documents with the same process and title cannot be bound and will fail
  closed. It is also disabled whenever target-scoped discovery is incomplete:
  a same-PID root fails, a root PID is unknown, or the candidate bound is
  reached. An inaccessible root with a proven different PID is safely skipped
  and does not make unrelated applications unpredictable.
- Native Wayland Calculator on the verified GNOME 50.1 environment exposed a
  unique PID-and-title AT-SPI top-level but no Mutter `a11y-dbus-name` and
  `a11y-object-path` pair. Authoritative binding therefore remains unproven in
  live evidence; only the verified fallback has been observed end to end. A
  strict MCP run completed `invoke(7)`, observed textbox value `7` in a newer
  generation, rejected the stale ref without a second effect, and removed only
  its tracked fixture PID.
- XWayland is live-proven only for a deterministic GTK Calculator fixture. The
  fixture completed a semantic `invoke`, observed the result in a newer
  generation, and rejected a stale ref without a second effect. Other X11
  toolkits can expose missing, incomplete, or ambiguous AT-SPI and must fail
  closed rather than inherit Calculator's support result.
- GNOME Shell 50 caches the evaluated extension JavaScript module. A
  disable/enable cycle changed provider epoch and rejected stale handles, but
  did not load an updated module from a byte-identical-on-disk installed
  source. Extension-source fixes require a new GNOME Shell process started
  after package installation; disable/enable is not reload evidence. The Rust
  adapter independently rejects transient `window:<sequence>` desktop
  identities at its boundary.
- Signals are invalidation hints, not an event journal. The daemon reconciles
  using a full snapshot after every signal and after D-Bus reconnect.
- The Shell-extension slice does not own session lock observation. The daemon
  implements the independent two-source ScreenShield/logind request gate
  documented in [session-state gate](../../architecture/session-state-gate.md),
  including continuous fail-closed watchers and synchronous invalidation
  hooks. GIO launch, control plane, AT-SPI, allowlist, audit and MCP remain
  outside the Shell-extension ownership boundary.
- Static contract tests do not prove that GNOME 50 accepts the extension, that
  Mutter publishes the accessibility properties for a particular application,
  or that focus activation succeeds under a real compositor.
