import assert from "node:assert/strict";
import { chromium } from "playwright";

const browser = await chromium.launch({ headless: true });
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
    await page.getByRole("button", { name: "Разрешения" }).click();
    const inventorySwitch = page.getByRole("switch", { name: "Показывать LLM установленные приложения" });
    await inventorySwitch.waitFor();
    assert.equal(await inventorySwitch.getAttribute("aria-checked"), "false");
    await inventorySwitch.click();
    assert.equal(await inventorySwitch.getAttribute("aria-checked"), "true");
    await page.getByText("Это разрешение раскрывает названия и описания", { exact: false }).waitFor();
    await page.getByRole("button", { name: "Коннекты" }).click();
    await page.getByText("Активных подключений нет.", { exact: true }).waitFor();
    await page.getByRole("button", { name: "Логи" }).click();
    await page.getByText("Записей аудита нет.", { exact: true }).waitFor();
    assert.equal(await page.getByText("undefined", { exact: true }).count(), 0);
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
