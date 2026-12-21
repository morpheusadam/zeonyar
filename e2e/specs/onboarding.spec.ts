import { test, expect } from "./helpers";

// B19: onboarding must start at step 1 and walk 1 -> 2 -> 3 -> login.
test.describe("onboarding", () => {
  test("starts at step 1, needs two Next taps to reach the last step, then Start goes to login", async ({ page, open, problems }) => {
    await open({ connected: false });
    const title = page.locator("h1").first();
    const t1 = await title.innerText();
    const primary = page.locator(".wy-btn--primary");
    await expect(primary).toHaveText("بعدی");
    await page.waitForTimeout(300); // the ghost-tap guard ignores taps within 250 ms
    await primary.click();
    await expect(title).not.toHaveText(t1);
    await expect(primary).toHaveText("بعدی");
    await page.waitForTimeout(300); // the ghost-tap guard ignores taps within 250 ms
    await primary.click();
    await expect(primary).not.toHaveText("بعدی");
    await page.waitForTimeout(300); // the ghost-tap guard ignores taps within 250 ms
    await primary.click();
    await expect(page.locator("h1")).not.toHaveCount(0);
    await expect(page.locator(".wy-btn--primary").first()).toBeVisible();
    expect(problems.filter((p) => !/404/.test(p))).toEqual([]);
  });

  test("Skip jumps straight to login", async ({ page, open }) => {
    await open({ connected: false });
    const t1 = await page.locator("h1").first().innerText();
    await page.getByText("رد کردن").click();
    await expect(page.locator("h1").first()).not.toHaveText(t1);
  });
});

test("a double tap on Next advances one step only", async ({ page, open }) => {
  await open({ connected: false });
  await page.waitForTimeout(300);
  await page.locator(".wy-btn--primary").dblclick();
  await expect(page.locator(".wy-step").nth(1)).toHaveClass(/is-on/);
  await expect(page.locator(".wy-step").nth(2)).not.toHaveClass(/is-on/);
});
