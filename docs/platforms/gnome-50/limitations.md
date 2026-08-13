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
  fallback exists.
- PID plus normalized title fallback is intentionally conservative. Multiple
  documents with the same process and title cannot be bound and will fail
  closed.
- Signals are invalidation hints, not an event journal. The daemon reconciles
  using a full snapshot after every signal and after D-Bus reconnect.
- The Shell-extension slice does not own session lock observation. The daemon
  implements the independent two-source ScreenShield/logind request gate
  documented in [session-state gate](../../architecture/session-state-gate.md).
  Continuous signal-driven cancellation and epoch invalidation remain pending.
  GIO launch, control plane, AT-SPI, allowlist, audit and MCP remain outside the
  Shell-extension ownership boundary.
- Static contract tests do not prove that GNOME 50 accepts the extension, that
  Mutter publishes the accessibility properties for a particular application,
  or that focus activation succeeds under a real compositor.
