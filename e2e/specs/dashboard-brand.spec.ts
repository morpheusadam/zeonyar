import { test, expect } from "./helpers";

// Dashboard header: with no /brand data the site name and logo (from /site) are used instead of
// the generic "Dashboard" title.
test("header falls back to the site name and logo", async ({ page, open }) => {
  await open();
  await expect(page.locator(".wy-dash__head h1")).toHaveText("Mock Plumbing");
  await expect(page.locator(".wy-dash__logo")).toHaveAttribute("src", "https://example.test/logo.png");
});
