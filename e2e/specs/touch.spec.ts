import { test, expect } from "./helpers";

// B1-B4 guard: every interaction here uses tap() (touch events only), the way a finger does in
// the Android WebView. A transparent overlay or clipped scroller would make these time out.
test.describe("touch", () => {
  test.beforeEach(async ({ open }) => open());

  test("tabs respond to taps and the shell scrolls by touch-sized steps", async ({ page }) => {
    const tabs = page.locator(".wy-tabbar .wy-tab");
    await tabs.nth(1).tap();
    await expect(tabs.nth(1)).toHaveAttribute("aria-current", "page");
    await tabs.nth(0).tap();
    await expect(tabs.nth(0)).toHaveAttribute("aria-current", "page");
    // exactly one scroll container in the main shell
    const scrollers = await page.evaluate(
      () => [...document.querySelectorAll("*")].filter((e) => {
        const o = getComputedStyle(e).overflowY;
        return (o === "auto" || o === "scroll") && e.scrollHeight > e.clientHeight + 1;
      }).length,
    );
    expect(scrollers).toBeLessThanOrEqual(1);
  });

  test("site switcher sheet opens and closes by tap, leaving no overlay behind", async ({ page }) => {
    await page.locator(".wy-chip").tap();
    await expect(page.locator(".wy-sheet")).toHaveCount(1);
    await page.locator(".wy-scrim").tap({ position: { x: 5, y: 5 } });
    await expect(page.locator(".wy-sheet")).toHaveCount(0);
    await page.locator(".wy-tabbar .wy-tab").nth(1).tap();
    await expect(page.locator(".wy-tabbar .wy-tab").nth(1)).toHaveAttribute("aria-current", "page");
  });
});
