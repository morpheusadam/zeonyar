import { test, expect, goTab } from "./helpers";

test("editor toolbar uses icons, not glyphs; category select is styled", async ({ page, open }) => {
  await open({ blank: true });
  await goTab(page, 1);
  await page.getByText("Winter boiler checklist").first().click();
  await expect(page.locator(".wy-toolbar .wy-tb svg").first()).toBeVisible();
  const n = await page.locator(".wy-toolbar .wy-tb").count();
  expect(n).toBeGreaterThanOrEqual(6);
  for (const t of await page.locator(".wy-toolbar .wy-tb").allTextContents()) expect(t.trim()).toBe("");
  const sel = page.locator(".wy-field__box select").first();
  if (await sel.count()) expect(await sel.evaluate((e) => getComputedStyle(e).appearance)).toBe("none");
});

test("topbar has no boxed outline, only a bottom hairline", async ({ page, open }) => {
  await open({ blank: true });
  const s = await page.locator(".wy-topbar").evaluate((e) => {
    const c = getComputedStyle(e);
    return [c.borderTopWidth, c.borderInlineStartWidth, c.borderBottomWidth];
  });
  expect(s).toEqual(["0px", "0px", "1px"]);
});

test("posts list: status tone icon, auto-direction title, no empty compare chip", async ({ page, open }) => {
  await open({ blank: true });
  await goTab(page, 1);
  await expect(page.locator(".wy-row__title[dir=auto]").first()).toBeVisible();
  await expect(page.locator(".wy-row__icon svg").first()).toBeVisible();
  const c = await page.locator(".wy-row__icon").first().getAttribute("style");
  expect(c).toContain("--c:");
  await expect(page.locator(".wy-row__sub bdi[dir=ltr]").first()).toBeVisible();
});

test("login card carries the v2 brand head", async ({ page, open }) => {
  await open({ blank: true, connected: false, hash: "#screen=login" });
  await expect(page.locator(".wy-authhead .wy-brand-lockup svg")).toBeVisible();
  await open({ blank: true, connected: false, hash: "#screen=code" });
  await expect(page.locator(".wy-authhead")).toBeVisible();
});
