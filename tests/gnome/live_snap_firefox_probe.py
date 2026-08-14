#!/usr/bin/env python3
"""Read-only Snap Firefox window/AT-SPI feasibility probe with exact teardown."""

# Test-ID: DB-SNAP-001

import ast
import json
import os
import shlex
import shutil
import signal
import subprocess
import tempfile
import time


def run(argv, check=True, timeout=5):
    return subprocess.run(argv, check=check, text=True, capture_output=True, timeout=timeout)


def proc_starttime(pid):
    try:
        return open(f"/proc/{pid}/stat", encoding="utf-8").read().split()[21]
    except (FileNotFoundError, IndexError, PermissionError):
        return None


def snapshot():
    result = run([
        "/usr/bin/gdbus", "call", "--session", "--dest", "dev.deskbot.Shell",
        "--object-path", "/dev/deskbot/Shell", "--method", "dev.deskbot.Shell1.GetSnapshot",
    ])
    return json.loads(ast.literal_eval(result.stdout.strip())[0])


def atspi_address():
    result = run([
        "/usr/bin/gdbus", "call", "--session", "--dest", "org.a11y.Bus",
        "--object-path", "/org/a11y/bus", "--method", "org.a11y.Bus.GetAddress",
    ])
    return ast.literal_eval(result.stdout.strip())[0]


def busctl(address, *args, check=True):
    return run(["/usr/bin/busctl", f"--address={address}", *args], check=check)


def parse_refs(output):
    tokens = shlex.split(output)
    if len(tokens) < 2 or tokens[0] != "a(so)":
        raise RuntimeError(f"unexpected AT-SPI refs: {output[:160]}")
    count = int(tokens[1])
    refs = [(tokens[2 + index * 2], tokens[3 + index * 2]) for index in range(count)]
    return refs


def connection_pid(address, bus_name):
    result = busctl(
        address, "call", "org.freedesktop.DBus", "/org/freedesktop/DBus",
        "org.freedesktop.DBus", "GetConnectionUnixProcessID", "s", bus_name,
        check=False,
    )
    if result.returncode != 0:
        return None
    tokens = shlex.split(result.stdout)
    return int(tokens[1]) if len(tokens) == 2 and tokens[0] == "u" else None


def accessible_property(address, bus, path, prop):
    result = busctl(address, "get-property", bus, path, "org.a11y.atspi.Accessible", prop, check=False)
    if result.returncode != 0:
        return None, result.stderr.strip()[:240]
    tokens = shlex.split(result.stdout)
    return (tokens[1] if len(tokens) >= 2 else None), None


existing = []
for entry in os.listdir("/proc"):
    if not entry.isdigit():
        continue
    try:
        cmdline = open(f"/proc/{entry}/cmdline", "rb").read().replace(b"\0", b" ").decode(errors="replace")
    except (FileNotFoundError, PermissionError):
        continue
    if "/firefox" in cmdline or cmdline.startswith("firefox "):
        existing.append((int(entry), cmdline[:160]))
if existing:
    raise RuntimeError(f"preflight refused: existing Firefox processes: {existing}")

