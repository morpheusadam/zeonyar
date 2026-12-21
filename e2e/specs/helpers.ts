import { test as base, expect, type Page } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";

const root = path.resolve(__dirname, "..");
export const FIX = fs.readFileSync(path.join(root, "fixtures.json"), "utf8");
const MOCK = fs.readFileSync(path.join(root, "mock-tauri.js"), "utf8");
export const SHOTS = path.resolve(root, "..", "docs", "wave2", "shots");

export type Opt = { settings?: Record<string, unknown>; store?: Record<string, string>; connected?: boolean; delay?: number; fail?: string[]; failKey?: string; noWoo?: boolean; hash?: string; blank?: boolean; camera?: string; scanFail?: boolean; noLogo?: boolean };

/** Everything the page reported as an error (wasm panic, console.error, uncaught exception). */
export type Problems = string[];

export const test = base.extend<{ problems: Problems; open: (o?: Opt) => Promise<void> }>({
  problems: async ({ page }, use) => {
    const list: Problems = [];
    page.on("pageerror", (e) => list.push("pageerror: " + e.message));
    page.on("console", (m) => {
      if (m.type() === "error" && !/favicon/.test(m.text())) list.push("console.error: " + m.text().slice(0, 300));
    });
    await use(list);
  },
  open: async ({ page }, use) => {
    await use(async (o: Opt = {}) => {
      await page.addInitScript(
        ({ fix, opt, mock }) => {
          (window as any).__WY_FIX = JSON.parse(fix);
          (window as any).__WY_OPT = opt;
          new Function(mock)();
        },
        { fix: FIX, opt: o, mock: MOCK },
      );
      await page.route("https://example.test/**", (r) =>
        r.fulfill({ status: 200, contentType: "image/svg+xml", body: "<svg xmlns='http://www.w3.org/2000/svg'/>" }),
      );
      if (o.blank) await page.goto("about:blank");
      await page.goto("/index.html" + (o.hash ?? ""));
      await page.waitForSelector(o.connected === false ? ".wy-btn" : ".wy-tabbar", { timeout: 15_000 });
    });
  },
});
export { expect };

export const tabs = (page: Page) => page.locator(".wy-tabbar .wy-tab");
// Logical tabs (0 Home, 1 Posts/Blog, 2 Products, 3 Orders, 4 More). The bar is Home, Store, Blog,
// Settings (+ the hamburger); Orders/Products/More screens open from the hamburger menu sheet.
export async function openMenu(page: Page) {
  await page.locator(".wy-tab--menu").click();
  await page.locator(".wy-menu.is-open").waitFor();
}
export async function goTab(page: Page, i: number) {
  if (i === 0) return void (await tabs(page).nth(0).click());
  if (i === 1) return void (await tabs(page).nth((await tabs(page).count()) === 5 ? 2 : 1).click());
  // Orders / Products / More host have no bar tab any more: open them by route, as a menu pick does.
  const route = i === 2 ? "#/products" : i === 3 ? "#/orders" : "#/more";
  await page.evaluate((r) => {
    history.pushState(null, "", r);
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  }, route);
  await page.waitForTimeout(300);
}
export const shot = async (page: Page, name: string) => {
  fs.mkdirSync(SHOTS, { recursive: true });
  await page.screenshot({ path: path.join(SHOTS, name + ".png") });
};
