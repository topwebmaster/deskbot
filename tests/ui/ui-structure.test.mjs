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
