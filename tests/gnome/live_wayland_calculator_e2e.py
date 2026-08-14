#!/usr/bin/env python3
"""Native Wayland Calculator semantic MCP E2E.

Test-ID: DB-BIND-001 (verified PID/title fallback, native Wayland fixture)
"""

import os
from pathlib import Path
import runpy


os.environ["DESKBOT_CALCULATOR_BACKEND"] = "wayland"
runpy.run_path(
    Path(__file__).with_name("live_xwayland_calculator_e2e.py"),
    run_name="__main__",
)
