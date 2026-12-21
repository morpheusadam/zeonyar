import { test, shot, goTab } from "./helpers";

// Screenshots of every screen, dark and light, into docs/wave2/shots/ (reviewed by humans, no pixel diff).
const MAIN = ["home", "posts", "products", "orders", "more"];
const SUB = ["comments", "messages", "notifications", "media", "sites", "settings"];

for (const theme of ["dark", "light"] as const) {
  test.describe(theme, () => {
    test(`onboarding and login (${theme})`, async ({ page, open }) => {
      for (const [i, n] of ["onboarding1", "onboarding2", "onboarding3", "login"].entries()) {
        await open({ blank: true, connected: false, hash: `#screen=${n}&theme=${theme}` });
        await page.waitForTimeout(250);
        await shot(page, `${theme}-${String(i).padStart(2, "0")}-${n}`);
      }
    });

    test(`main tabs (${theme})`, async ({ page, open }) => {
      for (const [i, n] of MAIN.entries()) {
        await open({ blank: true, hash: `#theme=${theme}` });
        await goTab(page, i);
        await page.waitForTimeout(400);
        await shot(page, `${theme}-10-${n}`);
      }
    });

    test(`sub-screens of More (${theme})`, async ({ page, open }) => {
      test.setTimeout(120000);
      for (const [i, n] of SUB.entries()) {
        await open({ blank: true, hash: `#theme=${theme}` });
        await goTab(page, 4);
        await page.locator(".wy-tilegrid__item").nth(i).dispatchEvent("click"); // rows below the fold are clipped (B6), so click without visibility checks
        await page.waitForTimeout(500);
        await shot(page, `${theme}-20-more-${n}`);
      }
    });

    test(`editor and site switcher (${theme})`, async ({ page, open }) => {
      await open({ blank: true, hash: `#theme=${theme}` });
      await page.locator(".wy-chip").click();
      await page.waitForTimeout(400);
      await shot(page, `${theme}-30-site-switcher`);
      await open({ blank: true, hash: `#theme=${theme}` });
      await goTab(page, 1);
      await page.getByText("Winter boiler checklist").first().click();
      await page.waitForTimeout(400);
      await shot(page, `${theme}-31-post-editor`);
    });
  });
}
