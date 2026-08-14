#!/bin/sh
set -eu

if [ "$(id -u)" -ne 0 ]; then
  echo "package-lifecycle.sh requires root for an isolated dpkg --root lifecycle" >&2
  exit 77
fi

deskbot_project=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cd "$deskbot_project"

# Exercise dpkg's real install/configure/upgrade/remove/reinstall state machine
# inside a disposable filesystem. Maintainer scripts are intentionally inert;
# script-chrootless lets dpkg execute their /bin/sh without populating an entire
# Ubuntu root and is safe here because static tests reject every integration
# command before this script runs.
deskbot_test_area=$(mktemp -d "${TMPDIR:-/tmp}/deskbot-lifecycle.XXXXXX")
trap 'rm -rf -- "$deskbot_test_area"' EXIT HUP INT TERM

deskbot_root="$deskbot_test_area/root"
deskbot_admin="$deskbot_root/var/lib/dpkg"
deskbot_v1="$deskbot_test_area/v1"
deskbot_v2="$deskbot_test_area/v2"
install -d -m 0755 "$deskbot_admin" "$deskbot_root/var/log" "$deskbot_v1" "$deskbot_v2"
install -m 0644 /dev/null "$deskbot_admin/status"

build_fixture() {
  deskbot_fixture_version=$1
  deskbot_fixture_output=$2
  SOURCE_DATE_EPOCH=1786665600 sh packaging/build-deb.sh \
    "$deskbot_fixture_version" amd64 \
    tests/package/package-assembly.sh \
    tests/package/package-assembly.sh \
    tests/package/package-assembly.sh \
    tests/package/package-assembly.sh \
    tests/package/fixtures/extension \
    "$deskbot_fixture_output" >/dev/null
}

run_dpkg() {
  dpkg \
    --root="$deskbot_root" \
    --admindir="$deskbot_admin" \
    --log="$deskbot_root/var/log/dpkg.log" \
    --force-script-chrootless \
    --force-depends \
    "$@"
}

build_fixture 0.1.0 "$deskbot_v1"
build_fixture 0.1.1 "$deskbot_v2"

run_dpkg --install "$deskbot_v1/deskbot_0.1.0_amd64.deb" >/dev/null
[ "$(run_dpkg --status deskbot | sed -n 's/^Status: //p')" = "install ok installed" ]
[ -x "$deskbot_root/usr/bin/deskbot" ]

deskbot_config="$deskbot_root/home/test/.config/deskbot/config.toml"
deskbot_audit="$deskbot_root/home/test/.local/state/deskbot/audit.jsonl"
install -d -m 0700 "$(dirname "$deskbot_config")" "$(dirname "$deskbot_audit")"
: >"$deskbot_config"
: >"$deskbot_audit"
chmod 0600 "$deskbot_config" "$deskbot_audit"

run_dpkg --install "$deskbot_v2/deskbot_0.1.1_amd64.deb" >/dev/null
[ "$(run_dpkg --status deskbot | sed -n 's/^Version: //p')" = "0.1.1" ]
[ -f "$deskbot_config" ]
[ -f "$deskbot_audit" ]

run_dpkg --remove deskbot >/dev/null
[ ! -e "$deskbot_root/usr/bin/deskbot" ]
[ -f "$deskbot_config" ]
[ -f "$deskbot_audit" ]

run_dpkg --install "$deskbot_v2/deskbot_0.1.1_amd64.deb" >/dev/null
[ "$(run_dpkg --status deskbot | sed -n 's/^Status: //p')" = "install ok installed" ]
[ -x "$deskbot_root/usr/bin/deskbot-mcp" ]
[ -f "$deskbot_config" ]
[ -f "$deskbot_audit" ]

echo "DB-PACK-LIFECYCLE-001 disposable install/upgrade/remove/reinstall passed"
