import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const root = new URL("../../", import.meta.url);
const read = (path) => readFile(new URL(path, root), "utf8");

test("DB-UI-001 exposes the four required screens", async () => {
  const app = await read("ui/src/App.tsx");
  for (const screen of ["status", "permissions", "connections", "logs"]) {
    assert.match(app, new RegExp(`\\"${screen}\\"`));
  }
});

test("RU and EN copy cover each screen", async () => {
  const copy = await read("ui/src/i18n.ts");
  assert.match(copy, /ru:\s*\{/);
  assert.match(copy, /en:\s*\{/);
  for (const key of ["status", "permissions", "connections", "logs"]) {
    assert.equal((copy.match(new RegExp(`${key}:`, "g")) ?? []).length, 2);
  }
});

test("Tauri uses a restrictive local-only CSP", async () => {
  const config = JSON.parse(await read("src-tauri/tauri.conf.json"));
  const csp = config.app.security.csp;
  assert.match(csp, /default-src 'self'/);
  assert.match(csp, /object-src 'none'/);
  assert.match(csp, /frame-src 'none'/);
  assert.doesNotMatch(csp, /https:/);
  assert.equal(config.app.windows[0].devtools, false);
});

test("browser preview selects mock while Tauri uses typed invoke adapter", async () => {
  const boundary = await read("ui/src/control/index.ts");
  assert.match(boundary, /__TAURI_INTERNALS__/);
  assert.match(boundary, /MockControlClient/);
  assert.match(boundary, /TauriControlClient/);
});

test("status is an explicit five-component trust chain", async () => {
  const status = await read("ui/src/screens/StatusScreen.tsx");
  for (const component of ["daemon", "extension", "accessibility", "session", "mcp"]) {
    assert.match(status, new RegExp(`\\"${component}\\"`));
  }
  assert.match(status, /status-chain/);
  assert.match(status, /status\[key\]\.state/);
});

test("desktop, bundle and tray use a real Deskbot icon", async () => {
  const config = JSON.parse(await read("src-tauri/tauri.conf.json"));
  const desktop = await read("packaging/desktop/dev.deskbot.Desktop.desktop");
  const packaging = await read("packaging/build-deb.sh");
  const runtime = await read("src-tauri/src/main.rs");
  assert.deepEqual(config.bundle.icon, ["icons/icon.png"]);
  assert.match(desktop, /^Icon=dev\.deskbot\.Desktop$/m);
  assert.match(packaging, /hicolor\/512x512\/apps\/dev\.deskbot\.Desktop\.png/);
  assert.match(runtime, /default_window_icon\(\)/);
  assert.match(runtime, /tray\.icon\(icon\.clone\(\)\)/);
  assert.match(runtime, /on_tray_icon_event/);
  assert.match(runtime, /MouseButton::Left/);
});

test("settings lifecycle keeps one recoverable window", async () => {
  const runtime = await read("src-tauri/src/main.rs");
  assert.match(runtime, /deskbot-settings\.sock/);
  assert.match(runtime, /show_settings/);
  assert.match(runtime, /window\.unminimize\(\)/);
  assert.match(runtime, /TrayAvailability/);
  assert.match(runtime, /command == \*b"show\\n"/);
});

test("all control-panel commands use the versioned control socket helper", async () => {
  const runtime = await read("src-tauri/src/main.rs");
  assert.match(runtime, /async fn control_request/);
  assert.match(runtime, /async fn control_call<T>/);
  assert.match(runtime, /async fn control_command/);
  assert.match(runtime, /Plane::Control/);
  assert.match(runtime, /response\.request_id != request_id/);
  assert.match(runtime, /if !response\.result\.ok/);
  assert.match(runtime, /Deskbot service is not running: control socket is unavailable/);
  for (const method of [
    "status",
    "list_permissions",
    "save_permissions",
    "list_connections",
    "list_audit",
    "enable_integration",
  ]) {
    assert.match(runtime, new RegExp(`\\"${method}\\"`));
  }
  assert.doesNotMatch(runtime, /Control socket adapter is not linked/);
});

test("unavailable connections and audit do not render as truthful empty states", async () => {
  for (const screen of ["ConnectionsScreen.tsx", "LogsScreen.tsx"]) {
    const source = await read(`ui/src/screens/${screen}`);
    assert.match(source, /!error &&/);
    assert.match(source, /finally\(\(\) => setLoading\(false\)\)/);
  }
});

test("connection and audit values are text-only and preserve provenance labels", async () => {
  const connections = await read("ui/src/screens/ConnectionsScreen.tsx");
  const logs = await read("ui/src/screens/LogsScreen.tsx");
  const app = await read("ui/src/App.tsx");
  assert.match(connections, /connection\.executable/);
  assert.match(connections, /connection\.reportedClient/);
  assert.match(connections, /t\("unverified"\)/);
  assert.match(logs, /entry\.operation/);
  assert.match(logs, /entry\.outcome/);
  for (const source of [connections, logs, app]) {
    assert.doesNotMatch(source, /dangerouslySetInnerHTML/);
    assert.doesNotMatch(source, /innerHTML\s*=/);
  }
});

test("explicit enablement uses fixed bootstrap commands and refreshes status", async () => {
  const runtime = await read("src-tauri/src/main.rs");
  const status = await read("ui/src/screens/StatusScreen.tsx");
  assert.match(runtime, /const SYSTEMCTL: &str = "\/usr\/bin\/systemctl"/);
  assert.match(runtime, /const GNOME_EXTENSIONS: &str = "\/usr\/bin\/gnome-extensions"/);
  assert.match(runtime, /const GSETTINGS: &str = "\/usr\/bin\/gsettings"/);
  assert.match(runtime, /Command::new\(program\)/);
  assert.match(runtime, /\["--user", "enable", "--now", SERVICE\]/);
  assert.match(runtime, /\["enable", EXTENSION_UUID\]/);
  assert.match(runtime, /"toolkit-accessibility",\s*"true"/);
  assert.match(runtime, /spawn_blocking\(bootstrap_integration\)/);
  assert.doesNotMatch(runtime, /\/bin\/(ba|z|da)?sh/);
  assert.match(status, /setStatus\(await client\.status\(\)\)/);
  assert.match(status, /disabled=\{enabling\}/);
});

test("installed-application disclosure has a server-confirmed explicit toggle", async () => {
  const runtime = await read("src-tauri/src/main.rs");
  const types = await read("ui/src/control/types.ts");
  const adapter = await read("ui/src/control/tauri.ts");
  const permissions = await read("ui/src/screens/PermissionsScreen.tsx");
  for (const method of ["get_inventory_consent", "set_inventory_consent"]) {
    assert.match(runtime, new RegExp(`\\"${method}\\"`));
  }
  assert.match(types, /scope: "authorized_only" \| "installed_inventory"/);
  assert.match(adapter, /control_get_inventory_consent/);
  assert.match(adapter, /control_set_inventory_consent/);
  assert.match(permissions, /role="switch"/);
  assert.match(permissions, /aria-checked=\{inventoryConsent\?\.enabled \?\? false\}/);
  assert.match(permissions, /setInventoryConsent\(!inventoryConsent\.enabled\)/);
  assert.doesNotMatch(permissions, /setInventoryConsent\(\{.*enabled:/s);
  assert.match(runtime, /inconsistent inventory-consent state/);
});

test("installed-application discovery parses deb, snap, flatpak, appimage, and wine applications", async () => {
  const runtime = await read("src-tauri/src/main.rs");
  const types = await read("ui/src/control/types.ts");
  const permissions = await read("ui/src/screens/PermissionsScreen.tsx");
  assert.match(runtime, /control_list_installed_applications/);
  assert.match(runtime, /\/usr\/share\/applications/);
  assert.match(runtime, /\/var\/lib\/snapd\/desktop\/applications/);
  assert.match(runtime, /\/var\/lib\/flatpak\/exports\/share\/applications/);
  assert.match(runtime, /\.AppImage/);
  assert.match(runtime, /wine/);
  assert.match(types, /listInstalledApps/);
  assert.match(permissions, /installed-apps-section/);
  assert.match(permissions, /addAppToRules/);
});
