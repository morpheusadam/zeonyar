import { test, expect, goTab } from "./helpers";
import type { Page } from "@playwright/test";

// Item 13: accessibility + performance guards, offline (no axe-core available):
// touch targets >= 44px, text contrast AA in both themes, 200% text without clipping,
// no heavy shadows / backdrop blur inside the scroller, images lazy.
const MAIN = ["home", "posts", "products", "orders", "more"];

/** Interactive, visible elements smaller than 44 CSS px in either direction. */
async function smallTargets(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const sel = "button, a[href], input:not([type=hidden]), select, textarea, [role=button], [role=switch], [role=tab], label.wy-seg__item";
    const out: string[] = [];
    for (const e of document.querySelectorAll<HTMLElement>(sel)) {
      const cs = getComputedStyle(e);
      if (cs.visibility === "hidden" || cs.display === "none" || cs.pointerEvents === "none") continue;
      const r = e.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      if (e.matches("input[type=radio],input[type=checkbox]") && e.closest("label")) continue; // the label is the target
      if (r.width < 43.5 || r.height < 43.5) {
        out.push(`${e.tagName.toLowerCase()}.${(e.className || "").toString().split(" ")[0]} ${Math.round(r.width)}x${Math.round(r.height)} "${(e.textContent || e.getAttribute("aria-label") || "").trim().slice(0, 20)}"`);
      }
    }
    return out;
  });
}

/** Elements whose text contrast against the composited solid background is below AA. */
async function lowContrast(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const parse = (c: string) => {
      const cs = c.match(/color\(srgb ([^)]+)\)/);
      if (cs) { const q = cs[1].split(/[ /]+/).filter(Boolean).map(Number); return { r: q[0] * 255, g: q[1] * 255, b: q[2] * 255, a: q.length > 3 ? q[3] : 1 }; }
      const m = c.match(/rgba?\(([^)]+)\)/);
      if (!m) return null;
      const p = m[1].split(/[ ,/]+/).filter(Boolean).map(Number);
      return { r: p[0], g: p[1], b: p[2], a: p.length > 3 ? p[3] : 1 };
    };
    const lum = (c: { r: number; g: number; b: number }) => {
      const f = (v: number) => { v /= 255; return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); };
      return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b);
    };
    const over = (top: any, bot: any) => ({
      r: top.r * top.a + bot.r * (1 - top.a), g: top.g * top.a + bot.g * (1 - top.a), b: top.b * top.a + bot.b * (1 - top.a), a: 1,
    });
    // page backdrop: mid colour of the body gradient (the darkest/lightest stop is within +-0.1 L of it)
    const dark = document.documentElement.getAttribute("data-theme") === "dark";
    const base = dark ? { r: 42, g: 37, b: 80, a: 1 } : { r: 169, g: 166, b: 216, a: 1 };
    // returns candidate backgrounds (gradient stops give several; worst case is judged)
    const bgOf = (el: Element): any[] => {
      const chain: any[] = [];
      let stops: any[] | null = null;
      for (let e: Element | null = el; e; e = e.parentElement) {
        const st = getComputedStyle(e);
        const c = parse(st.backgroundColor);
        const img = st.backgroundImage;
        if (!stops && img && img !== "none" && /gradient/.test(img)) {
          const cols = (img.match(/(?:rgba?|color)\([^)]+\)/g) || []).map(parse).filter(Boolean);
          if (cols.length) stops = cols;
        }
        if (c && c.a > 0) { chain.push(c); if (c.a >= 1) break; }
      }
      let root: any = chain.length && chain[chain.length - 1].a >= 1 ? chain.pop() : base;
      const fold = (b: any) => { let acc = b; for (const c of [...chain].reverse()) acc = over(c, acc); return acc; };
      if (stops) return stops.map((c) => over(c, root)).map((b) => (chain.length ? fold(b) : b));
      return [fold(root)];
    };
    const out: string[] = [];
    const seen = new Set<string>();
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      const t = (n.nodeValue || "").trim();
      if (!t) continue;
      const el = n.parentElement!;
      const cs = getComputedStyle(el);
      if (cs.visibility === "hidden" || cs.display === "none" || +cs.opacity === 0) continue;
      const r = el.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      if (cs.webkitTextFillColor === 'rgba(0, 0, 0, 0)' || cs.getPropertyValue('-webkit-text-fill-color') === 'rgba(0, 0, 0, 0)') continue;
      const fg = parse(cs.color)!;
      let ratio = 99;
      for (const bg of bgOf(el)) {
        const f2 = fg.a < 1 ? over(fg, bg) : fg;
        const L1 = lum(f2), L2 = lum(bg);
        ratio = Math.min(ratio, (Math.max(L1, L2) + 0.05) / (Math.min(L1, L2) + 0.05));
      }
      const px = parseFloat(cs.fontSize), bold = +cs.fontWeight >= 700;
      const need = px >= 24 || (px >= 18.66 && bold) ? 3 : 4.5;
      if (ratio < need) {
        const key = `${el.tagName}.${el.className}|${ratio.toFixed(1)}`;
        if (!seen.has(key)) { seen.add(key); out.push(`${key} "${t.slice(0, 18)}" need ${need}`); }
      }
    }
    return out;
  });
}

