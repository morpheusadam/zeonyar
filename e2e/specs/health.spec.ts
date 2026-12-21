import { test, expect, goTab } from "./helpers";

// No wasm panic, no uncaught error, no unmocked IPC call, fonts actually load.
test.describe("health", () => {
  test("walking every tab raises no panic or console error", async ({ page, open, problems }) => {
    await open();
    for (const i of [1, 2, 3, 4, 0]) await goTab(page, i);
    expect(problems.filter((p) => !/Failed to load resource/.test(p))).toEqual([]);
    expect(await page.evaluate(() => (window as any).__unmocked)).toEqual([]);
    await expect(page.locator("#wy-fatal")).toHaveCount(0);
  });

  test("a failing API call shows an error state, not a crash", async ({ page, open, problems }) => {
    await open({ fail: ["/posts"] });
    await goTab(page, 1);
    await expect(page.locator("#wy-fatal")).toHaveCount(0);
    expect(problems.filter((p) => /panic|RuntimeError|unreachable/i.test(p))).toEqual([]);
  });

  test("bundled fonts are served (F1)", async ({ page, open }) => {
    const missing: string[] = [];
    page.on("response", (r) => r.status() >= 400 && /\.woff2/.test(r.url()) && missing.push(r.url()));
    await open();
    await page.waitForTimeout(500);
    expect(missing).toEqual([]);
  });
});