snap_common = os.path.expanduser("~/snap/firefox/common")
os.makedirs(snap_common, mode=0o700, exist_ok=True)
profile = tempfile.mkdtemp(prefix="deskbot-snap-firefox-", dir=snap_common)
process = None
tracked_start = None
try:
    process = subprocess.Popen(
        ["/usr/bin/snap", "run", "firefox", "--no-remote", "--new-instance", "--profile", profile, "about:blank"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
        start_new_session=True,
    )
    tracked_start = proc_starttime(process.pid)
    if tracked_start is None or os.getpgid(process.pid) != process.pid:
        raise RuntimeError("could not establish isolated Firefox process group")

    firefox_windows = []
    for _ in range(200):
        if process.poll() is not None:
            raise RuntimeError("Snap Firefox exited: " + (process.stderr.read()[:1000] if process.stderr else ""))
        current = snapshot()
        firefox_windows = [
            window for window in current["windows"]
            if window.get("pid") == process.pid
            or window.get("sandboxed_app_id") == "firefox"
            or "firefox" in (window.get("desktop_id") or "").lower()
            or "firefox" in (window.get("wm_class") or "").lower()
        ]
        if firefox_windows:
            break
        time.sleep(0.1)
    if len(firefox_windows) != 1:
        raise RuntimeError(f"expected one Firefox window, got {len(firefox_windows)}")
    window = firefox_windows[0]

    address = atspi_address()
    roots = busctl(
        address, "call", "org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root",
        "org.a11y.atspi.Accessible", "GetChildren",
    )
    applications = parse_refs(roots.stdout)
    same_pid_apps = []
    unknown_pid_apps = 0
    candidates = []
    failures = []
    for bus, app_path in applications:
        pid = connection_pid(address, bus)
        if pid is None:
            unknown_pid_apps += 1
            continue
        if pid != window.get("pid"):
            continue
        same_pid_apps.append({"pid": pid, "bus": "<runtime-redacted>"})
        children = busctl(
            address, "call", bus, app_path, "org.a11y.atspi.Accessible", "GetChildren",
            check=False,
        )
        if children.returncode != 0:
            failures.append({"stage": "application_get_children", "error": children.stderr.strip()[:240]})
            continue
        for top_bus, top_path in parse_refs(children.stdout):
            name, name_error = accessible_property(address, top_bus, top_path, "Name")
            role_result = busctl(
                address, "call", top_bus, top_path, "org.a11y.atspi.Accessible", "GetRoleName",
                check=False,
            )
            role_tokens = shlex.split(role_result.stdout) if role_result.returncode == 0 else []
            role = role_tokens[1] if len(role_tokens) >= 2 else None
            candidates.append({
                "pid_matches": True,
                "title": name,
                "title_matches": isinstance(name, str) and name.strip().casefold() == (window.get("title") or "").strip().casefold(),
                "role": role,
                "name_error": name_error,
            })

    exact = [candidate for candidate in candidates if candidate["title_matches"]]
    hints = bool(window.get("a11y_dbus_name") and window.get("a11y_object_path"))
    if hints:
        result = "authoritative_hint_pair_observed_requires_exact_ref_validation"
    elif len(exact) == 1 and not failures:
        result = "verified_fallback_feasible"
    elif len(exact) > 1:
        result = "ambiguous_accessibility"
    elif failures:
        result = "unsupported_accessibility_application_denied_or_unavailable"
    else:
        result = "unsupported_accessibility_no_unique_exact_top_level"

    print(json.dumps({
        "result": "PASS_SNAP_FIREFOX_READ_ONLY_PROBE",
        "support_result": result,
        "window": {
            "backend": window.get("backend"),
            "pid_matches_tracked": window.get("pid") == process.pid,
            "title": window.get("title"),
            "desktop_id": window.get("desktop_id"),
            "wm_class": window.get("wm_class"),
            "sandboxed_app_id": window.get("sandboxed_app_id"),
            "complete_a11y_hint_pair": hints,
        },
        "same_pid_application_roots": len(same_pid_apps),
        "unknown_pid_application_roots": unknown_pid_apps,
        "top_level_candidates": candidates,
        "failures": failures,
        "semantic_action_attempted": False,
    }, ensure_ascii=False, separators=(",", ":")))
finally:
    if process is not None and process.poll() is None:
        if proc_starttime(process.pid) == tracked_start:
            cgroup_lines = open(f"/proc/{process.pid}/cgroup", encoding="utf-8").read().splitlines()
            scope = None
            for line in cgroup_lines:
                candidate = os.path.basename(line.rsplit(":", 1)[-1])
                if candidate.startswith("snap.firefox.firefox-") and candidate.endswith(".scope"):
                    scope = candidate
                    break
            if scope:
                stopped = run(["/usr/bin/systemctl", "--user", "stop", scope], check=False, timeout=12)
                if stopped.returncode != 0:
                    raise RuntimeError("failed to stop exact Firefox transient scope: " + stopped.stderr[:300])
                print(json.dumps({"fixture_teardown": "exact_transient_scope_stopped", "scope": scope}))
            else:
                process.terminate()
                process.wait(timeout=8)
                print(json.dumps({"fixture_teardown": "exact_pid_terminated", "pid": process.pid}))
        else:
            print(json.dumps({"fixture_teardown": "identity_changed_not_touched", "pid": process.pid}))
    shutil.rmtree(profile, ignore_errors=True)
