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

test("Debian metadata includes policy, legal and operator documentation", async () => {
  const control = await read("packaging/debian/control.in");
  const build = await read("packaging/build-deb.sh");
  assert.match(control, /^Maintainer: .+ <[^>]+@[^>]+>$/m);
  assert.match(control, /^Depends: libc6,/m);
  assert.match(build, /usr\/share\/doc\/deskbot\/copyright/);
  assert.match(build, /usr\/share\/doc\/deskbot\/changelog\.gz/);
  assert.match(build, /usr\/share\/man\/man1\/deskbot\.1\.gz/);
  assert.match(build, /DEBIAN\/md5sums/);
});

test("DB-PACK-001 package stages all declared entrypoints", async () => {
  const build = await read("packaging/build-deb.sh");
  for (const destination of [
    "/usr/bin/deskbot",
    "/usr/bin/deskbot-mcp",
    "/usr/libexec/deskbotd",
    "/usr/lib/systemd/user/deskbotd.service",
    "/usr/share/gnome-shell/extensions/deskbot@deskbot",
  ]) assert.match(build, new RegExp(destination.replaceAll("/", "\\/")));
});

test("systemd unit is opt-in and hardened without network sockets", async () => {
  const unit = await read("packaging/systemd/deskbotd.service");
  assert.match(unit, /RestrictAddressFamilies=AF_UNIX/);
  assert.match(unit, /NoNewPrivileges=yes/);
  assert.match(unit, /LockPersonality=yes/);
  assert.match(unit, /RestrictRealtime=yes/);
  assert.match(unit, /RestrictSUIDSGID=yes/);
  for (const incompatible of [
    "PrivateTmp",
    "ProtectControlGroups",
    "ProtectHostname",
    "ProtectKernelTunables",
  ]) assert.doesNotMatch(unit, new RegExp(`^${incompatible}=`, "m"));
  assert.doesNotMatch(unit, /WantedBy=default\.target/);
});
