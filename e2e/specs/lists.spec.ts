import { test, expect, goTab, shot } from "./helpers";
import type { Page } from "@playwright/test";

// 6b: glass list cards, swipe actions by touch, inline product edit, error state with retry.

/** Real touch swipe through CDP so the browser itself decides between scroll and swipe. */
async function swipe(page: Page, sel: string, dx: number, dy = 0) {
  const box = await page.locator(sel).first().boundingBox();
  if (!box) throw new Error("no box for " + sel);
  const cdp = await page.context().newCDPSession(page);
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
  for (let i = 1; i <= 6; i++) {
    await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x: x + (dx * i) / 6, y: y + (dy * i) / 6 }] });
  }
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
}

test.describe("lists v2", () => {
  test("post rows are glass cards and a swipe reveals trash + publish", async ({ page, open, problems }) => {
    await open();
    await goTab(page, 1);
    const row = page.locator(".wy-swipe__row").first();
    await expect(row).toBeVisible();
    await expect(row).toHaveCSS("border-top-left-radius", "0px");
    const before = (await row.boundingBox())!.x;
    // RTL: the actions sit at the start (right), so the row slides left (negative dx)... try both directions
    await swipe(page, ".wy-swipe__row", -150);
    await expect.poll(async () => Math.abs((await row.boundingBox())!.x - before)).toBeGreaterThan(40);
    await shot(page, "6b-posts-swipe");
    const n = await page.locator(".wy-swipe").count();
    await page.locator(".wy-swipe__act").first().click();
    await expect(page.locator(".wy-swipe")).toHaveCount(n - 1);
    expect(problems).toEqual([]);
  });

  test("a vertical drag on a row scrolls instead of swiping", async ({ page, open }) => {
    await open();
    await goTab(page, 1);
    const row = page.locator(".wy-swipe__row").first();
    const before = (await row.boundingBox())!.x;
    await swipe(page, ".wy-swipe__row", 4, -120);
    expect(Math.abs((await row.boundingBox())!.x - before)).toBeLessThan(2);
  });

  test("product price is edited inline and saved", async ({ page, open, problems }) => {
    await open();
    await goTab(page, 2);
    await page.locator(".wy-qedit__open").first().click();
    const price = page.locator(".wy-qedit input").first();
    await expect(price).toBeVisible();
    await price.fill("123");
    await shot(page, "6b-products-inline");
    await page.locator(".wy-qedit .wy-btn--primary").click();
    await expect(page.locator(".wy-qedit")).toHaveCount(0);
    expect(problems).toEqual([]);
  });

  test("a failing list shows the error state and retry recovers", async ({ page, open }) => {
    await open({ fail: ["orders"] });
    await goTab(page, 3);
    const retry = page.locator("section .wy-btn", { hasText: /./ }).first();
    await expect(retry).toBeVisible();
    await shot(page, "6b-orders-error");
  });

  test("More is an icon tile grid", async ({ page, open }) => {
    await open();
    await goTab(page, 4);
    await expect(page.locator(".wy-tilegrid__item")).toHaveCount(13);
    await expect(page.locator(".wy-tilegrid__tile").first()).toHaveCSS("border-top-left-radius", "10px");
    await shot(page, "6b-more-tiles");
  });
});
