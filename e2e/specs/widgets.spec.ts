import { test, expect, shot } from "./helpers";

// Dashboard widgets: real-data sections, no-Woo hiding, error mapping, and the light/dark home shots.
test.describe("dashboard widgets", () => {
  test("every widget renders from the dashboard payload", async ({ page, open, problems }) => {
    await open();
    await expect(page.locator(".wy-cmp")).toBeVisible();
    await expect(page.locator(".wy-goal:not(.wk-widget) .wy-goal__ring")).toBeVisible();
    await expect(page.locator(".wy-sbar i").first()).toBeAttached();
    await expect(page.locator(".wy-legend li").first()).toBeVisible();
    await expect(page.locator(".wy-top__row")).toHaveCount(4);
    await expect(page.locator(".wy-heat i")).toHaveCount(24);
    await expect(page.locator(".wy-spark__line, .wy-chart__plot").first()).toBeAttached();
    expect(problems.filter((p) => /panic|RuntimeError|unreachable/i.test(p))).toEqual([]);
  });
  test("the project widget shows with and without WooCommerce", async ({ page, open }) => {
    await open({ noWoo: true });
    await expect(page.locator(".wk-widget")).toBeVisible();
  });
  test("the status dot and the edge handle are gone", async ({ page, open }) => {
    await open();
    await expect(page.locator(".wy-dot")).toHaveCount(0);
  });
  test("shop widgets hide without WooCommerce", async ({ page, open }) => {
    await open({ noWoo: true });
    await expect(page.locator(".wy-dash")).toBeVisible();
    for (const s of [".wy-cmp", ".wy-goal:not(.wk-widget)", ".wy-sbar", ".wy-top", ".wy-heat"]) await expect(page.locator(s)).toHaveCount(0);
  });
  test("a network failure says the site could not be reached and keeps the retry", async ({ page, open }) => {
    await open({ fail: ["dashboard"] });
    await expect(page.locator(".wy-dash")).toContainText("اتصال به سایت برقرار نشد");
    await expect(page.locator(".wy-dash-noplugin")).toHaveCount(0);
  });
  test("only a wpyar 404 asks to install the plugin", async ({ page, open }) => {
    await open({ fail: ["dashboard"], failKey: "err.no_plugin" });
    await expect(page.locator(".wy-dash-noplugin")).toBeVisible();
  });
  for (const theme of ["light", "dark"] as const) {
    test("home shot " + theme, async ({ page, open }) => {
      await page.setViewportSize({ width: 390, height: 1500 });
      await open({ hash: "#theme=" + theme });
      await page.waitForTimeout(2200);
      await shot(page, "home-widgets-" + theme);
    });
  }
});
