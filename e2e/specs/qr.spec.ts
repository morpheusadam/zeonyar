import { test, expect } from "./helpers";
// B19: the QR button opens our own camera scanner (glue.js qrScan). It never drops silently to the
// code screen: a refused or missing camera keeps the overlay open with a Persian message and the gallery.
test.describe("qr scan", () => {
  async function toLogin(page: any) {
    await page.getByText("رد کردن").click();
    await expect(page.getByText("اسکن کد QR")).toBeVisible();
  }
  test("a denied camera shows a Persian message and the gallery, and closing stays on login", async ({ page, open }) => {
    await open({ connected: false, camera: "denied" });
    await toLogin(page);
    await page.getByText("اسکن کد QR").click();
    await expect(page.locator(".wy-qr.is-nocam")).toContainText("دوربین در دسترس نیست");
    await expect(page.locator(".wy-qr__gallery")).toBeVisible();
    await page.locator(".wy-qr__top .wy-qr__icon").first().click();
    await expect(page.locator(".wy-qr")).toHaveCount(0);
    await expect(page.getByText("اسکن کد QR")).toBeVisible();
  });
  test("a frame without a QR keeps scanning and does not connect", async ({ page, open }) => {
    await open({ connected: false, scanFail: true });
    await toLogin(page);
    await page.getByText("اسکن کد QR").click();
    await expect(page.locator(".wy-qr.is-live")).toBeVisible();
    await page.waitForTimeout(800);
    await expect(page.locator(".wy-qr.is-live")).toBeVisible();
    await expect(page.locator(".wy-tabbar")).toHaveCount(0);
  });
  test("a granted camera scans and connects", async ({ page, open }) => {
    await open({ connected: false });
    await toLogin(page);
    await page.getByText("اسکن کد QR").click();
    await expect(page.locator(".wy-tabbar")).toBeVisible();
    await expect(page.locator(".wy-qr")).toHaveCount(0);
  });
});
