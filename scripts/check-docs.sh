#!/bin/sh
set -eu

test -f docs/index.md
test -f docs/platforms/platform-capabilities.toml
test -f docs/product/acceptance.md
python3 -c 'import json; json.load(open("docs/specifications/schemas/mcp-tools.schema.json"))'
python3 -c 'import json; json.load(open("docs/specifications/schemas/control-status-v1.schema.json"))'

duplicates="$(sed -n 's/^| \(DB-\(FUNC\|SEC\|PERF\|PORT\|PACK\)-[0-9][0-9][0-9]\) |.*/\1/p' docs/product/requirements.md | sort | uniq -d)"
test -z "$duplicates"

for decision in $(seq -w 1 13); do
  find docs/decisions -maxdepth 1 -name "adr-00${decision}-*.md" -print -quit | grep -q .
done

grep -q 'TARGET_UNAVAILABLE' docs/specifications/errors.md
grep -q 'A11Y_MAPPING_AMBIGUOUS' docs/specifications/errors.md
grep -q 'deskbot_interact' docs/specifications/mcp-api.md
grep -q 'deskbot_wait' docs/specifications/mcp-api.md

echo "Deskbot documentation contract checks passed"
