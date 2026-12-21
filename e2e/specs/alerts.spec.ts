import { test, expect, shot, goTab, tabs } from "./helpers";
// item 10 + 11: smart-alert types in notification settings, and the low-stock filter chip on Products.
test.describe("alerts and low-stock chip", () => {
  test("notification settings list the summary and security types", async ({ page, open }) => {
    await open({ blank: true, hash: "#theme=dark" });
    await tabs(page).nth((await tabs(page).count()) - 2).click();
    await page.waitForSelector(".wy-row[role=button]", { state: "attached", timeout: 8000 });
    await page.locator(".wy-row[role=button]").first().dispatchEvent("click");
    await page.waitForSelector(".wy-switch", { timeout: 8000 });
    const first = page.locator(".wy-list.wy-card").filter({ has: page.locator(".wy-row-flex") }).last();
    expect(await first.locator(".wy-switch").count()).toBeGreaterThanOrEqual(6);
    await first.locator(".wy-switch").last().scrollIntoViewIfNeeded();
    await shot(page, "dark-70-alerts-settings");
  });
  test("low-stock chip narrows the product list", async ({ page, open }) => {
    await open({ blank: true, hash: "#theme=dark" });
    await goTab(page, 2);
    await page.waitForSelector(".wy-pill-row .wy-pill", { timeout: 8000 });
    await page.waitForSelector(".wy-row");
    const before = await page.locator(".wy-row").count();
    const chip = page.locator(".wy-pill-row .wy-pill").nth(1);
    await chip.dispatchEvent("click");
    await expect(chip).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".wy-pill-row .wy-pill").first()).toHaveAttribute("aria-pressed", "false");
    await expect.poll(async () => await page.locator(".wy-row").count()).toBeLessThan(before);
    expect(await page.locator(".wy-row").count()).toBeGreaterThan(0);
    await shot(page, "dark-71-low-stock-chip");
  });
});