for (const theme of ["dark", "light"] as const) {
  test.describe(`a11y ${theme}`, () => {
    test(`touch targets >= 44 and contrast AA on main tabs (${theme})`, async ({ page, open }) => {
      test.setTimeout(120000);
      const small: string[] = [], contrast: string[] = [];
      for (const [i, n] of MAIN.entries()) {
        await open({ blank: true, hash: `#theme=${theme}` });
        await goTab(page, i);
        await page.waitForTimeout(400);
        small.push(...(await smallTargets(page)).map((s) => `${n}: ${s}`));
        contrast.push(...(await lowContrast(page)).map((s) => `${n}: ${s}`));
      }
      expect.soft(small, "small touch targets").toEqual([]);
      expect.soft(contrast, "low contrast").toEqual([]);
    });

    test(`200% text does not clip or scroll sideways (${theme})`, async ({ page, open }) => {
      test.setTimeout(120000);
      const bad: string[] = [];
      for (const [i, n] of MAIN.entries()) {
        await open({ blank: true, hash: `#theme=${theme}` });
        await page.addStyleTag({ content: "html{font-size:200% !important}" });
        await goTab(page, i);
        await page.waitForTimeout(400);
        const r = await page.evaluate(() => {
          const vw = document.documentElement.clientWidth;
          const off: string[] = [];
          for (const e of document.querySelectorAll<HTMLElement>(".wy-scroll *, .wy-tabbar *, .wy-topbar *")) {
            const b = e.getBoundingClientRect();
            if (b.width && (b.right > vw + 1 || b.left < -1) && getComputedStyle(e).position !== "fixed") {
              off.push(`${e.tagName.toLowerCase()}.${(e.className || "").toString().split(" ")[0]} ${Math.round(b.left)}..${Math.round(b.right)}`);
            }
          }
          const sc = document.querySelector<HTMLElement>(".wy-scroll");
          const culprit: string[] = [];
          if (sc && sc.scrollWidth > sc.clientWidth + 1) { for (const e of Array.from(sc.querySelectorAll<HTMLElement>("*")).reverse()) { const d = e.style.display; e.style.display = "none"; const ok = sc.scrollWidth <= sc.clientWidth + 1; e.style.display = d; if (ok) { culprit.push("HIDE-FIXES " + (e.parentElement as HTMLElement).className.slice(0,40) + ">" + (e.textContent||"").slice(0,20) + " w=" + Math.round(e.getBoundingClientRect().width)); break; } } }
          if (sc) { const sr = sc.getBoundingClientRect(); const lim = sr.left + sr.width;
            for (const e of sc.querySelectorAll<HTMLElement>("*")) { const b = e.getBoundingClientRect();
              if ((b.right > lim + 1 || b.left < sr.left - 1) && culprit.length < 4) culprit.push(e.tagName + "." + String(e.className).slice(0, 40) + " " + Math.round(b.left) + ".." + Math.round(b.right)); } }
          return { off: off.slice(0, 5), culprit, sideways: sc ? sc.scrollWidth - sc.clientWidth : 0 };
        });
        if (r.sideways > 1) bad.push(`${n}: sideways ${r.sideways}px ${r.culprit.join(' | ')}`);
        bad.push(...r.off.map((s) => `${n}: ${s}`));
      }
      expect.soft(bad, "clipped at 200%").toEqual([]);
    });
  });
}

test("perf: no backdrop blur or heavy shadow inside the scroller, images lazy", async ({ page, open }) => {
  await open({ blank: true });
  for (const i of [1, 2, 3]) {
    await goTab(page, i);
    await page.waitForTimeout(400);
    const r = await page.evaluate(() => {
      const bad: string[] = [];
      for (const e of document.querySelectorAll<HTMLElement>(".wy-scroll *")) {
        const cs = getComputedStyle(e);
        const bf = (cs as any).backdropFilter || (cs as any).webkitBackdropFilter;
        if (bf && bf !== "none") bad.push("blur " + e.className);
        const m = cs.boxShadow.match(/(\d+(?:\.\d+)?)px\s+(\d+(?:\.\d+)?)px\s+(\d+(?:\.\d+)?)px/);
        if (m && parseFloat(m[3]) > 12) bad.push(`shadow ${m[3]}px ${e.className}`);
      }
      const eager = [...document.querySelectorAll<HTMLImageElement>(".wy-scroll img")].filter((x) => x.loading !== "lazy" && !x.closest(".wy-dash")).map((x) => x.className);
      return { bad: [...new Set(bad)].slice(0, 6), eager };
    });
    expect.soft(r.bad, "tab " + i).toEqual([]);
    expect.soft(r.eager, "eager images tab " + i).toEqual([]);
  }
});
