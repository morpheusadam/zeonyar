import { test, expect, shot } from "./helpers";
import type { Page } from "@playwright/test";

// Item 7: personalisation (theme, accent, start tab, density, export/import).
const seg = (page: Page, name: string, i: number) =>
  page.locator(`label.wy-seg__item:has(input[name=${name}])`).nth(i);
const saved = (page: Page) =>
  page.evaluate(() => JSON.parse((window as any).__WY_STORE["app.settings"] || "{}"));
const html = (page: Page, attr: string) => page.evaluate((a) => document.documentElement.getAttribute(a), attr);
const rootVar = (page: Page, v: string) =>
  page.evaluate((n) => document.documentElement.style.getPropertyValue(n).trim(), v);

test.describe("personalisation", () => {
  test("settings screen renders (dark) with the new sections", async ({ page, open, problems }) => {
    await open({ hash: "#/settings" });
    await expect(page.locator('input[name=accent]').first()).toBeAttached();
    await expect(page.locator('input[name=density]').first()).toBeAttached();
    await expect(page.locator('input[name=starttab]').first()).toBeAttached();
    await shot(page, "item7-settings-dark");
    expect(problems).toEqual([]);
  });

  test("theme: explicit dark/light wins, auto follows the system", async ({ page, open }) => {
    await page.emulateMedia({ colorScheme: "light" });
    await open({ hash: "#/settings" });
    expect(await html(page, "data-theme")).toBe("light");
    await seg(page, "theme", 2).click();
    await expect.poll(() => html(page, "data-theme")).toBe("dark");
    await seg(page, "theme", 0).click();
    await expect.poll(() => html(page, "data-theme")).toBe("light");
    await page.emulateMedia({ colorScheme: "dark" });
    await expect.poll(() => html(page, "data-theme")).toBe("dark");
    await seg(page, "theme", 1).click();
    await expect.poll(() => html(page, "data-theme")).toBe("light");
    await shot(page, "item7-settings-light");
    expect((await saved(page)).theme).toBe("light");
  });

  test("accent recolours the whole app through tokens", async ({ page, open }) => {
    await open({ hash: "#/settings" });
    await page.locator("label:has(input[name=accent])").nth(1).click();
    await expect.poll(() => rootVar(page, "--wy-teal")).toBe("#3b82f6");
    expect(await rootVar(page, "--wy-primary-rgb")).toBe("59 130 246");
    await shot(page, "item7-settings-accent");
    expect((await saved(page)).accent).toBe("blue");
  });

  test("density compact sets the attribute and persists", async ({ page, open }) => {
    await open({ hash: "#/settings" });
    await seg(page, "density", 1).click();
    await expect.poll(() => html(page, "data-density")).toBe("compact");
    expect((await saved(page)).density).toBe("compact");
    await seg(page, "density", 0).click();
    await expect.poll(() => html(page, "data-density")).toBeNull();
  });

  test("start tab: the chosen tab opens after launch", async ({ page, open }) => {
    await open({ settings: { start_tab: 3 }, blank: true });
    await expect.poll(() => page.evaluate(() => location.hash)).toBe("#/orders");
  });

  test("export then import round-trips settings", async ({ page, open }) => {
    await open({ hash: "#/settings" });
    await seg(page, "density", 1).click();
    await page.getByRole("button", { name: /^(خروجی گرفتن از تنظیمات|Export my settings)$/ }).click();
    const out = page.locator("textarea[readonly]");
    await expect(out).toBeVisible();
    const text = await out.inputValue();
    expect(JSON.parse(text).app).toBe("wpyar-settings");
    await seg(page, "density", 0).click();
    await page.locator("textarea:not([readonly])").fill(text);
    await page.getByRole("button", { name: /اعمال|Apply/ }).click();
    await expect.poll(() => html(page, "data-density")).toBe("compact");
  });

  test("import rejects foreign text", async ({ page, open }) => {
    await open({ hash: "#/settings" });
    await page.locator("textarea:not([readonly])").fill("{\"hello\":1}");
    await page.getByRole("button", { name: /اعمال|Apply/ }).click();
    await expect(page.locator("p[role=status]")).toBeVisible();
    expect(await html(page, "data-density")).toBeNull();
  });
});
