import { test, expect, goTab } from "./helpers";

// B6 (no scroll) and B7 (tab bar transparent / overlapping content): the shell scrolls inside .wy-scroll.
test.describe("scroll and tab bar", () => {
  test.beforeEach(async ({ open }) => open());

  test("long list scrolls and the last row can be reached (B6)", async ({ page }) => {
    await goTab(page, 1);
    const last = page.locator(".wy-tilegrid__item, .wy-posts button").last();
    await page.getByText("Winter boiler checklist").first().waitFor();
    await page.evaluate(() => { const s = document.querySelector(".wy-scroll")!; s.scrollTop = s.scrollHeight; });
    await expect.poll(() => page.evaluate(() => document.querySelector(".wy-scroll")!.scrollTop)).toBeGreaterThan(200);
    await expect(last).toBeInViewport();
  });

  test("tab bar stays at the bottom and its last row is not hidden behind it (B7)", async ({ page }) => {
    await goTab(page, 1);
    await page.evaluate(() => { const s = document.querySelector(".wy-scroll")!; s.scrollTop = s.scrollHeight; });
    const bar = await page.locator(".wy-tabbar").boundingBox();
    const vh = page.viewportSize()!.height;
    expect(bar!.y + bar!.height).toBeLessThanOrEqual(vh + 1);
    const last = await page.locator(".wy-tilegrid__item, .wy-posts button").last().boundingBox();
    expect(last!.y + last!.height).toBeLessThanOrEqual(bar!.y + 1);
  });

  test("tab bar has an opaque-enough background (B7)", async ({ page }) => {
    const alpha = await page.locator(".wy-tabbar").evaluate((e) => {
      const m = getComputedStyle(e).backgroundColor.match(/[\d.]+/g)!.map(Number);
      return m.length > 3 ? m[3] : 1;
    });
    expect(alpha).toBeGreaterThan(0.5);
  });
});
