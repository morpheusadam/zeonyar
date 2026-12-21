import { test, expect } from "@playwright/test";

// PWA / web-shim checks. These deliberately do NOT use the mock-tauri fixture: the real web-shim runs.
const IPHONE_SAFARI =
  "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Mobile/15E148 Safari/604.1";
const IPHONE_CHROME =
  "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/123.0.0.0 Mobile/15E148 Safari/604.1";
const IPHONE_TELEGRAM =
  "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 Telegram-iOS";

test.skip(({ browserName }) => browserName !== "chromium", "chromium only");

test("manifest and icons are served", async ({ request }) => {
  const m = await request.get("/manifest.webmanifest");
  expect(m.ok()).toBeTruthy();
  const j = await m.json();
  expect(j.name).toBe("ZeonYar");
  expect(j.display).toBe("standalone");
  for (const i of j.icons) expect((await request.get("/" + i.src.replace(/^\.\//, ""))).ok()).toBeTruthy();
});

test("service worker registers on localhost", async ({ page }) => {
  await page.goto("/index.html?noinstall=1");
  const ok = await page.evaluate(async () => {
    const r = await navigator.serviceWorker.ready;
    return !!r.active;
  });
  expect(ok).toBeTruthy();
});

test("desktop/android: no install screen, app boots to connect screen", async ({ page }) => {
  await page.goto("/index.html");
  await expect(page.locator("#wy-install")).toHaveCount(0);
  await page.getByText("رد کردن").click();
  await expect(page.getByRole("button", { name: "اسکن کد QR" })).toBeVisible({ timeout: 15_000 });
  await page.getByText("وارد کردن کد اتصال").click();
  await expect(page.locator("#site")).toBeVisible({ timeout: 15_000 });
});

test.describe("iOS install guide", () => {
  test("iPhone Safari shows 3 steps and a bottom arrow", async ({ browser }) => {
    const ctx = await browser.newContext({ userAgent: IPHONE_SAFARI, locale: "fa-IR" });
    const page = await ctx.newPage();
    await page.goto("/index.html");
    const o = page.locator("#wy-install");
    await expect(o).toBeVisible();
    await expect(o.locator("li")).toHaveCount(3);
    await expect(o.locator(".wy-arrow")).toHaveCount(1);
    expect(await page.evaluate(() => (window as any).__wyPwa.env.browser)).toBe("safari");
    await ctx.close();
  });
  test("iOS Chrome is detected as non-Safari", async ({ browser }) => {
    const ctx = await browser.newContext({ userAgent: IPHONE_CHROME, locale: "fa-IR" });
    const page = await ctx.newPage();
    await page.goto("/index.html");
    await expect(page.locator("#wy-install")).toBeVisible();
    expect(await page.evaluate(() => (window as any).__wyPwa.env.browser)).not.toBe("safari");
    await ctx.close();
  });
  test("in-app browser shows Open in Safari and copy button", async ({ browser }) => {
    const ctx = await browser.newContext({ userAgent: IPHONE_TELEGRAM, locale: "fa-IR" });
    const page = await ctx.newPage();
    await page.goto("/index.html");
    await expect(page.locator("#wy-copy")).toBeVisible();
    await expect(page.locator("#wy-install")).toContainText("Safari");
    await ctx.close();
  });
  test("?noinstall=1 bypasses the guide", async ({ browser }) => {
    const ctx = await browser.newContext({ userAgent: IPHONE_SAFARI, locale: "fa-IR" });
    const page = await ctx.newPage();
    await page.goto("/index.html?noinstall=1");
    await expect(page.locator("#wy-install")).toHaveCount(0);
    await ctx.close();
  });
  test("?pair= code is shown on the guide", async ({ browser }) => {
    const ctx = await browser.newContext({ userAgent: IPHONE_SAFARI, locale: "fa-IR" });
    const page = await ctx.newPage();
    await page.goto("/index.html?pair=ABCD1234");
    await expect(page.locator("#wy-install .wy-code")).toHaveText("ABCD1234");
    await ctx.close();
  });
});

test("?pair= prefills the code field on the connect screen", async ({ page }) => {
  await page.goto("/index.html?noinstall=1&pair=ABCD1234");
  await page.getByText("رد کردن").click();
  await page.getByText("وارد کردن کد اتصال").click();
  await expect(page.locator("#code")).toHaveValue("ABCD1234", { timeout: 15_000 });
});

test("shim pairing against a mocked site", async ({ page }) => {
  await page.route("**/wp-json/**", (r) => {
    const u = r.request().url();
    if (u.endsWith("/wp-json/") || u.endsWith("/wp-json"))
      return r.fulfill({ json: { namespaces: ["wpyar/v1"], name: "Test" } });
    if (u.includes("/wpyar/v1/pair"))
      return r.fulfill({ json: { token: "t0", site_name: "Test", site_url: "http://127.0.0.1:18770" } });
    return r.fulfill({ json: {} });
  });
  await page.goto("/index.html?noinstall=1");
  const err = await page.evaluate(async () => {
    try {
      const s = await (window as any).__TAURI_INTERNALS__.invoke("session");
      return s === null || typeof s === "object" ? "" : "bad";
    } catch (e: any) {
      return String(e?.key || e);
    }
  });
  expect(err).toBe("");
});
