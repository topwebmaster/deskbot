---
title: Porting the Deskbot panel and delivery layer
status: implementation guide
version: 0.1.0
---

# Platform UI and delivery porting guide

The UI should survive a platform port unchanged wherever the generic control
contract can express the platform state. Platform facts belong in adapter data,
not in screen branching.

## Portable pieces

- React screens, localization, loading/error/empty state conventions;
- `ControlClient` and its permission, connection, log, and health domain types;
- strict local-content CSP and minimal Tauri command surface;
- explicit-consent onboarding state machine;
- separation between observed peer identity and self-reported metadata;
- hide-to-tray lifecycle and daemon-independent panel exit;
- mock adapter used for deterministic browser tests.

## Replaceable pieces

| Capability | Ubuntu/GNOME implementation | New-platform responsibility |
|---|---|---|
| Desktop application shell | Tauri WebKitGTK | Validate Tauri runtime and native dependencies |
| Service lifecycle | systemd user unit | Implement an opt-in per-user service mechanism |
| Window integration enablement | GNOME extension and accessibility setting | Expose explicit, reversible platform steps |
| Installed-app identity | desktop ID/GIO | Supply an immutable launcher identity contract |
| Package lifecycle | Debian maintainer scripts | Preserve the no-silent-enablement invariant |
| Installed evidence | Ubuntu 26.04 GNOME Wayland VM | Define a clean native platform acceptance host |

## Port checklist

1. Keep the six Tauri-facing control operations or version the interface.
2. Add platform capability/status values without exposing native handles.
3. Map enablement to the common enum: enabled, already enabled, requires
   logout, requires restart, or manual steps required.
4. Prove that package/install hooks never enable monitoring or accessibility.
5. Prove panel exit does not stop the backend service.
6. Re-run malicious-content, protected-data, CSP, and IPC authority tests.
7. Record source, package, installed, and live behavior evidence separately.
8. Document unsupported states; do not emulate missing semantic control with
   keyboard, pointer, coordinates, screenshots, or OCR.

Platform-specific UI is justified only when a user must take a genuinely
different native action. Such a component belongs behind a typed capability,
not behind runtime string matching in a shared screen.

