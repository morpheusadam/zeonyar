import { test, expect, tabs, goTab } from "./helpers";

// B1/B2 (tabs do not switch / More does not open), B3 (new post dead), B4 (row tap dead).
// In the browser build all of these work; the device bug is WebView-specific. Kept as regression guards.
test.describe("navigation", () => {
  test.beforeEach(async ({ open }) => open());

  test("every tab becomes current and shows its own content", async ({ page, problems }) => {
    let prev = await page.locator("body").innerText();
    // Bar: Home, Store, Blog, Settings (+ the menu button). Orders/Products live under Store.
    const n = (await tabs(page).count()) - 1; // the last button is the menu
    for (const i of [...Array(n).keys()].slice(1).concat([0])) {
      await tabs(page).nth(i).click();
      await expect(tabs(page).nth(i)).toHaveAttribute("aria-current", "page");
      await expect.poll(async () => (await page.locator("body").innerText()) !== prev).toBe(true);
      prev = await page.locator("body").innerText();
    }
    expect(problems).toEqual([]);
  });

  test("More opens a list that opens sub-screens", async ({ page }) => {
    await goTab(page, 4);
    const rows = page.locator(".wy-tilegrid__item");
    await expect(rows).toHaveCount(13);
    const before = await page.locator("body").innerText();
    await rows.first().click();
    await expect.poll(async () => (await page.locator("body").innerText()) !== before).toBe(true);
  });

  test("new post opens the editor (B3)", async ({ page }) => {
    await goTab(page, 1);
    await page.locator(".wy-btn--primary").first().click();
    await expect(page.locator("textarea").first()).toBeVisible();
  });

  test("tapping a post row opens it (B4)", async ({ page }) => {
    await goTab(page, 1);
    await page.getByText("Winter boiler checklist").first().click();
    await expect(page.locator("textarea").first()).toBeVisible();
  });
});
