/* ZeonYar service worker: precache the shell, cache-first for assets, never cache the REST API. */
const VERSION = "zeonyar-v1";
const SHELL = ["./", "./index.html", "./manifest.webmanifest", "./icon-192.png", "./icon-512.png", "./web-shim.js"];

self.addEventListener("install", (e) => {
  e.waitUntil(
    caches.open(VERSION).then(async (c) => {
      await c.addAll(SHELL);
      try {
        // Precache the hashed bundle files referenced by the page.
        const html = await (await fetch("./index.html", { cache: "no-store" })).text();
        const urls = new Set();
        for (const m of html.matchAll(/(?:href|src)=["']([^"':#?]+\.(?:js|wasm|css))["']/g)) urls.add(m[1]);
        for (const m of html.matchAll(/["']\.\/([^"']+\.(?:js|wasm))["']/g)) urls.add("./" + m[1]);
        await Promise.all([...urls].map((u) => c.add(u).catch(() => {})));
      } catch (_) {}
    }).then(() => self.skipWaiting())
  );
});

self.addEventListener("activate", (e) => {
  e.waitUntil(
    caches.keys().then((ks) => Promise.all(ks.filter((k) => k !== VERSION).map((k) => caches.delete(k)))).then(() => self.clients.claim())
  );
});

self.addEventListener("fetch", (e) => {
  const req = e.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== location.origin) return;
  // Network only for the site REST API (both permalink styles).
  if (url.pathname.indexOf("/wp-json/") >= 0 || url.searchParams.has("rest_route")) return;
  if (url.pathname.indexOf(new URL("./", location.href).pathname) !== 0) return;
  if (req.mode === "navigate") {
    e.respondWith(fetch(req).catch(() => caches.match("./index.html")));
    return;
  }
  e.respondWith(
    caches.match(req).then((hit) => hit || fetch(req).then((r) => {
      if (r.ok) { const copy = r.clone(); caches.open(VERSION).then((c) => c.put(req, copy)); }
      return r;
    }))
  );
});
