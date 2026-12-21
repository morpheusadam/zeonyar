import { test, expect } from "./helpers";

// Item 5: site logo sync, cached per site, header + switcher.
test.describe("site logo", () => {
  test("header shows the synced logo and caches it per site", async ({ page, open }) => {
    await open({ blank: true });
    const img = page.locator(".wy-topbar .wy-avatar");
    await expect(img).toHaveAttribute("src", /^data:image\/svg/);
    const cached = await page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith("wy.logo.")));
    expect(cached.length).toBe(1);
    const raw = await page.evaluate((k) => localStorage.getItem(k), cached[0]);
    expect(JSON.parse(raw as string).hash).toBe("mockhash1");
  });

  test("switcher rows show an avatar (letter when no cached logo)", async ({ page, open }) => {
    await open({ blank: true });
    await page.locator(".wy-chip").click();
    await expect(page.locator(".wy-sheet .wy-row .wy-avatar").first()).toBeVisible();
  });

  test("letter avatar is a neutral graphite monogram (no accent fill)", async ({ page, open }) => {
    await open({ blank: true, noLogo: true });
    const a = page.locator(".wy-topbar .wy-avatar--letter");
    await expect(a).toBeVisible();
    const bg = await a.evaluate((el) => getComputedStyle(el).backgroundColor);
    expect(bg).not.toBe("rgb(248, 123, 22)");
    expect(bg).not.toMatch(/^rgb\(2[0-9]{2}, [0-9]{1,2}, [0-9]{1,2}\)$/);
  });
});
