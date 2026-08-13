#!/bin/sh
set -eu

usage() {
  echo "usage: $0 VERSION ARCH GUI_BINARY DAEMON_BINARY MCP_BINARY EXTENSION_DIR OUTPUT_DIR" >&2
  exit 64
}

[ "$#" -eq 7 ] || usage

deskbot_version=$1
deskbot_arch=$2
deskbot_gui=$3
deskbot_daemon=$4
deskbot_mcp=$5
deskbot_extension=$6
deskbot_output=$7

for deskbot_file in "$deskbot_gui" "$deskbot_daemon" "$deskbot_mcp"; do
  [ -f "$deskbot_file" ] || { echo "missing release binary: $deskbot_file" >&2; exit 66; }
done
[ -f "$deskbot_extension/metadata.json" ] || { echo "invalid extension directory: $deskbot_extension" >&2; exit 66; }
[ -d "$deskbot_output" ] || { echo "output directory does not exist: $deskbot_output" >&2; exit 73; }

deskbot_stage=$(mktemp -d "${TMPDIR:-/tmp}/deskbot-deb.XXXXXX")
trap 'rm -rf -- "$deskbot_stage"' EXIT HUP INT TERM

install -d -m 0755 \
  "$deskbot_stage/DEBIAN" \
  "$deskbot_stage/usr/bin" \
  "$deskbot_stage/usr/libexec" \
  "$deskbot_stage/usr/lib/systemd/user" \
  "$deskbot_stage/usr/share/applications" \
  "$deskbot_stage/usr/share/icons/hicolor/512x512/apps" \
  "$deskbot_stage/usr/share/icons/hicolor/scalable/apps" \
  "$deskbot_stage/usr/share/doc/deskbot" \
  "$deskbot_stage/usr/share/gnome-shell/extensions/deskbot@deskbot"

sed \
  -e "s/@VERSION@/$deskbot_version/g" \
  -e "s/@ARCH@/$deskbot_arch/g" \
  packaging/debian/control.in > "$deskbot_stage/DEBIAN/control"

install -m 0755 "$deskbot_gui" "$deskbot_stage/usr/bin/deskbot"
install -m 0755 "$deskbot_daemon" "$deskbot_stage/usr/libexec/deskbotd"
install -m 0755 "$deskbot_mcp" "$deskbot_stage/usr/bin/deskbot-mcp"
install -m 0644 packaging/systemd/deskbotd.service "$deskbot_stage/usr/lib/systemd/user/deskbotd.service"
install -m 0644 packaging/desktop/dev.deskbot.Desktop.desktop "$deskbot_stage/usr/share/applications/dev.deskbot.Desktop.desktop"
install -m 0644 src-tauri/icons/icon.png "$deskbot_stage/usr/share/icons/hicolor/512x512/apps/dev.deskbot.Desktop.png"
install -m 0644 src-tauri/icons/icon.svg "$deskbot_stage/usr/share/icons/hicolor/scalable/apps/dev.deskbot.Desktop.svg"
install -m 0755 packaging/debian/postinst "$deskbot_stage/DEBIAN/postinst"
install -m 0755 packaging/debian/prerm "$deskbot_stage/DEBIAN/prerm"
install -m 0755 packaging/debian/postrm "$deskbot_stage/DEBIAN/postrm"
cp -R "$deskbot_extension/." "$deskbot_stage/usr/share/gnome-shell/extensions/deskbot@deskbot/"
cp -R docs/. "$deskbot_stage/usr/share/doc/deskbot/"

find "$deskbot_stage" -type d -exec chmod 0755 {} \;
find "$deskbot_stage/usr/share" -type f -exec chmod 0644 {} \;

dpkg-deb --root-owner-group --build "$deskbot_stage" "$deskbot_output/deskbot_${deskbot_version}_${deskbot_arch}.deb"
