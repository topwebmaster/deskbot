#!/bin/sh
set -eu

usage() {
  echo "usage: $0 VERSION ARCH GUI_BINARY DAEMON_BINARY MCP_BINARY ATSPI_WORKER EXTENSION_DIR OUTPUT_DIR" >&2
  exit 64
}

[ "$#" -eq 8 ] || usage

deskbot_version=$1
deskbot_arch=$2
deskbot_gui=$3
deskbot_daemon=$4
deskbot_mcp=$5
deskbot_worker=$6
deskbot_extension=$7
deskbot_output=$8

if [ -n "${SOURCE_DATE_EPOCH:-}" ]; then
  case $SOURCE_DATE_EPOCH in
    *[!0-9]*|'') echo "SOURCE_DATE_EPOCH must be a non-negative integer" >&2; exit 64 ;;
  esac
fi

for deskbot_file in "$deskbot_gui" "$deskbot_daemon" "$deskbot_mcp" "$deskbot_worker"; do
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
  "$deskbot_stage/usr/share/man/man1" \
  "$deskbot_stage/usr/share/doc/deskbot" \
  "$deskbot_stage/usr/share/gnome-shell/extensions/deskbot@deskbot"

sed \
  -e "s/@VERSION@/$deskbot_version/g" \
  -e "s/@ARCH@/$deskbot_arch/g" \
  packaging/debian/control.in > "$deskbot_stage/DEBIAN/control"

install -m 0755 "$deskbot_gui" "$deskbot_stage/usr/bin/deskbot"
install -m 0755 "$deskbot_daemon" "$deskbot_stage/usr/libexec/deskbotd"
install -m 0755 "$deskbot_mcp" "$deskbot_stage/usr/bin/deskbot-mcp"
install -m 0755 "$deskbot_worker" "$deskbot_stage/usr/libexec/deskbot-atspi-worker"
install -m 0644 packaging/systemd/deskbotd.service "$deskbot_stage/usr/lib/systemd/user/deskbotd.service"
install -m 0644 packaging/desktop/dev.deskbot.Desktop.desktop "$deskbot_stage/usr/share/applications/dev.deskbot.Desktop.desktop"
install -m 0644 src-tauri/icons/icon.png "$deskbot_stage/usr/share/icons/hicolor/512x512/apps/dev.deskbot.Desktop.png"
install -m 0644 src-tauri/icons/icon.svg "$deskbot_stage/usr/share/icons/hicolor/scalable/apps/dev.deskbot.Desktop.svg"
install -m 0644 packaging/debian/copyright "$deskbot_stage/usr/share/doc/deskbot/copyright"
gzip -9 -n -c packaging/man/deskbot.1 >"$deskbot_stage/usr/share/man/man1/deskbot.1.gz"
gzip -9 -n -c packaging/man/deskbot-mcp.1 >"$deskbot_stage/usr/share/man/man1/deskbot-mcp.1.gz"
cp -R "$deskbot_extension/." "$deskbot_stage/usr/share/gnome-shell/extensions/deskbot@deskbot/"
cp -R docs/. "$deskbot_stage/usr/share/doc/deskbot/"

if [ -n "${SOURCE_DATE_EPOCH:-}" ]; then
  deskbot_changelog_date=$(date -R -d "@$SOURCE_DATE_EPOCH")
else
  deskbot_changelog_date=$(date -R)
fi
{
  echo "deskbot ($deskbot_version) unstable; urgency=medium"
  echo
  echo "  * Deskbot $deskbot_version release."
  echo
  echo " -- Deskbot maintainers <maintainers@deskbot.dev>  $deskbot_changelog_date"
} | gzip -9 -n >"$deskbot_stage/usr/share/doc/deskbot/changelog.gz"

# Release artifacts are copied before stripping, so source build outputs remain
# untouched. Shell fixtures used by assembly tests are deliberately skipped.
for deskbot_elf in \
  "$deskbot_stage/usr/bin/deskbot" \
  "$deskbot_stage/usr/bin/deskbot-mcp" \
  "$deskbot_stage/usr/libexec/deskbotd" \
  "$deskbot_stage/usr/libexec/deskbot-atspi-worker"
do
  if file "$deskbot_elf" | grep -q 'ELF'; then
    strip --strip-unneeded --remove-section=.comment "$deskbot_elf"
  fi
done

find "$deskbot_stage" -type d -exec chmod 0755 {} \;
find "$deskbot_stage/usr/share" -type f -exec chmod 0644 {} \;

(
  cd "$deskbot_stage"
  find usr -type f -print0 | sort -z | xargs -0 md5sum
) >"$deskbot_stage/DEBIAN/md5sums"
chmod 0644 "$deskbot_stage/DEBIAN/md5sums"

# dpkg-deb consumes SOURCE_DATE_EPOCH for control-archive metadata, while the
# data archive still reflects staged inode mtimes. Normalizing both files and
# directories makes two builds from identical inputs byte-for-byte identical.
if [ -n "${SOURCE_DATE_EPOCH:-}" ]; then
  find "$deskbot_stage" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} \;
fi

dpkg-deb --root-owner-group --build "$deskbot_stage" "$deskbot_output/deskbot_${deskbot_version}_${deskbot_arch}.deb"
