#!/usr/bin/env python3
"""Live GNOME extension epoch/reload probe; never touches user windows."""

# Test-ID: DB-GNOME-LIFECYCLE-001

import ast
import json
import subprocess
import time

UUID = "deskbot@deskbot"


def run(*argv, check=True):
    return subprocess.run(argv, check=check, text=True, capture_output=True)


def snapshot():
    result = run(
        "/usr/bin/gdbus", "call", "--session", "--dest", "dev.deskbot.Shell",
        "--object-path", "/dev/deskbot/Shell", "--method", "dev.deskbot.Shell1.GetSnapshot",
    )
    return json.loads(ast.literal_eval(result.stdout.strip())[0])


def owner_present():
    return run(
        "/usr/bin/gdbus", "call", "--session", "--dest", "org.freedesktop.DBus",
        "--object-path", "/org/freedesktop/DBus", "--method",
        "org.freedesktop.DBus.NameHasOwner", "dev.deskbot.Shell", check=False,
    ).stdout.strip() == "(true,)"


def wait_for(predicate, timeout=5.0):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return True
        time.sleep(0.05)
    return False


before = snapshot()
old_handle = before["windows"][0]["window_id"] if before["windows"] else None
run("/usr/bin/gnome-extensions", "disable", UUID)
if not wait_for(lambda: not owner_present()):
    raise RuntimeError("D-Bus owner survived extension disable")
run("/usr/bin/gnome-extensions", "enable", UUID)
if not wait_for(owner_present):
    raise RuntimeError("D-Bus owner did not return after enable")
after = snapshot()
if before["provider_epoch"] == after["provider_epoch"]:
    raise RuntimeError("provider epoch did not change across disable/enable")

stale_rejected = None
if old_handle:
    stale = run(
        "/usr/bin/gdbus", "call", "--session", "--dest", "dev.deskbot.Shell",
        "--object-path", "/dev/deskbot/Shell", "--method", "dev.deskbot.Shell1.Activate",
        old_handle, check=False,
    )
    stale_rejected = stale.returncode != 0 and "TargetUnavailable" in stale.stderr
    if not stale_rejected:
        raise RuntimeError("old epoch handle was not rejected")

transient_ids = [
    window["desktop_id"] for window in after["windows"]
    if isinstance(window.get("desktop_id"), str) and window["desktop_id"].startswith("window:")
]
print(json.dumps({
    "result": "PASS_EXTENSION_LIFECYCLE",
    "epoch_changed": True,
    "old_handle_rejected": stale_rejected,
    "window_count_before": len(before["windows"]),
    "window_count_after": len(after["windows"]),
    "loaded_source_filters_transient_desktop_ids": not transient_ids,
    "transient_desktop_ids_observed": transient_ids,
}, separators=(",", ":")))
