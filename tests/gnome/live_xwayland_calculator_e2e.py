#!/usr/bin/env python3
# Test-ID: DB-XWAYLAND-001
# Test-ID: DB-BIND-001 (verified PID/title fallback, XWayland fixture)
import json
import os
import subprocess
import sys
import time
import uuid


def proc_starttime(pid):
    try:
        return open(f"/proc/{pid}/stat", encoding="utf-8").read().split()[21]
    except (FileNotFoundError, IndexError, PermissionError):
        return None


def proc_exe(pid):
    try:
        return os.path.realpath(f"/proc/{pid}/exe")
    except OSError:
        return None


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
        request = {"jsonrpc": "2.0", "id": request_id, "method": method, "params": params}
        self.process.stdin.write(json.dumps(request, separators=(",", ":")) + "\n")
        self.process.stdin.flush()
        line = self.process.stdout.readline()
        if not line:
            raise RuntimeError("deskbot-mcp closed stdout: " + self.process.stderr.read()[:1000])
        response = json.loads(line)
        if response.get("id") != request_id:
            raise RuntimeError(f"MCP response id mismatch: {response.get('id')} != {request_id}")
        if "error" in response:
            raise RuntimeError(f"MCP JSON-RPC error: {response['error']}")
        return response["result"]

    def call(self, name, arguments):
        result = self.rpc("tools/call", {"name": name, "arguments": arguments})
        envelope = result.get("structuredContent")
        if not isinstance(envelope, dict):
            envelope = json.loads(result["content"][0]["text"])
        return envelope

    def close(self):
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=2)
            except subprocess.TimeoutExpired:
                self.process.kill()


def walk(nodes, path=()):
    for index, node in enumerate(nodes):
        node_path = path + (index,)
        yield node_path, node
        yield from walk(node.get("children", []), node_path)


def public_tree_summary(state):
    summary = []
    for path, node in walk(state.get("nodes", [])):
        actions = [a.get("operation") for a in node.get("actions", [])]
        if actions or node.get("value") is not None or node.get("name") in {"0", "7"}:
            summary.append({
                "path": ".".join(map(str, path)),
                "role": node.get("role"),
                "name": node.get("name"),
                "value": None if node.get("protected") else node.get("value"),
                "protected": bool(node.get("protected")),
                "actions": actions,
            })
    return summary


def observable_map(state):
    result = {}
    for path, node in walk(state.get("nodes", [])):
        if node.get("protected"):
            continue
        result[path] = (node.get("role"), node.get("name"), node.get("value"))
    return result


def require_ok(envelope, label):
    if not envelope.get("ok"):
        error = envelope.get("error", {})
        raise RuntimeError(f"{label}: {error.get('code')} - {error.get('message')}")
    return envelope.get("data")


