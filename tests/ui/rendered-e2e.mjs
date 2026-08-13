import assert from "node:assert/strict";
import { chromium } from "/home/ram/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright/index.mjs";

const browser = await chromium.launch({ headless: true, executablePath: "/usr/bin/google-chrome" });
try {
  for (const viewport of [
    { name: "desktop", width: 1280, height: 800 },
    { name: "tablet", width: 820, height: 1180 },
    { name: "phone", width: 390, height: 844 },
  ]) {
    const page = await browser.newPage({ viewport });
    const errors = [];
    page.on("console", (message) => {
      if (message.type() === "error") errors.push(message.text());
    });
    await page.goto("http://127.0.0.1:4173", { waitUntil: "networkidle" });
    await page.getByText("Deskbot", { exact: true }).waitFor();
    for (const label of ["Статус", "Разрешения", "Коннекты", "Логи"]) {
      await page.getByRole("button", { name: label }).click();
    }
    await page.getByRole("combobox").selectOption("en");
    await page.getByRole("button", { name: "Status" }).click();
    const overflow = await page.evaluate(() => ({
      width: document.documentElement.scrollWidth,
      client: document.documentElement.clientWidth,
      offenders: [...document.querySelectorAll("body *")]
        .filter((element) =>
          element.getBoundingClientRect().right > document.documentElement.clientWidth + 1
          || element.scrollWidth > element.clientWidth + 1
        )
        .slice(0, 8)
        .map((element) => ({
          tag: element.tagName,
          className: element.className,
          right: Math.round(element.getBoundingClientRect().right),
          width: Math.round(element.getBoundingClientRect().width),
          scrollWidth: element.scrollWidth,
          clientWidth: element.clientWidth,
        })),
    }));
    assert.ok(
      overflow.width <= overflow.client + 1,
      `${viewport.name} horizontally overflows: ${JSON.stringify(overflow)}`,
    );
    assert.deepEqual(errors, [], `${viewport.name} console errors`);
    await page.screenshot({
      path: `/tmp/deskbot-ui-${viewport.name}.png`,
      fullPage: true,
    });
    await page.close();
  }
  console.log("DB-UI-E2E-001 rendered navigation/responsiveness passed at desktop, tablet, and phone widths");
} finally {
  await browser.close();
}
