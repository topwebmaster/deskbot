#!/bin/sh
set -eu

test -f docs/index.md
test -f docs/platforms/platform-capabilities.toml
test -f docs/product/acceptance.md
python3 -c 'import json; json.load(open("docs/specifications/schemas/mcp-tools.schema.json"))'
python3 -c 'import json; json.load(open("docs/specifications/schemas/control-status-v1.schema.json"))'
python3 -c 'import json; json.load(open("docs/specifications/schemas/installed-applications-v1.schema.json"))'

duplicates="$(sed -n 's/^| \(DB-\(FUNC\|SEC\|PERF\|PORT\|PACK\)-[0-9][0-9][0-9]\) |.*/\1/p' docs/product/requirements.md | sort | uniq -d)"
test -z "$duplicates"

for decision in $(seq -w 1 13); do
  find docs/decisions -maxdepth 1 -name "adr-00${decision}-*.md" -print -quit | grep -q .
done

grep -q 'TARGET_UNAVAILABLE' docs/specifications/errors.md
grep -q 'A11Y_MAPPING_AMBIGUOUS' docs/specifications/errors.md
grep -q 'deskbot_interact' docs/specifications/mcp-api.md
grep -q 'deskbot_wait' docs/specifications/mcp-api.md

python3 - <<'PY'
from pathlib import Path
import re
import tomllib

root = Path("docs").resolve()

# Every relative documentation link resolves and every Markdown page is at
# most three links from the single entry point.
pages = {path.resolve() for path in root.rglob("*.md")}
graph = {path: [] for path in pages}
for path in pages:
    for raw in re.findall(r"\[[^]]*\]\(([^)]+)\)", path.read_text(encoding="utf-8")):
        target = raw.split("#", 1)[0].strip()
        if not target or "://" in target or target.startswith("/"):
            continue
        resolved = (path.parent / target).resolve()
        if not resolved.exists():
            raise SystemExit(f"broken documentation link: {path}: {raw}")
        if resolved in pages:
            graph[path].append(resolved)

index = (root / "index.md").resolve()
depth = {index: 0}
queue = [index]
while queue:
    page = queue.pop(0)
    if depth[page] >= 3:
        continue
    for linked in graph[page]:
        if linked not in depth:
            depth[linked] = depth[page] + 1
            queue.append(linked)
orphans = pages.difference(depth)
if orphans:
    raise SystemExit("orphan documentation pages: " + ", ".join(str(p.relative_to(root)) for p in sorted(orphans)))

# Requirement registry and the single normative acceptance table are bijective.
requirements_text = (root / "product/requirements.md").read_text(encoding="utf-8")
acceptance_text = (root / "product/acceptance.md").read_text(encoding="utf-8")
conformance_text = (root / "testing/conformance-suite.md").read_text(encoding="utf-8")
requirement_ids = re.findall(r"^\| (DB-(?:FUNC|SEC|PERF|PORT|PACK)-\d{3}) \|", requirements_text, re.M)
acceptance_ids = re.findall(r"^\| (DB-(?:FUNC|SEC|PERF|PORT|PACK)-\d{3}) \|", acceptance_text, re.M)
if len(requirement_ids) != len(set(requirement_ids)):
    raise SystemExit("duplicate requirement ID")
if set(requirement_ids) != set(acceptance_ids) or len(acceptance_ids) != len(set(acceptance_ids)):
    raise SystemExit("requirements and acceptance traceability differ")
acceptance_test_ids = set()
for line in acceptance_text.splitlines():
    if re.match(r"^\| DB-(?:FUNC|SEC|PERF|PORT|PACK)-\d{3} \|", line):
        columns = [column.strip() for column in line.strip("|").split("|")]
        acceptance_test_ids.update(item.strip() for item in columns[3].split(","))
registry_ids = set(re.findall(r"^\| (DB-[A-Z]+(?:-[A-Z]+)*-\d{3}) \|", conformance_text, re.M))
if not acceptance_test_ids.issubset(registry_ids):
    raise SystemExit("acceptance references an unregistered test ID: " + ", ".join(sorted(acceptance_test_ids - registry_ids)))
