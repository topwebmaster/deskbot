import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const root = new URL("../../", import.meta.url);
const read = (path) => readFile(new URL(path, root), "utf8");

test("DB-PACK-002 maintainer scripts never enable user integration", async () => {
  const scripts = await Promise.all([
    read("packaging/debian/postinst"),
    read("packaging/debian/prerm"),
    read("packaging/debian/postrm"),
  ]);
  const forbidden = [/systemctl\s+--user/i, /gnome-extensions\s+enable/i, /gsettings\s+set/i, /dbus-send/i];
  for (const script of scripts) {
    for (const pattern of forbidden) assert.doesNotMatch(script, pattern);
  }
});

test("DB-PACK-001 package stages all declared entrypoints", async () => {
  const build = await read("packaging/build-deb.sh");
  for (const destination of [
    "/usr/bin/deskbot",
    "/usr/bin/deskbot-mcp",
    "/usr/libexec/deskbotd",
    "/usr/lib/systemd/user/deskbotd.service",
    "/usr/lib/systemd/user/deskbot-identity.service",
    "/usr/share/gnome-shell/extensions/deskbot@deskbot",
  ]) assert.match(build, new RegExp(destination.replaceAll("/", "\\/")));
});

test("systemd unit is opt-in and hardened without network sockets", async () => {
  const unit = await read("packaging/systemd/deskbotd.service");
  assert.match(unit, /RestrictAddressFamilies=AF_UNIX/);
  assert.match(unit, /NoNewPrivileges=yes/);
  assert.doesNotMatch(unit, /WantedBy=default\.target/);
});

test("identity helper is explicit, read-only mode with a self-owned Unix socket", async () => {
  const unit = await read("packaging/systemd/deskbot-identity.service");
  assert.match(unit, /^PartOf=graphical-session\.target$/m);
  assert.match(unit, /^After=graphical-session\.target$/m);
  assert.match(unit, /^ExecStart=\/usr\/libexec\/deskbotd identity-helper$/m);
  assert.match(unit, /^WantedBy=graphical-session\.target$/m);
  assert.match(unit, /^UMask=0077$/m);
  assert.match(unit, /^NoNewPrivileges=yes$/m);
  assert.match(unit, /^RestrictAddressFamilies=AF_UNIX$/m);
  assert.match(unit, /^LockPersonality=yes$/m);
  assert.match(unit, /^RestrictRealtime=yes$/m);
  assert.match(unit, /^RestrictSUIDSGID=yes$/m);

  for (const mountNamespaceDirective of [
    "PrivateTmp",
    "ProtectControlGroups",
    "ProtectHostname",
    "ProtectKernelTunables",
  ]) assert.doesNotMatch(unit, new RegExp(`^${mountNamespaceDirective}=`, "m"));

  assert.doesNotMatch(unit, /ListenStream=/);
  assert.doesNotMatch(unit, /Socket=/);
  assert.doesNotMatch(unit, /WantedBy=default\.target/);
  await assert.rejects(read("packaging/systemd/deskbot-identity.socket"));
});
