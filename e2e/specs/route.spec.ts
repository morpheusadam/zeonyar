import { test, expect, tabs, goTab } from "./helpers";

// Hash routes (item 2b): the address mirrors the screen, a pasted route restores it, and the
// back layers of nav.rs still pop one step at a time.
test.describe("hash routes", () => {
  test("tabs write their route, More is a real /more", async ({ page, open }) => {
    await open();
    await goTab(page, 1);
    await expect.poll(() => page.evaluate(() => location.hash)).toBe("#/posts");
    await goTab(page, 4);
    await expect.poll(() => page.evaluate(() => location.hash)).toBe("#/more");
    await page.locator(".wy-tilegrid__item", { hasText: /دیدگاه/ }).first().click();
    await expect.poll(() => page.evaluate(() => location.hash)).toBe("#/more/comments");
    await page.goBack();
    await expect.poll(() => page.evaluate(() => location.hash)).toBe("#/more");
    await goTab(page, 0);
    await expect.poll(() => page.evaluate(() => location.hash)).toMatch(/^(#\/)?$/);
  });

  test("a saved route opens that screen", async ({ page, open }) => {
    await open({ hash: "#/more/comments" });
    // The Comments sub-screen shows its own 3 filter tabs instead of the app tab bar.
    await expect(tabs(page).first()).toBeVisible();
    await expect(page.locator(".wy-tilegrid__item")).toHaveCount(0);
    await expect.poll(() => page.evaluate(() => location.hash)).toBe("#/more/comments");
    await page.evaluate(() => {
      history.replaceState(null, "", "#/posts");
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    await expect(tabs(page).nth(1)).toHaveAttribute("aria-current", "page");
  });

  test("onboarding route", async ({ page, open }) => {
    await open({ connected: false, hash: "#/onboarding/2" });
    await expect(page.locator(".wy-step").nth(1)).toHaveClass(/is-on/);
  });
});
