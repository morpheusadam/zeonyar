import { test, expect } from "./helpers";

// B14: Android back must close the open sheet, not leave the app.
test.describe("back", () => {
  test("back closes the site-switcher sheet and stays in the app (B14)", async ({ page, open }) => {
    await open({ blank: true });
    await page.locator(".wy-chip").click();
    await expect(page.locator(".wy-sheet")).toHaveCount(1);
    await page.goBack();
    await expect(page).toHaveURL(/index\.html/);
    await expect(page.locator(".wy-sheet")).toHaveCount(0);
  });

  test("back from a More sub-screen returns to More, not out of the app (B14)", async ({ page, open }) => {
    await open({ blank: true });
    await page.locator(".wy-tab--menu").click();
    await page.locator(".wy-menu__item", { hasText: /دیدگاه/ }).click();
    await page.goBack();
    await expect(page).toHaveURL(/index\.html/);
    await expect(page.locator(".wy-tabbar")).toBeVisible();
    await expect(page.locator(".wy-menu.is-open")).toHaveCount(0);
  });
});