def main():
    requested_backend = os.environ.get("DESKBOT_CALCULATOR_BACKEND", "xwayland")
    if requested_backend not in {"wayland", "xwayland"}:
        raise RuntimeError(f"invalid DESKBOT_CALCULATOR_BACKEND={requested_backend!r}")
    mcp = Mcp()
    calculator = None
    tracked_start = None
    try:
        initialized = mcp.rpc("initialize", {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "deskbot-live-e2e", "version": "0.1"},
        })
        tools = mcp.rpc("tools/list", {})
        print(json.dumps({
            "mcp_version": initialized.get("protocolVersion"),
            "tools": [tool.get("name") for tool in tools.get("tools", [])],
        }, ensure_ascii=False))

        before_windows = require_ok(mcp.call("deskbot_list_windows", {}), "preflight list_windows")
        if before_windows.get("windows"):
            raise RuntimeError("preflight refused: an authorized Calculator window already exists")

        env = os.environ.copy()
        if requested_backend == "xwayland":
            env["GDK_BACKEND"] = "x11"
        else:
            env.pop("GDK_BACKEND", None)
        calculator = subprocess.Popen(
            ["/usr/bin/gnome-calculator"],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        tracked_start = proc_starttime(calculator.pid)
        if proc_exe(calculator.pid) != "/usr/bin/gnome-calculator" or tracked_start is None:
            raise RuntimeError("could not establish exact Calculator process identity")
        print(json.dumps({"fixture_pid": calculator.pid, "fixture_starttime": tracked_start}))

        window = None
        for _ in range(30):
            listed = require_ok(mcp.call("deskbot_list_windows", {}), "list_windows")
            candidates = [w for w in listed.get("windows", []) if w.get("application_alias") == "calculator"]
            if len(candidates) > 1:
                raise RuntimeError("ambiguous Calculator windows")
            if len(candidates) == 1:
                window = candidates[0]
                break
            time.sleep(0.1)
        if window is None:
            raise RuntimeError("Calculator window did not become authorized within 3 seconds")
        if window.get("backend") != requested_backend:
            raise RuntimeError(
                f"expected {requested_backend} backend, got {window.get('backend')}"
            )
        print(json.dumps({
            "window": {
                "alias": window.get("application_alias"),
                "backend": window.get("backend"),
                "focused": window.get("focused"),
                "title": window.get("title"),
            }
        }, ensure_ascii=False))

        state1 = None
        last_state_error = None
        for _ in range(30):
            state_envelope = mcp.call("deskbot_get_state", {
                "window_id": window["window_id"], "max_depth": 20, "focused_branch": False,
            })
            if state_envelope.get("ok"):
                state1 = state_envelope.get("data")
                break
            last_state_error = state_envelope.get("error") or {}
            if not last_state_error.get("retryable"):
                break
            time.sleep(max(0.1, (last_state_error.get("retry_after_ms") or 0) / 1000))
        if state1 is None:
            raise RuntimeError(
                "get_state before: "
                + f"{(last_state_error or {}).get('code')} - {(last_state_error or {}).get('message')}"
            )
        print(json.dumps({
            "snapshot_before": {
                "generation": state1.get("generation"),
                "complete": state1.get("complete"),
                "truncated": state1.get("truncated"),
                "semantic_nodes": public_tree_summary(state1),
            }
        }, ensure_ascii=False))
        if not state1.get("complete") or state1.get("truncated"):
            raise RuntimeError("snapshot is incomplete/truncated; refusing action")

        matches = []
        for path, node in walk(state1.get("nodes", [])):
            if node.get("name") != "7":
                continue
            invoke = [a for a in node.get("actions", []) if a.get("operation") == "invoke"]
            if len(invoke) == 1:
                matches.append((path, node, invoke[0]))
        if len(matches) != 1:
            raise RuntimeError(f"expected exactly one accessible 7 invoke action, got {len(matches)}")
        button_path, _button, action = matches[0]
        before_observable = observable_map(state1)

        action_key = str(uuid.uuid4())
        acted = require_ok(mcp.call("deskbot_interact", {
            "window_id": state1["window_id"],
            "generation": state1["generation"],
            "ref": action["ref"],
            "operation": {"type": "invoke"},
            "idempotency_key": action_key,
        }), "interact invoke 7")
        print(json.dumps({"interaction": {"confirmed": True, "operation_id": acted.get("operation_id")}}))

        state2 = None
        changes = []
        for _ in range(20):
            candidate_state = require_ok(mcp.call("deskbot_get_state", {
                "window_id": window["window_id"], "max_depth": 20, "focused_branch": False,
            }), "get_state after")
            after_observable = observable_map(candidate_state)
            candidate_changes = []
            for path in sorted(set(before_observable) & set(after_observable)):
                before = before_observable[path]
                after = after_observable[path]
                if before != after and path != button_path:
                    candidate_changes.append({
                        "path": ".".join(map(str, path)),
                        "before": before,
                        "after": after,
                    })
            if any("7" in str(change["after"][1:]) for change in candidate_changes):
                state2 = candidate_state
                changes = candidate_changes
                break
            time.sleep(0.1)
        if state2 is None:
            raise RuntimeError("no non-button accessible result changed to contain 7")
        if state2.get("generation", 0) <= state1.get("generation", 0):
            raise RuntimeError("snapshot generation did not increase after interaction")
        print(json.dumps({
            "snapshot_after": {
                "generation": state2.get("generation"),
                "complete": state2.get("complete"),
                "truncated": state2.get("truncated"),
                "observed_non_button_changes": changes,
            }
        }, ensure_ascii=False))

        stale = mcp.call("deskbot_interact", {
            "window_id": state1["window_id"],
            "generation": state1["generation"],
            "ref": action["ref"],
            "operation": {"type": "invoke"},
            "idempotency_key": str(uuid.uuid4()),
        })
        stale_code = (stale.get("error") or {}).get("code")
        if stale.get("ok") or stale_code != "STALE_SNAPSHOT":
            raise RuntimeError(f"old action ref was not rejected as STALE_SNAPSHOT: {stale_code}")

        state3 = require_ok(mcp.call("deskbot_get_state", {
            "window_id": window["window_id"], "max_depth": 20, "focused_branch": False,
        }), "get_state after stale negative")
        post_stale = observable_map(state3)
        if not any("7" in str(value[1:]) for value in post_stale.values()):
            raise RuntimeError("Calculator result no longer exposes 7 after stale negative")
        if any("77" in str(value[1:]) for value in post_stale.values()):
            raise RuntimeError("stale negative unexpectedly repeated the action")
        print(json.dumps({
            "stale_negative": {
                "error_code": "STALE_SNAPSHOT",
                "no_second_effect": True,
                "generation_after": state3.get("generation"),
            }
        }))
        result = (
            "PASS_XWAYLAND_REAL_SEMANTIC_ACTION"
            if requested_backend == "xwayland"
            else "PASS_WAYLAND_REAL_SEMANTIC_ACTION"
        )
        print(json.dumps({"result": result}))
    finally:
        mcp.close()
        if calculator is not None and calculator.poll() is None:
            same = proc_exe(calculator.pid) == "/usr/bin/gnome-calculator" and proc_starttime(calculator.pid) == tracked_start
            if same:
                calculator.terminate()
                try:
                    calculator.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    calculator.kill()
                    calculator.wait(timeout=2)
                print(json.dumps({"fixture_teardown": "exact_pid_terminated", "pid": calculator.pid}))
            else:
                print(json.dumps({"fixture_teardown": "identity_changed_not_touched", "pid": calculator.pid}))


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(json.dumps({"result": "FAIL", "error": str(error)}, ensure_ascii=False), file=sys.stderr)
        raise
