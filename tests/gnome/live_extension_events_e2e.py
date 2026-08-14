#!/usr/bin/env python3
"""Tracked X11 fixture for GNOME inventory/revision/event/focus behavior."""

# Test-ID: DB-GNOME-001

import ast
import ctypes
import ctypes.util
import json
import os
import subprocess
import time
import uuid


def run(*argv, check=True):
    return subprocess.run(argv, check=check, text=True, capture_output=True)


def snapshot():
    result = run(
        "/usr/bin/gdbus", "call", "--session", "--dest", "dev.deskbot.Shell",
        "--object-path", "/dev/deskbot/Shell", "--method", "dev.deskbot.Shell1.GetSnapshot",
    )
    return json.loads(ast.literal_eval(result.stdout.strip())[0])


def proc_starttime(pid):
    try:
        return open(f"/proc/{pid}/stat", encoding="utf-8").read().split()[21]
    except (FileNotFoundError, IndexError, PermissionError):
        return None


def x11_minimize(exact_title):
    windows = run("/usr/bin/wmctrl", "-lp").stdout.splitlines()
    matches = []
    for line in windows:
        columns = line.split(None, 4)
        if len(columns) == 5 and columns[4] == exact_title:
            matches.append(int(columns[0], 16))
    if len(matches) != 1:
        raise RuntimeError(f"expected one exact X11 fixture window, got {len(matches)}")
    x11 = ctypes.CDLL(ctypes.util.find_library("X11"))
    x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
    x11.XOpenDisplay.restype = ctypes.c_void_p
    x11.XDefaultScreen.argtypes = [ctypes.c_void_p]
    x11.XDefaultScreen.restype = ctypes.c_int
    x11.XIconifyWindow.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int]
    x11.XIconifyWindow.restype = ctypes.c_int
    x11.XFlush.argtypes = [ctypes.c_void_p]
    x11.XCloseDisplay.argtypes = [ctypes.c_void_p]
    display = x11.XOpenDisplay(None)
    if not display:
        raise RuntimeError("XOpenDisplay failed")
    try:
        screen = x11.XDefaultScreen(display)
        if x11.XIconifyWindow(display, ctypes.c_ulong(matches[0]), screen) == 0:
            raise RuntimeError("XIconifyWindow was rejected")
        x11.XFlush(display)
    finally:
        x11.XCloseDisplay(display)


def wait_window(predicate, timeout=5.0):
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        current = snapshot()
        matches = [window for window in current["windows"] if predicate(window)]
        if len(matches) == 1:
            return current, matches[0]
        last = (current, matches)
        time.sleep(0.05)
    diagnostic = [] if last is None else [
        {
            "title": window.get("title"),
            "minimized": window.get("minimized"),
            "focused": window.get("focused"),
            "workspace": window.get("workspace"),
        }
        for window in last[0]["windows"]
        if "Deskbot GNOME fixture" in (window.get("title") or "")
    ]
    raise RuntimeError(
        f"window condition not reached; last match count={len(last[1]) if last else 0}; "
        f"fixture diagnostic={diagnostic}"
    )


initial = snapshot()
title = "Deskbot GNOME fixture " + str(uuid.uuid4())
changed_title = title + " changed"
monitor = subprocess.Popen(
    [
        "/usr/bin/gdbus", "monitor", "--session", "--dest", "dev.deskbot.Shell",
        "--object-path", "/dev/deskbot/Shell",
    ],
    stdout=subprocess.PIPE,
    stderr=subprocess.PIPE,
    text=True,
)
fixture = subprocess.Popen(
    ["/usr/bin/xmessage", "-title", title, "Deskbot GNOME event fixture"],
    stdout=subprocess.DEVNULL,
    stderr=subprocess.DEVNULL,
)
tracked_start = proc_starttime(fixture.pid)
if tracked_start is None or os.path.realpath(f"/proc/{fixture.pid}/exe") != "/usr/bin/xmessage":
    raise RuntimeError("could not establish exact xmessage fixture identity")

