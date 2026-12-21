import { test, shot, goTab } from "./helpers";

// 6b2: shots of editors, detail screens and the login / direct / code screens (dark + light).
for (const theme of ["dark", "light"] as const) {
  test.describe(`detail ${theme}`, () => {
    test(`detail screens (${theme})`, async ({ page, open }) => {
      test.setTimeout(120000);
      const cases: [string, number, string][] = [
        ["order", 3, ".wy-lcard"],
        ["product", 2, ".wy-lcard"],
      ];
      for (const [n, tab, sel] of cases) {
        await open({ blank: true, hash: `#theme=${theme}` });
        await goTab(page, tab);
        await page.waitForTimeout(300);
        await page.locator(sel).first().dispatchEvent("click");
        await page.waitForTimeout(500);
        await shot(page, `${theme}-40-${n}`);
      }
      for (const [n, tile] of [["comment", 0], ["message", 2]] as [string, number][]) {
        await open({ blank: true, hash: `#theme=${theme}` });
        await goTab(page, 4);
        await page.locator(".wy-tilegrid__item").nth(tile).dispatchEvent("click");
        await page.waitForTimeout(500);
        await page.locator(".wy-lcard, .wy-row").first().dispatchEvent("click");
        await page.waitForTimeout(500);
        await shot(page, `${theme}-41-${n}`);
      }
    });

    test(`login subscreens (${theme})`, async ({ page, open }) => {
      for (const [i, n] of ["login", "direct", "code"].entries()) {
        await open({ blank: true, connected: false, hash: `#screen=${n}&theme=${theme}` });
        await page.waitForTimeout(300);
        await shot(page, `${theme}-5${i}-${n}`);
      }
    });
  });
}