project = root.parent
for line in conformance_text.splitlines():
    if not re.match(r"^\| DB-[A-Z]+(?:-[A-Z]+)*-\d{3} \|", line):
        continue
    columns = [column.strip() for column in line.strip("|").split("|")]
    match = re.fullmatch(r"`([^`]+)::([^`]+)`", columns[2])
    if not match:
        raise SystemExit(f"invalid conformance anchor: {columns[0]}")
    relative, symbol = match.groups()
    source = project / relative
    if not source.is_file() or symbol not in source.read_text(encoding="utf-8"):
        raise SystemExit(f"stale conformance anchor: {columns[0]} -> {relative}::{symbol}")

# Capability TOML is normative; the checked-in Markdown projection must have
# exactly the same IDs. Supported rows require concrete evidence and a tested
# environment.
manifest = tomllib.loads((root / "platforms/platform-capabilities.toml").read_text(encoding="utf-8"))
capabilities = manifest.get("capability", [])
capability_ids = [item["id"] for item in capabilities]
if len(capability_ids) != len(set(capability_ids)):
    raise SystemExit("duplicate capability ID")
required_capabilities = {
    "windows.enumerate", "windows.events", "windows.minimized", "windows.workspace",
    "windows.activate", "windows.focus_verify", "windows.backend_classification",
    "identity.process", "identity.sandbox", "a11y.bind_authoritative",
    "a11y.bind_verified_fallback", "session.lock_observe", "launcher.xdg",
    "launcher.activation_token", "service.systemd_user", "service.xdg_autostart",
    "integration.enable_programmatically", "tray.appindicator", "tray.status_notifier",
    "package.deb",
}
if not required_capabilities.issubset(capability_ids):
    raise SystemExit("capability manifest is missing mandatory IDs")
for item in capabilities:
    if item["status"] not in {"supported", "partial", "experimental", "unsupported"}:
        raise SystemExit(f"invalid capability status: {item['id']}")
    if item["quality"] not in {"authoritative", "verified_fallback", "unavailable"}:
        raise SystemExit(f"invalid capability quality: {item['id']}")
    if item["status"] == "supported" and (not item.get("evidence_test_id") or not item.get("tested_environments")):
        raise SystemExit(f"supported capability lacks evidence: {item['id']}")
    if item.get("evidence_test_id") not in registry_ids:
        raise SystemExit(f"capability references an unregistered evidence test: {item['id']}")

matrix_text = (root / "platforms/capability-matrix.md").read_text(encoding="utf-8")
matrix_ids = re.findall(r"^\| `([^`]+)` \| (?:supported|partial|experimental|unsupported) \|", matrix_text, re.M)
if set(matrix_ids) != set(capability_ids) or len(matrix_ids) != len(set(matrix_ids)):
    raise SystemExit("capability Markdown projection differs from normative TOML")

# ADR files are all accepted and carry their filename ID in front matter.
for number in range(1, 14):
    matches = list((root / "decisions").glob(f"adr-{number:04d}-*.md"))
    if len(matches) != 1:
        raise SystemExit(f"expected one ADR-{number:04d}")
    head = matches[0].read_text(encoding="utf-8")[:300]
    if f"id: ADR-{number:04d}" not in head or "status: accepted" not in head:
        raise SystemExit(f"invalid ADR front matter: {matches[0]}")
PY

# Public error tokens are SCREAMING_SNAKE_CASE on the wire; catch the common
# accidental serde default/snake-case regression in docs and source together.
grep -q 'rename_all = "SCREAMING_SNAKE_CASE"' crates/deskbot-protocol/src/lib.rs
if grep -REq '"code"[[:space:]]*:[[:space:]]*"[a-z_]+"' docs; then
  echo "documentation contains a lower-case public error token" >&2
  exit 1
fi

echo "Deskbot documentation contract checks passed"
