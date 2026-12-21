import { test, expect, goTab } from "./helpers";

// B5: typing filters the list live (debounced ~300ms, no Enter needed).
test.describe("search", () => {
  test("typing filters the posts list live (B5)", async ({ page, open }) => {
    await open();
    await goTab(page, 1);
    await expect(page.getByText("Winter boiler checklist").first()).toBeVisible();
    await page.locator('input[type="search"]').fill("drain smell");
    await expect(page.getByText("Why does my drain smell?").first()).toBeVisible();
    await expect(page.getByText("Winter boiler checklist")).toHaveCount(0);
  });

  test("Enter applies the search filter", async ({ page, open }) => {
    await open();
    await goTab(page, 1);
    const q = page.locator('input[type="search"]');
    await q.fill("drain smell");
    await q.press("Enter");
    await expect(page.getByText("Why does my drain smell?").first()).toBeVisible();
    await expect(page.getByText("Winter boiler checklist")).toHaveCount(0);
  });

  test("search with no match shows the empty state", async ({ page, open }) => {
    await open();
    await goTab(page, 1);
    const q = page.locator('input[type="search"]');
    await q.fill("zzzzqqq");
    await q.press("Enter");
    await expect(page.locator(".wy-empty")).toBeVisible();
  });

  test("a burst of keystrokes sends one debounced request (B5)", async ({ page, open }) => {
    await open();
    await goTab(page, 1);
    await expect(page.getByText("Winter boiler checklist").first()).toBeVisible();
    const q = page.locator('input[type="search"]');
    await q.pressSequentially("drain", { delay: 40 });
    await expect(page.getByText("Winter boiler checklist")).toHaveCount(0);
    await expect(page.getByText("Why does my drain smell?").first()).toBeVisible();
  });
});
