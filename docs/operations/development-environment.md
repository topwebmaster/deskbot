# Development environment

Required baseline: Rust 1.97.1, Node 24, pnpm 11, GJS 1.88, GNOME 50, AT-SPI
2.60, WebKitGTK 4.1, and Debian packaging tools. Portable unit tests do not
require GNOME. Live gates require a disposable Ubuntu 26.04 GNOME Wayland VM or
nested session and explicit accessibility/extension enablement.

For native Tauri compilation on Ubuntu 26.04, install the development baseline:

```bash
sudo apt update
sudo apt install --yes \
  build-essential pkg-config file \
  libwebkit2gtk-4.1-dev libgtk-3-dev libglib2.0-dev \
  libgdk-pixbuf-2.0-dev libcairo2-dev libpango1.0-dev libatk1.0-dev \
  libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev
```

Verify the native metadata before compiling:

```bash
pkg-config --modversion \
  glib-2.0 gobject-2.0 gio-2.0 gdk-3.0 gdk-pixbuf-2.0 \
  cairo pango atk webkit2gtk-4.1 javascriptcoregtk-4.1
```

Then build the native deliverables:

```bash
cargo +stable build --release \
  -p deskbot-desktop -p deskbotd -p deskbot-mcp
```
