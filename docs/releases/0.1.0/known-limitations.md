# Known limitations

- Production support is restricted to Ubuntu 26.04 amd64, GNOME 50, Wayland.
- XWayland remains unsupported until its deterministic spike passes.
- Snap Firefox may remain unsupported when authoritative accessibility binding is unavailable.
- No synthetic or coordinate input, named key injection, screenshots, OCR, network MCP, or arbitrary launch arguments.
- Installed-application discovery is implemented through GIO and guarded by a
  fresh two-source GNOME ScreenShield/logind check. Continuous lock signals,
  cancellation and `session_epoch` invalidation are still required before any
  state-changing operation can be production-ready. Full-inventory consent is
  currently an exact per-user systemd environment setting; the control-panel
  toggle is not wired yet.
- A GNOME Shell 50 instance already running when a previously unknown local
  system extension is installed does not rescan that directory. This specific
  local-install case requires a new Shell/session; remote EGO installs generally
  do not. The installed-host check observed this and does not claim the
  extension active.
- On the tested Ubuntu 26.04 user manager, `ProtectClock`, `ProtectKernelLogs`,
  and `ProtectKernelModules` fail user services at `218/CAPABILITIES`; the unit
  omits those three directives and retains the independently verified controls.
