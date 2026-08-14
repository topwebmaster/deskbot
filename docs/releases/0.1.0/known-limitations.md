# Known limitations

- Intended v0.1 production support is restricted to Ubuntu 26.04 amd64, GNOME
  50, Wayland; the current development candidate has not completed the clean-VM
  release gate.
- XWayland is partial and fixture-scoped: the deterministic GTK Calculator
  path passed, but Deskbot does not claim arbitrary X11 applications expose
  usable AT-SPI semantics.
- Snap Firefox 153.0.4-1 revision 8754 is unsupported on the tested image: its
  same-PID AT-SPI application root denied child enumeration, so no top-level
  binding could be verified.
- No synthetic or coordinate input, named key injection, screenshots, OCR, network MCP, or arbitrary launch arguments.
- Installed-application discovery is implemented through GIO and guarded by a
  two-source GNOME ScreenShield/logind observer. Required lock, owner, logind,
  session-removal and sleep signals invalidate the session gate synchronously;
  a fresh two-source reconciliation is still performed for model requests.
  Full-inventory consent is disabled by default and controlled by an explicit
  control-panel switch. The server persists it atomically and revocation does
  not require a restart. The exact per-user systemd environment value remains
  only as a migration fallback when no persisted choice exists.
- Verified fallback accessibility binding requires a GNOME window PID and an
  exact normalized title. PID-scoped discovery ignores inaccessible
  applications only when their accessibility-bus PID is proven different;
  same-PID or unknown-PID failures remain fail-closed and can temporarily return
  `PLATFORM_UNAVAILABLE`.
- A GNOME Shell 50 instance already running when a previously unknown local
  system extension is installed does not rescan that directory. A new user
  session discovered and activated the packaged extension. Disable/enable does
  not guarantee re-evaluation of an already loaded JavaScript module. On the
  final development-host run, the currently loaded module still emitted one
  transient `window:*` desktop tracker identifier after package replacement;
  the installed extension source filters it and the Rust GNOME boundary drops
  it again before policy matching, so it cannot authorize a model-plane target.
  A later normal session start is required to live-verify the corrected GJS
  module itself.
- On the tested Ubuntu 26.04 user manager, `ProtectClock`, `ProtectKernelLogs`,
  and `ProtectKernelModules` fail user services at `218/CAPABILITIES`; the unit
  omits those three directives and retains the independently verified controls.
- Lock-source race/fault contracts are source-tested, but a real screen lock was
  not driven unattended in the user's active session. This needs a disposable
  nested or clean VM session.
- The source candidate is not frozen at a clean exact SHA. Lintian passed, but
  final-real-binary reproducibility and clean Ubuntu 26.04 GNOME 50 VM
  acceptance remain release blockers.
