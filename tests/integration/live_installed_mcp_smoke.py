#!/usr/bin/env python3
"""Installed-package smoke for catalog, launch, focus, wait and snapshot tools."""

import ast
import json
import os
import subprocess
import time
import uuid


class Mcp:
    def __init__(self):
        self.process = subprocess.Popen(
            ["/usr/bin/deskbot-mcp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        self.next_id = 1

    def rpc(self, method, params):
        request_id = self.next_id
        self.next_id += 1
        self.process.stdin.write(json.dumps({
            "jsonrpc": "2.0", "id": request_id, "method": method, "params": params,
        }) + "\n")
        self.process.stdin.flush()
        response = json.loads(self.process.stdout.readline())
        if response.get("id") != request_id or "error" in response:
            raise RuntimeError(f"MCP RPC failed: {response}")
        return response["result"]

    def call(self, name, arguments):
        result = self.rpc("tools/call", {"name": name, "arguments": arguments})
        envelope = result["structuredContent"]
        if not envelope.get("ok"):
            raise RuntimeError(f"{name}: {envelope.get('error')}")
        return envelope["data"]

    def close(self):
        if self.process.poll() is None:
            self.process.terminate()
            self.process.wait(timeout=2)


def raw_snapshot():
    output = subprocess.check_output([
        "gdbus", "call", "--session", "--dest", "dev.deskbot.Shell",
        "--object-path", "/dev/deskbot/Shell", "--method", "dev.deskbot.Shell1.GetSnapshot",
    ], text=True)
    return json.loads(ast.literal_eval(output.strip())[0])


def proc_exe(pid):
    try:
        return os.path.realpath(f"/proc/{pid}/exe")
    except OSError:
        return None


def main():
    existing = subprocess.run(
        ["pgrep", "-x", "gnome-calculator"], capture_output=True, text=True, check=False,
    ).stdout.split()
    if existing:
        raise RuntimeError("preflight refused: Calculator process already exists")
    mcp = Mcp()
    fixture_pid = None
    try:
        initialized = mcp.rpc("initialize", {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "deskbot-installed-smoke", "version": "0.1"},
        })
        tools = mcp.rpc("tools/list", {})["tools"]
        catalog = mcp.call("deskbot_list_applications", {})
        if catalog["scope"] != "installed_inventory" or not catalog["applications"]:
            raise RuntimeError("installed inventory consent is not effective")
        launched = mcp.call("deskbot_launch_app", {
            "alias": "calculator", "idempotency_key": str(uuid.uuid4()),
        })
        if not launched.get("accepted"):
            raise RuntimeError("launch was not accepted")
        window = None
        for _ in range(50):
            windows = mcp.call("deskbot_list_windows", {})["windows"]
            matches = [item for item in windows if item["application_alias"] == "calculator"]
            if len(matches) == 1:
                window = matches[0]
                break
            if len(matches) > 1:
                raise RuntimeError("ambiguous Calculator launch result")
            time.sleep(0.1)
        if window is None:
            raise RuntimeError("launched Calculator window did not appear")
        raw_matches = [
            item for item in raw_snapshot()["windows"]
            if item.get("title") == window.get("title") and item.get("pid")
        ]
        if len(raw_matches) != 1:
            raise RuntimeError("could not bind launched fixture to one raw PID")
        fixture_pid = int(raw_matches[0]["pid"])
        if proc_exe(fixture_pid) != "/usr/bin/gnome-calculator":
            raise RuntimeError("launched fixture executable changed")
        focused = mcp.call("deskbot_focus_app", {
            "window_id": window["window_id"], "idempotency_key": str(uuid.uuid4()),
        })
        waited = mcp.call("deskbot_wait", {
            "window_id": window["window_id"], "condition": {"focused": True}, "timeout_ms": 3000,
        })
        state = mcp.call("deskbot_get_state", {
            "window_id": window["window_id"], "max_depth": 8, "focused_branch": False,
        })
        print(json.dumps({
            "result": "PASS_INSTALLED_MCP_SMOKE",
            "protocol": initialized["protocolVersion"],
            "tool_count": len(tools),
            "catalog_count": len(catalog["applications"]),
            "catalog_scope": catalog["scope"],
            "launch": launched,
            "focused_window_id_matches": focused["window_id"] == window["window_id"],
            "wait_matched": waited["matched"],
            "snapshot_generation": state["generation"],
            "snapshot_complete": state["complete"],
        }, ensure_ascii=False))
    finally:
        mcp.close()
        if fixture_pid is not None and proc_exe(fixture_pid) == "/usr/bin/gnome-calculator":
            os.kill(fixture_pid, 15)
            for _ in range(30):
                if proc_exe(fixture_pid) is None:
                    break
                time.sleep(0.1)
            if proc_exe(fixture_pid) == "/usr/bin/gnome-calculator":
                os.kill(fixture_pid, 9)
        if fixture_pid is not None:
            print(json.dumps({"fixture_teardown": "exact_pid_terminated", "pid": fixture_pid}))


if __name__ == "__main__":
    main()
