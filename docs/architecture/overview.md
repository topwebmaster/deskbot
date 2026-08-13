---
title: Architecture overview
status: normative
version: 0.1.0
---

# Architecture overview

```mermaid
flowchart TD
  L["LLM / MCP client"] -->|"newline-delimited JSON-RPC on stdio"| M["deskbot-mcp"]
  M -->|"agent IPC v1, same UID"| D["deskbotd orchestration"]
  U["Tauri control panel"] -->|"control IPC v1, same UID"| D
  D --> C["policy, epochs, audit"]
  D --> P["DesktopPlatform SPI"]
  P --> G["GNOME adapter + Shell extension"]
  D --> B["WindowA11yBinder"]
  B --> A["Linux AT-SPI workers"]
  D --> X["GIO desktop-entry launcher"]
```

The daemon is the sole orchestrator. The GNOME extension cannot authorize model
access. AT-SPI cannot select a window. The UI cannot access Mutter, AT-SPI, or
arbitrary files. MCP never receives adapter-native handles or blocked metadata.

