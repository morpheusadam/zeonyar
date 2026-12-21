// Mock of window.__TAURI_INTERNALS__ for browser E2E. Needs window.__WY_FIX (fixtures.json) and
// optional window.__WY_OPT {connected:false, delay:ms, fail:["api_get path prefix"]} set before it.
(() => {
  const F = window.__WY_FIX;
  const O = window.__WY_OPT || {};
const S = (window.__WY_STORE = window.__WY_STORE || {});  if (O.settings) S["app.settings"] = JSON.stringify(O.settings);  if (O.store) Object.assign(S, O.store);
  const log = (window.__invokeLog = []);
  window.__unmocked = [];
  const err = (key) => ({ code: "mock", key });
  const page = (items, q, per) => {
    const p = Math.max(1, +(q.get("page") || 1));
    const n = per || +(q.get("per_page") || 20);
    return { items: items.slice((p - 1) * n, p * n), total: items.length, pages: Math.max(1, Math.ceil(items.length / n)) };
  };
  const has = (v, s) => !s || String(v || "").toLowerCase().includes(s.toLowerCase());
  function get(path) {
    const u = new URL("http://x/" + path.replace(/^\/+/, ""));
    const q = u.searchParams;
    const p = u.pathname.replace(/^\/wpyar\/v1\/?/, "").replace(/\/+$/, "");
    const search = q.get("search") || q.get("s") || "";
    let m;
    if (p === "dashboard") { if (!O.noWoo) return F["dashboard.DEMO"]; const { woocommerce, ...rest } = F["dashboard.DEMO"]; return rest; }
    if (p === "events") return F["dashboard.DEMO_EVENTS"];
    if (p === "site") return O.noLogo ? { name: "Mock Plumbing", url: "https://example.test/" } : { name: "Mock Plumbing", logo: "https://example.test/logo.png", logo_url: "https://example.test/logo.png", logo_hash: "mockhash1", url: "https://example.test/" };
    if (p === "site/logo") {
      if (O.noLogo) throw err("err.unknown");
      const svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 64 64'><rect width='64' height='64' fill='#2563eb'/><circle cx='32' cy='32' r='16' fill='#fff'/></svg>";
      return { hash: "mockhash1", logo_url: "https://example.test/logo.png", data_uri: "data:image/svg+xml;base64," + btoa(svg) };
    }
    if (p === "brand" || p === "app-config" || p === "health") return {};
    if (p === "work/summary") return {"checklists":{"total_items":6,"done_items":4},"invoices":{"unpaid_count":1,"unpaid_total":1500,"currency":"USD"},"rev":"demo"};
    if (p === "work/checklists") return {"checklists":[{"id":1,"title":"Website launch","items":[{"id":11,"title":"Design approved","note":"","done":true,"done_at":"2026-12-19T09:30:00Z"},{"id":12,"title":"Pages written","note":"Home, About, Contact","done":true,"done_at":"2026-12-19T15:10:00Z"},{"id":13,"title":"Contact form tested","note":"","done":true,"done_at":"2026-12-20T08:05:00Z"},{"id":14,"title":"Go live","note":"","done":false}]},{"id":2,"title":"SEO basics","items":[{"id":21,"title":"Titles and descriptions","note":"","done":true,"done_at":"2026-12-20T10:40:00Z"},{"id":22,"title":"Sitemap submitted","note":"","done":false}]}]};
    if (p === "work/timeline") return {"items":[{"id":21,"title":"Titles and descriptions","checklist":"SEO basics","done_at":"2026-12-20T10:40:00Z"},{"id":13,"title":"Contact form tested","checklist":"Website launch","done_at":"2026-12-20T08:05:00Z"},{"id":12,"title":"Pages written","checklist":"Website launch","done_at":"2026-12-19T15:10:00Z"},{"id":11,"title":"Design approved","checklist":"Website launch","done_at":"2026-12-19T09:30:00Z"}]};
    if (p === "work/invoices") return {"invoices":[{"id":1,"number":"INV-0002","title":"Website build, part 2","status":"sent","currency":"USD","total":1500,"issued_at":"2026-12-18","due_at":"2026-12-30"},{"id":2,"number":"INV-0001","title":"Website build, part 1","status":"paid","currency":"USD","total":1200,"issued_at":"2026-12-01","due_at":"2026-12-10"}]};
    if (p === "posts") {
      const st = q.get("status");
      const all = F["posts.DEMO"].items.filter((x) => (!st || st === "all" || st === "any" || x.status === st) && has(x.title, search));
      return page(all, q, 20);
    }
    if ((m = p.match(/^posts\/(\d+)$/))) {
      const x = F["posts.DEMO"].items.find((i) => i.id === +m[1]);
      return x ? { ...x, content: "<p>Body of " + x.title + "</p>", categories: [], tags: [] } : null;
    }
    if (p === "categories") return { items: [{ id: 1, name: "General" }] };
    if (p === "media") return F["manage.DEMO_MEDIA"];
    if (p === "comments") return F["comments"];
    if (p === "forms/messages") return F["messages"];
    if (p === "products/categories") return F["shopmore.DEMO_CATEGORIES"];
    if ((m = p.match(/^products\/(\d+)\/variations$/))) return F["shopmore.DEMO_VARIATIONS"];
    if ((m = p.match(/^products\/(\d+)$/))) return { ...F["shopmore.DEMO_PRODUCT_FULL"], id: +m[1], type: +m[1] === 32 ? "variable" : "simple" };
    if (p === "customers") {
      const all = F["shopmore.DEMO_CUSTOMERS"].items.filter((x) => has(x.name + " " + x.email, search));
      return page(all, q, 20);
    }
    if ((m = p.match(/^customers\/(\d+)$/))) return { ...F["shopmore.DEMO_CUSTOMER"], id: +m[1] };
    if (p === "coupons") return F["shopmore.DEMO_COUPONS"];
    if (p === "reports/sales") return { ...F["shopmore.DEMO_SALES"], period: q.get("period") || "week" };
    if (p === "reports/top-products") return F["shopmore.DEMO_TOP"];
    if (p === "products") {
      const stock = q.get("stock");
      const all = F["shop.DEMO_PRODUCTS"].items.filter((x) => has(x.name + " " + x.sku, search) && (!stock || stock === "all" || (stock === "out" ? x.stock_status === "outofstock" : stock === "low" ? x.stock <= 3 : true)));
      return { ...page(all, q, 20) };
    }
    if (p === "orders") {
      const st = q.get("status");
      const all = F["shop.DEMO_ORDERS"].items.filter((x) => (!st || st === "all" || st === "any" || x.status === st) && has(x.number + " " + x.customer, search));
      return page(all, q, 20);
    }
    if ((m = p.match(/^orders\/(\d+)\/notes$/))) return F["shop.DEMO_NOTES"] || { items: [] };
    if ((m = p.match(/^orders\/(\d+)$/))) return { ...F["shop.DEMO_ORDER"], id: +m[1], number: m[1] };
    return undefined;
  }
  function handle(cmd, a) {
    switch (cmd) {
      case "session": return O.connected === false ? null : { site: F.sites[0].site, name: F.sites[0].name };
      case "sites": return O.connected === false ? [] : F.sites;
      case "api_get": {
        if ((O.fail || []).some((f) => a.path.includes(f))) throw err(O.failKey || "err.offline");
        const d = get(a.path);
        if (d === undefined) { window.__unmocked.push(a.path); throw err("err.unknown"); }
        return { data: d };
      }
      case "api_send": return { data: { ok: true, id: 999 } };
case "secret_get": { const v = window.__WY_STORE[a.key]; return v === undefined ? null : v; }      case "secret_set": window.__WY_STORE[a.key] = a.value; return null;      case "secret_remove": delete window.__WY_STORE[a.key]; return null;      case "switch_site": case "disconnect": case "site_remove": return null;
      case "connect_qr": case "connect_direct": case "connect_code": case "connect_browser": return { status: "ok" };
      case "biometric_status": throw err("err.unknown");
      case "plugin:barcode-scanner|request_permissions": return O.camera || "granted";
      case "plugin:barcode-scanner|scan": if (O.scanFail) throw err("err.camera"); return { content: "wpyar://pair?x=1" };
      default: return {};
    }
  }
  // Camera for the in-app QR scanner (glue.js qrScan = getUserMedia + BarcodeDetector). Options:
  // camera "denied" (permission refused) or "none" (no camera API); scanFail = the frame shows no QR.
  if (O.camera === "none") {
    Object.defineProperty(navigator, "mediaDevices", { value: undefined, configurable: true });
  } else {
    const gum = O.camera === "denied"
      ? () => Promise.reject(Object.assign(new Error("Permission denied"), { name: "NotAllowedError" }))
      : () => {
          const c = document.createElement("canvas");
          c.width = c.height = 64;
          const x = c.getContext("2d");
          const paint = () => { x.fillStyle = "#" + ((Math.random() * 0xffffff) | 0).toString(16).padStart(6, "0"); x.fillRect(0, 0, 64, 64); };
          paint();
          setInterval(paint, 100);
          return Promise.resolve(c.captureStream(10));
        };
    Object.defineProperty(navigator, "mediaDevices", { value: { getUserMedia: gum }, configurable: true });
    window.BarcodeDetector = class { async detect() { return O.scanFail ? [] : [{ rawValue: "wpyar://pair?x=1" }]; } };
  }
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
    transformCallback: () => 0,
    invoke(cmd, args) {
      log.push({ cmd, args });
      return new Promise((res, rej) => setTimeout(() => { try { res(handle(cmd, args || {})); } catch (e) { rej(e); } }, O.delay || 0));
    },
  };
})();
