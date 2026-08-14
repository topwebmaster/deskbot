#!/bin/sh
set -eu

deskbot_repro_area=$(mktemp -d "${TMPDIR:-/tmp}/deskbot-repro.XXXXXX")
trap 'rm -rf -- "$deskbot_repro_area"' EXIT HUP INT TERM
install -d -m 0755 "$deskbot_repro_area/one" "$deskbot_repro_area/two"

build_once() {
  deskbot_repro_output=$1
  SOURCE_DATE_EPOCH=1786665600 sh packaging/build-deb.sh \
    0.1.0 amd64 \
    tests/package/package-assembly.sh \
    tests/package/package-assembly.sh \
    tests/package/package-assembly.sh \
    tests/package/package-assembly.sh \
    tests/package/fixtures/extension \
    "$deskbot_repro_output" >/dev/null
}

build_once "$deskbot_repro_area/one"
build_once "$deskbot_repro_area/two"

deskbot_hash_one=$(sha256sum "$deskbot_repro_area/one/deskbot_0.1.0_amd64.deb" | cut -d ' ' -f 1)
deskbot_hash_two=$(sha256sum "$deskbot_repro_area/two/deskbot_0.1.0_amd64.deb" | cut -d ' ' -f 1)
[ "$deskbot_hash_one" = "$deskbot_hash_two" ]

echo "DB-PACK-REPRO-001 fixture package reproduced: $deskbot_hash_one"
