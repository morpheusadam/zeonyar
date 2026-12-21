import { test, expect, tabs, openMenu } from "./helpers";

// Hamburger menu: opens and closes repeatedly without stacking, tap-outside / back / swipe close it.
test.describe("hamburger menu", () => {
  test.beforeEach(async ({ open }) => open());

  test("bar is Dashboard, Blog, Settings (+ Store on Woo) and a menu button", async ({ page }) => {
    await expect.poll(async () => await tabs(page).count()).toBeGreaterThanOrEqual(4);
    await expect(page.locator(".wy-tab--menu")).toHaveCount(1);
  });

  test("opens and closes repeatedly (tap outside) without double-open", async ({ page }) => {
    for (let n = 0; n < 5; n++) {
      await openMenu(page);
      await expect(page.locator(".wy-menu.is-open")).toHaveCount(1);
      await page.locator(".wy-menu__back").click({ position: { x: 20, y: 40 } });
      await expect(page.locator(".wy-menu.is-open")).toHaveCount(0);
      // wait out the close transition (visibility flips after 0.3s) before reopening
      await expect(page.locator(".wy-menu")).toBeHidden();
    }
  });

  test("back closes the menu and stays in the app", async ({ page }) => {
    await openMenu(page);
    await page.goBack();
    await expect(page.locator(".wy-menu.is-open")).toHaveCount(0);
    await expect(page.locator(".wy-tabbar")).toBeVisible();
  });

  test("an item opens its screen and closes the menu", async ({ page }) => {
    await openMenu(page);
    await page.locator(".wy-menu__item", { hasText: /دیدگاه/ }).click();
    await expect(page.locator(".wy-menu.is-open")).toHaveCount(0);
  });
});
