# Known limitations

- Production support is restricted to Ubuntu 26.04 amd64, GNOME 50, Wayland.
- XWayland remains unsupported until its deterministic spike passes.
- Snap Firefox may remain unsupported when authoritative accessibility binding is unavailable.
- No synthetic or coordinate input, named key injection, screenshots, OCR, network MCP, or arbitrary launch arguments.
- Installed-application discovery is implemented through GIO, but the packaged
  daemon remains fail-closed with `SESSION_LOCKED` until the production session
  state provider confirms `unlocked`. Full-inventory consent currently has an
  exact operator environment injection for development; the control-panel
  toggle is not wired yet.
