#!/bin/sh
set -eu

deskbot_test_output=$(mktemp -d "${TMPDIR:-/tmp}/deskbot-package-test.XXXXXX")
trap 'rm -rf -- "$deskbot_test_output"' EXIT HUP INT TERM

# The assembly test verifies layout and metadata with inert fixture inputs. It
# does not install the resulting package and is not installed-package evidence.
sh packaging/build-deb.sh \
  0.1.0 amd64 \
  tests/package/package-assembly.sh \
  tests/package/package-assembly.sh \
  tests/package/package-assembly.sh \
  tests/package/fixtures/extension \
  "$deskbot_test_output"

deskbot_test_deb="$deskbot_test_output/deskbot_0.1.0_amd64.deb"
dpkg-deb --info "$deskbot_test_deb" >/dev/null
dpkg-deb --contents "$deskbot_test_deb" | grep -F './usr/bin/deskbot' >/dev/null
dpkg-deb --contents "$deskbot_test_deb" | grep -F './usr/bin/deskbot-mcp' >/dev/null
dpkg-deb --contents "$deskbot_test_deb" | grep -F './usr/libexec/deskbotd' >/dev/null
dpkg-deb --contents "$deskbot_test_deb" | grep -F './usr/lib/systemd/user/deskbotd.service' >/dev/null
dpkg-deb --contents "$deskbot_test_deb" | grep -F './usr/lib/systemd/user/deskbot-identity.service' >/dev/null
if dpkg-deb --contents "$deskbot_test_deb" | grep -F './usr/lib/systemd/user/deskbot-identity.socket' >/dev/null; then
  echo 'identity helper package must not contain a socket activation unit' >&2
  exit 1
fi
dpkg-deb --contents "$deskbot_test_deb" | grep -F './usr/share/gnome-shell/extensions/deskbot@deskbot/metadata.json' >/dev/null

deskbot_root_mode=$(dpkg-deb --contents "$deskbot_test_deb" | awk '$6 == "./" { print $1 }')
[ "$deskbot_root_mode" = "drwxr-xr-x" ]
