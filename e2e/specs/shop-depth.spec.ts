import { test, shot, goTab } from "./helpers";
// item 9: WooCommerce depth screens (customers, coupons, reports, product variations), RTL Persian first.
test.describe("shop depth", () => {
  test("customers coupons reports", async ({ page, open }) => {
    test.setTimeout(120000);
    const tiles: [string, number, string][] = [
      ["customers", 6, ".wy-sm-row"],
      ["coupons", 7, ".wy-sm-row"],
      ["reports", 8, ".wy-sm-bar"],
    ];
    for (const [n, tile, sel] of tiles) {
      await open({ blank: true, hash: "#theme=dark" });
      await goTab(page, 4);
      await page.locator(".wy-tilegrid__item").nth(tile).dispatchEvent("click");
      await page.waitForSelector(sel, { timeout: 8000 });
      await shot(page, `dark-60-${n}`);
    }
  });
  test("customer detail has contact buttons", async ({ page, open }) => {
    await open({ blank: true, hash: "#theme=dark" });
    await goTab(page, 4);
    await page.locator(".wy-tilegrid__item").nth(6).dispatchEvent("click");
    await page.waitForSelector(".wy-sm-row");
    await page.locator(".wy-sm-row").first().dispatchEvent("click");
    await page.waitForSelector("a[href^='tel:']", { timeout: 8000 });
    await shot(page, "dark-63-customer");
  });
  test("variable product shows description, categories and variations", async ({ page, open }) => {
    await open({ blank: true, hash: "#theme=dark" });
    await goTab(page, 2);
    await page.locator(".wy-lcard").nth(1).dispatchEvent("click");
    await page.waitForSelector(".wy-sm-var", { timeout: 8000 });
    await page.locator(".wy-sm-var").first().scrollIntoViewIfNeeded();
    await shot(page, "dark-64-product-depth");
  });
});