revisions = [initial["revision"]]
try:
    created_set, window = wait_window(lambda candidate: candidate.get("title") == title)
    revisions.append(created_set["revision"])
    if window["backend"] != "xwayland":
        raise RuntimeError(f"fixture classified as {window['backend']}, not xwayland")

    activated = run(
        "/usr/bin/gdbus", "call", "--session", "--dest", "dev.deskbot.Shell",
        "--object-path", "/dev/deskbot/Shell", "--method", "dev.deskbot.Shell1.Activate",
        window["window_id"],
    )
    if activated.stdout.strip() != "(true,)":
        raise RuntimeError("Activate did not confirm focus")
    focused_set, _ = wait_window(
        lambda candidate: candidate.get("title") == title and candidate.get("focused") is True
    )
    revisions.append(focused_set["revision"])

    x11_minimize(title)
    minimized_set, _ = wait_window(
        lambda candidate: candidate.get("title") == title and candidate.get("minimized") is True
    )
    revisions.append(minimized_set["revision"])

    run("/usr/bin/wmctrl", "-F", "-r", title, "-T", changed_title)
    changed_set, changed_window = wait_window(lambda candidate: candidate.get("title") == changed_title)
    revisions.append(changed_set["revision"])

    original_workspace = changed_window.get("workspace")
    workspace_verified = False
    if isinstance(original_workspace, int):
        alternate_workspace = original_workspace + 1
        moved = run(
            "/usr/bin/wmctrl", "-F", "-r", changed_title, "-t", str(alternate_workspace),
            check=False,
        )
        if moved.returncode == 0:
            try:
                moved_set, _ = wait_window(
                    lambda candidate: candidate.get("title") == changed_title
                    and candidate.get("workspace") == alternate_workspace,
                    timeout=2.0,
                )
                revisions.append(moved_set["revision"])
                workspace_verified = True
                run(
                    "/usr/bin/wmctrl", "-F", "-r", changed_title, "-t", str(original_workspace),
                    check=False,
                )
            except RuntimeError:
                workspace_verified = False
finally:
    if fixture.poll() is None:
        same = (
            proc_starttime(fixture.pid) == tracked_start
            and os.path.realpath(f"/proc/{fixture.pid}/exe") == "/usr/bin/xmessage"
        )
        if same:
            fixture.terminate()
            try:
                fixture.wait(timeout=3)
            except subprocess.TimeoutExpired:
                if (
                    proc_starttime(fixture.pid) == tracked_start
                    and os.path.realpath(f"/proc/{fixture.pid}/exe") == "/usr/bin/xmessage"
                ):
                    fixture.kill()
                fixture.wait(timeout=2)
    deadline = time.monotonic() + 5
    removed_set = None
    while time.monotonic() < deadline:
        candidate = snapshot()
        if not any(window.get("title") in {title, changed_title} for window in candidate["windows"]):
            removed_set = candidate
            revisions.append(candidate["revision"])
            break
        time.sleep(0.05)
    monitor.terminate()
    try:
        monitor_output, monitor_error = monitor.communicate(timeout=2)
    except subprocess.TimeoutExpired:
        monitor.kill()
        monitor_output, monitor_error = monitor.communicate(timeout=2)

if removed_set is None:
    raise RuntimeError("fixture was not removed from inventory")
if any(later < earlier for earlier, later in zip(revisions, revisions[1:])):
    raise RuntimeError(f"revisions regressed: {revisions}")
if len(set(revisions)) < 4:
    raise RuntimeError(f"expected revision advances across lifecycle: {revisions}")

signal_counts = {
    name: monitor_output.count(f".{name}")
    for name in ("WindowAdded", "WindowChanged", "WindowRemoved", "FocusChanged")
}
for required in ("WindowAdded", "WindowChanged", "WindowRemoved", "FocusChanged"):
    if signal_counts[required] < 1:
        raise RuntimeError(f"required signal not observed: {required}; stderr={monitor_error[:300]}")

print(json.dumps({
    "result": "PASS_EXTENSION_EVENT_LIFECYCLE",
    "backend": "xwayland",
    "focus_verified": True,
    "minimize_verified": True,
    "title_change_verified": True,
    "workspace_change_verified": workspace_verified,
    "remove_verified": True,
    "revisions_monotonic": True,
    "signal_counts": signal_counts,
    "fixture_teardown": "exact_pid_terminated",
}, separators=(",", ":")))
