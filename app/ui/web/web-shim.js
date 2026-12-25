/* ZeonYar web shim: gives the Tauri UI a browser backend (PWA mode).
   Defines window.__TAURI_INTERNALS__.invoke ONLY when no native bridge exists, so the
   same bundle runs in Tauri (shim is a no-op) and in a browser served by the plugin. */
(function () {
  "use strict";
  var W = window;
  if (W.__TAURI_INTERNALS__ && typeof W.__TAURI_INTERNALS__.invoke === "function") return;

  var UA = navigator.userAgent || "";
  var IS_IOS = /iPad|iPhone|iPod/.test(UA) || (/Macintosh/.test(UA) && (navigator.maxTouchPoints || 0) > 1);
  function standalone() {
    try {
      return (W.matchMedia && W.matchMedia("(display-mode: standalone)").matches) || navigator.standalone === true;
    } catch (e) { return false; }
  }
  var qs = new URLSearchParams(location.search);
  // The site this app is served from: everything before "/wpyar-app/" (or the origin when served at the root).
  var SITE = (location.origin + location.pathname.replace(/\/wpyar-app\/.*$/, "").replace(/\/index\.html$/, "")).replace(/\/+$/, "");

  W.__wyPwa = {
    site: SITE,
    isIos: IS_IOS,
    isStandalone: standalone(),
    needsInstall: IS_IOS && !standalone() && !qs.has("noinstall"),
  };

  /* ---------- errors ---------- */
  function err(code) {
    var e = { code: code, key: "err." + code };
    return e;
  }
  function fromHttp(status, body, path) {
    var c = body && typeof body === "object" ? body.code : "";
    if (c === "wpyar_code_expired" || c === "wpyar_bad_code") return err("code_expired");
    if (status === 404 && path && path.indexOf("wpyar/v1") >= 0) return err("no_plugin");
    if (status === 401) return err("revoked");
    if (status === 403) return err("no_permission");
    if (status === 404) return err("not_found");
    if (status === 429) return err("too_many");
    if (status === 408 || status === 504) return err("timeout");
    if (status >= 500) return err("server");
    return err("unknown");
  }

  /* ---------- storage: IndexedDB key/value (localStorage fallback in memory) ---------- */
  var dbp = null;
  var mem = {};
  function db() {
    if (dbp) return dbp;
    dbp = new Promise(function (res) {
      try {
        var r = indexedDB.open("zeoyar", 1); // old name kept on purpose: renaming would drop saved sites
        r.onupgradeneeded = function () { r.result.createObjectStore("kv"); };
        r.onsuccess = function () { res(r.result); };
        r.onerror = function () { res(null); };
      } catch (e) { res(null); }
    });
    return dbp;
  }
  function kvGet(k) {
    return db().then(function (d) {
      if (!d) return mem[k] === undefined ? null : mem[k];
      return new Promise(function (res) {
        var q = d.transaction("kv").objectStore("kv").get(k);
        q.onsuccess = function () { res(q.result === undefined ? null : q.result); };
        q.onerror = function () { res(null); };
      });
    });
  }
  function kvSet(k, v) {
    return db().then(function (d) {
      if (!d) { mem[k] = v; return; }
      return new Promise(function (res) {
        var tx = d.transaction("kv", "readwrite");
        tx.objectStore("kv").put(v, k);
        tx.oncomplete = tx.onerror = tx.onabort = function () { res(); };
      });
    });
  }
  function kvDel(k) {
    return db().then(function (d) {
      if (!d) { delete mem[k]; return; }
      return new Promise(function (res) {
        var tx = d.transaction("kv", "readwrite");
        tx.objectStore("kv").delete(k);
        tx.oncomplete = tx.onerror = tx.onabort = function () { res(); };
      });
    });
  }
  function kvClearPrefix(p) {
    return db().then(function (d) {
      if (!d) { Object.keys(mem).forEach(function (k) { if (k.indexOf(p) === 0) delete mem[k]; }); return; }
      return new Promise(function (res) {
        var tx = d.transaction("kv", "readwrite");
        var st = tx.objectStore("kv");
        var c = st.openCursor();
        c.onsuccess = function () {
          var cur = c.result;
          if (cur) { if (String(cur.key).indexOf(p) === 0) cur.delete(); cur.continue(); }
        };
        tx.oncomplete = tx.onerror = tx.onabort = function () { res(); };
      });
    });
  }
  try { if (navigator.storage && navigator.storage.persist) navigator.storage.persist(); } catch (e) {}

  /* ---------- pairing helpers (ported from app/core pairing.rs) ---------- */
  function normaliseCode(s) {
    var m = { "۰": 0, "۱": 1, "۲": 2, "۳": 3, "۴": 4, "۵": 5, "۶": 6, "۷": 7, "۸": 8, "۹": 9,
              "٠": 0, "١": 1, "٢": 2, "٣": 3, "٤": 4, "٥": 5, "٦": 6, "٧": 7, "٨": 8, "٩": 9 };
    return String(s || "").replace(/[\s-]/g, "").replace(/[۰-۹٠-٩]/g, function (c) { return String(m[c]); });
  }
  function validCode(c) { return /^[A-Za-z0-9]{6,32}$/.test(c); }
  function parseQr(text) {
    var t = String(text || "").trim();
    if (t.charAt(0) !== "{") throw err("bad_qr");
    var o;
    try { o = JSON.parse(t); } catch (e) { throw err("bad_qr"); }
    if (!o || typeof o !== "object" || o.v === undefined || !o.site || !o.api || !o.code) throw err("bad_qr");
    if (!/^https?:\/\//i.test(o.site) || !/^https?:\/\//i.test(o.api)) throw err("bad_qr");
    var code = normaliseCode(o.code);
    if (!validCode(code)) throw err("bad_qr");
    return { site: String(o.site).replace(/\/+$/, ""), code: code };
  }
  function sameSite(s) {
    var v = String(s || "").trim().replace(/\/+$/, "");
    if (!v) return true;
    if (/\s/.test(v)) throw err("not_wp");
    if (!/^[a-z][a-z0-9+.-]*:\/\//i.test(v)) v = "https://" + v;
    try {
      var a = new URL(v), b = new URL(SITE);
      return a.host.toLowerCase() === b.host.toLowerCase() && a.pathname.replace(/\/+$/, "") === b.pathname.replace(/\/+$/, "");
    } catch (e) { return false; }
  }

  /* ---------- REST ---------- */
  var plain = null; // null = unknown, false = /wp-json, true = ?rest_route=
  function restUrl(path, forcePlain) {
    var p = String(path || "");
    if (p.charAt(0) !== "/") p = "/" + p;
    if (p.indexOf("://") >= 0 || p.indexOf("..") >= 0) throw err("unknown");
    var usePlain = forcePlain === undefined ? plain === true : forcePlain;
    if (!usePlain) return SITE + "/wp-json" + p;
    var i = p.indexOf("?");
    var route = i < 0 ? p : p.slice(0, i);
    var q = i < 0 ? "" : "&" + p.slice(i + 1);
    return SITE + "/?rest_route=" + route + q;
  }
  function netFetch(url, opt) {
    var ctl = typeof AbortController !== "undefined" ? new AbortController() : null;
    var timer = ctl ? setTimeout(function () { ctl.abort(); }, 30000) : 0;
    opt = opt || {};
    if (ctl) opt.signal = ctl.signal;
    opt.credentials = "omit";
    return fetch(url, opt).then(function (r) { clearTimeout(timer); return r; }, function (e) {
      clearTimeout(timer);
      throw err(e && e.name === "AbortError" ? "timeout" : "offline");
    });
  }
  function readJson(r) {
    return r.text().then(function (t) { try { return JSON.parse(t); } catch (e) { return null; } });
  }
  function probe() {
    if (plain !== null) return Promise.resolve();
    return netFetch(SITE + "/wp-json/", { headers: { Accept: "application/json" } }).then(function (r) {
      return readJson(r).then(function (j) {
        if (r.status === 200 && j && j.namespaces) { plain = false; return; }
        if (r.status === 401 || r.status === 403) throw err("rest_off");
        if (r.status >= 500) throw err("server");
        return netFetch(SITE + "/?rest_route=/", { headers: { Accept: "application/json" } }).then(function (r2) {
          return readJson(r2).then(function (j2) {
            if (r2.status === 200 && j2 && j2.namespaces) { plain = true; return; }
            if (r2.status === 401 || r2.status === 403) throw err("rest_off");
            if (r2.status === 404 && j2 && j2.code === "rest_no_route") throw err("rest_off");
            throw err("not_wp");
          });
        });
      });
    });
  }
  function authedRaw(method, path, bodyInit, headers) {
    return kvGet("session").then(function (s) {
      if (!s || !s.token) throw err("revoked");
      return probe().then(function () {
        var h = Object.assign({ Accept: "application/json", Authorization: "Bearer " + s.token }, headers || {});
        return netFetch(restUrl(path), { method: method, headers: h, body: bodyInit });
      });
    });
  }
  function apiGet(path) {
    return authedRaw("GET", path).then(function (r) {
      return readJson(r).then(function (j) {
        if (r.status < 200 || r.status >= 300) throw fromHttp(r.status, j, path);
        return kvSet("snap:" + path, j).then(function () { return { data: j, cached: false }; });
      });
    }).catch(function (e) {
      if (e && (e.code === "offline" || e.code === "timeout")) {
        return kvGet("snap:" + path).then(function (c) {
          if (c === null) throw e;
          return { data: c, cached: true };
        });
      }
      throw e;
    });
  }
  function apiSend(method, path, body) {
    var m = String(method || "").toUpperCase();
    if (m !== "POST" && m !== "PUT" && m !== "DELETE") return Promise.reject(err("unknown"));
    var has = body !== undefined && body !== null;
    return authedRaw(m, path, has ? JSON.stringify(body) : undefined, has ? { "Content-Type": "application/json" } : {}).then(function (r) {
      return readJson(r).then(function (j) {
        if (r.status < 200 || r.status >= 300) throw fromHttp(r.status, j, path);
        return j;
      });
    });
  }
  function b64ToBlob(b64, mime) {
    var bin = atob(b64), n = bin.length, u = new Uint8Array(n);
    for (var i = 0; i < n; i++) u[i] = bin.charCodeAt(i);
    return new Blob([u], { type: mime || "application/octet-stream" });
  }
  function apiUpload(a) {
    var fd = new FormData();
    fd.append("file", b64ToBlob(a.data, a.mime), a.filename || "file");
    return authedRaw("POST", "/wpyar/v1/media", fd).then(function (r) {
      return readJson(r).then(function (j) {
        if (r.status < 200 || r.status >= 300) throw fromHttp(r.status, j, "/wpyar/v1/media");
        return j;
      });
    });
  }

  function exchange(code, deviceName) {
    return probe().then(function () {
      return netFetch(restUrl("/wpyar/v1/pair"), {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "application/json" },
        body: JSON.stringify({ code: code, device_name: String(deviceName || "Web app").slice(0, 60), platform: IS_IOS ? "ios" : "other" }),
      });
    }).then(function (r) {
      return readJson(r).then(function (j) {
        if (r.status === 200 && j && j.token) {
          var name = (j.site && j.site.name) || SITE.replace(/^https?:\/\//, "");
          var s = { site: SITE, name: name, token: j.token };
          return kvSet("session", s).then(function () { return dto(s); });
        }
        if (r.status === 403) throw err("code_expired");
        if (r.status === 429) throw err("too_many");
        if (r.status === 404) throw err("no_plugin");
        throw fromHttp(r.status, j, "/wpyar/v1/pair");
      });
    });
  }
  function dto(s) { return { site: s.site, name: s.name, status: "done", url: "" }; }

  function connectCode(site, code, deviceName) {
    if (!sameSite(site)) return Promise.reject(err("not_wp"));
    var c = normaliseCode(code);
    if (!validCode(c)) return Promise.reject(err("code_expired"));
    return exchange(c, deviceName);
  }

  /* ---------- sites (one site per origin) ---------- */
  function siteMeta() { return kvGet("meta").then(function (m) { return m || {}; }); }
  function sitesList() {
    return kvGet("session").then(function (s) {
      if (!s) return [];
      return siteMeta().then(function (m) {
        return [{ site: s.site, name: m.name || s.name, active: true, color: m.color || null, icon: m.icon || null, logo: m.logo || null }];
      });
    });
  }
  function wipe() {
    return Promise.all([kvDel("session"), kvDel("meta"), kvClearPrefix("snap:"), kvDel("evlast")]);
  }

  /* ---------- notifications stand-ins: poll events while in the foreground ---------- */
  var badge = 0, pollTimer = 0;
  function setBadge(n) {
    badge = n;
    try { document.title = (n > 0 ? "(" + n + ") " : "") + "ZeonYar"; } catch (e) {}
    try {
      if (n > 0 && navigator.setAppBadge) navigator.setAppBadge(n);
      else if (navigator.clearAppBadge) navigator.clearAppBadge();
    } catch (e) {}
    try { document.dispatchEvent(new CustomEvent("zeonyar-badge", { detail: n })); } catch (e) {}
  }
  function pollEvents() {
    return kvGet("session").then(function (s) {
      if (!s) return;
      return kvGet("evlast").then(function (last) {
        var first = last === null;
        return authedRaw("GET", "/wpyar/v1/events?since=" + (first ? 0 : last)).then(function (r) {
          return readJson(r).then(function (j) {
            if (r.status !== 200 || !j) return;
            var evs = Array.isArray(j.events) ? j.events : [];
            var next = typeof j.next === "number" ? j.next : last || 0;
            return kvSet("evlast", next).then(function () {
              // First run only records the cursor, so old history never shows as unread.
              if (!first && evs.length) setBadge(badge + evs.length);
              if (document.visibilityState === "visible" && badge && !document.hidden) { /* in-app badge stays until opened */ }
            });
          });
        });
      });
    }).catch(function () {});
  }
  function startPolling() {
    if (pollTimer) return;
    pollTimer = setInterval(function () { if (document.visibilityState === "visible") pollEvents(); }, 25000);
    document.addEventListener("visibilitychange", function () { if (document.visibilityState === "visible") pollEvents(); });
    pollEvents();
  }
  W.__wyPwa.pollEvents = pollEvents;
  W.__wyPwa.clearBadge = function () { setBadge(0); };

  /* ---------- logs ---------- */
  var logs = [];
  function note(m) { logs.push(new Date().toISOString() + " " + m); if (logs.length > 200) logs.shift(); }
  W.addEventListener("error", function (e) { note("error " + (e && e.message)); });
  W.addEventListener("unhandledrejection", function () { note("unhandledrejection"); });

  function b64Text(s) {
    var u = new TextEncoder().encode(s), bin = "";
    for (var i = 0; i < u.length; i++) bin += String.fromCharCode(u[i]);
    return btoa(bin);
  }

  /* ---------- invoke ---------- */
  var DENY = /^(session\.|site:|sites\.)/;
  function handle(cmd, a) {
    a = a || {};
    switch (cmd) {
      case "log_panic": note("panic " + (a.msg || a.message || "")); return null;
      case "session":
        return kvGet("session").then(function (s) { return s ? dto(s) : null; });
      case "sites": return sitesList();
      case "switch_site":
        return kvGet("session").then(function (s) { if (!s) throw err("not_found"); return dto(s); });
      case "disconnect": return wipe().then(function () { return null; });
      case "site_remove": return wipe().then(function () { return null; });
      case "site_update":
        return siteMeta().then(function (m) {
          if (a.name) m.name = a.name;
          m.color = a.color === undefined ? m.color : a.color;
          m.icon = a.icon === undefined ? m.icon : a.icon;
          return kvSet("meta", m);
        }).then(function () { return null; });
      case "site_logo":
        return siteMeta().then(function (m) { m.logo = a.data || null; return kvSet("meta", m); }).then(function () { return null; });
      case "connect_code": return connectCode(a.site, a.code, a.deviceName);
      case "connect_qr":
        try {
          var q = parseQr(a.text);
          if (!sameSite(q.site)) return Promise.reject(err("not_wp"));
          return exchange(q.code, a.deviceName);
        } catch (e) { return Promise.reject(e); }
      case "connect_direct":
      case "connect_browser": return Promise.reject(err("unknown"));
      case "api_get": return apiGet(a.path);
      case "api_send": return apiSend(a.method, a.path, a.body);
      case "api_upload": return apiUpload(a);
      case "http_send": {
        var r0 = a.req || a;
        var u = String(r0.url || "");
        if (u.indexOf(SITE) !== 0) return Promise.reject(err("not_https"));
        var hd = {};
        (r0.headers || []).forEach(function (p) { hd[p[0]] = p[1]; });
        return netFetch(u, { method: r0.method || "GET", headers: hd, body: r0.body || undefined }).then(function (r) {
          return r.text().then(function (t) {
            var hs = []; r.headers.forEach(function (v, k) { hs.push([k, v]); });
            return { status: r.status, headers: hs, body: t };
          });
        });
      }
      case "secret_get":
        if (DENY.test(String(a.key || ""))) return null;
        return kvGet("secret:" + a.key);
      case "secret_set":
        if (DENY.test(String(a.key || ""))) return null;
        return kvSet("secret:" + a.key, a.value).then(function () { return null; });
      case "secret_remove":
        if (DENY.test(String(a.key || ""))) return null;
        return kvDel("secret:" + a.key).then(function () { return null; });
      case "cache_load": return kvGet("cache:" + (a.key || "")).then(function (v) { return v; });
      case "cache_save": return kvSet("cache:" + (a.key || ""), a.value === undefined ? a.data : a.value).then(function () { return null; });
      case "biometric_status": return { available: false, enabled: false };
      case "biometric_auth": return Promise.reject(err("unknown"));
      case "notify_sync":
      case "notify_status":
      case "notify_permission":
      case "notify_open":
      case "notify_launch": return { supported: false };
      case "notify_poll_now": return pollEvents().then(function () { return { supported: false }; });
      case "plugin_package": return Promise.reject(err("unknown"));
      case "export_logs": {
        var txt = "ZeonYar web app log\n" + logs.join("\n") + "\n";
        var name = "zeonyar-log.txt";
        try {
          var url = URL.createObjectURL(new Blob([txt], { type: "text/plain" }));
          var el = document.createElement("a");
          el.href = url; el.download = name; document.body.appendChild(el); el.click(); el.remove();
          setTimeout(function () { URL.revokeObjectURL(url); }, 4000);
        } catch (e) {}
        return { name: name, path: name, b64: b64Text(txt) };
      }
      case "plugin:barcode-scanner|request_permissions":
      case "plugin:barcode-scanner|check_permissions": return "granted";
      case "plugin:opener|open_url":
        try { W.open(a.url, "_blank", "noopener"); return null; } catch (e) { return Promise.reject(err("unknown")); }
      default:
        if (String(cmd).indexOf("plugin:") === 0) return null;
        return Promise.reject(err("unknown"));
    }
  }

  W.__TAURI_INTERNALS__ = {
    invoke: function (cmd, args) {
      try {
        return Promise.resolve(handle(cmd, args));
      } catch (e) {
        return Promise.reject(e && e.key ? e : err("unknown"));
      }
    },
    transformCallback: function () { return 0; },
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
  };

  /* ---------- pairing hint: ?pair=CODE -> short-lived cookie (Safari and the Home Screen app may or may not share it) ---------- */
  var BASE_PATH = (function () {
    var m = location.pathname.match(/^(.*\/wpyar-app\/)/);
    return m ? m[1] : "/";
  })();
  function pairFromUrl() {
    var c = normaliseCode(qs.get("pair") || "");
    return validCode(c) ? c : "";
  }
  function pairFromCookie() {
    var m = document.cookie.match(/(?:^|;\s*)wy_pair=([A-Za-z0-9]{6,32})/);
    return m ? m[1] : "";
  }
  function savePair(c) {
    try { document.cookie = "wy_pair=" + c + "; max-age=600; path=" + BASE_PATH + "; SameSite=Lax" + (location.protocol === "https:" ? "; Secure" : ""); } catch (e) {}
  }
  function clearPair() {
    try { document.cookie = "wy_pair=; max-age=0; path=" + BASE_PATH; } catch (e) {}
  }
  var PAIR = pairFromUrl();
  if (PAIR) savePair(PAIR); else PAIR = pairFromCookie();
  W.__wyPwa.pair = PAIR;

  /* ---------- environment for the guided install ---------- */
  var IS_IPAD = /iPad/.test(UA) || (/Macintosh/.test(UA) && (navigator.maxTouchPoints || 0) > 1);
  var IN_APP = IS_IOS && (/FBAN|FBAV|Instagram|Line\/|Twitter|Telegram|MicroMessenger|GSA\/|Snapchat|LinkedInApp|Pinterest|TikTok|musical_ly/i.test(UA) || !/Safari\//.test(UA));
  var BROWSER = /CriOS/.test(UA) ? "chrome" : /FxiOS/.test(UA) ? "firefox" : /EdgiOS/.test(UA) ? "edge" : /OPiOS/.test(UA) ? "opera" : "safari";
  W.__wyPwa.env = { ipad: IS_IPAD, inApp: IN_APP, browser: BROWSER };

  var SVG_SHARE = '<svg viewBox="0 0 48 48" width="40" height="40" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M24 30V6M15 14l9-9 9 9"/><path d="M14 20h-2a4 4 0 0 0-4 4v14a4 4 0 0 0 4 4h24a4 4 0 0 0 4-4V24a4 4 0 0 0-4-4h-2"/></svg>';
  var SVG_ADD = '<svg viewBox="0 0 48 48" width="40" height="40" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="7" y="7" width="34" height="34" rx="8"/><path d="M24 16v16M16 24h16"/></svg>';
  var SVG_APP = '<svg viewBox="0 0 48 48" width="40" height="40" aria-hidden="true"><rect x="7" y="7" width="34" height="34" rx="9" fill="#ef7828"/><path d="M17 17h14l-14 14h14" fill="none" stroke="#fff" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  var SVG_ARROW = '<svg viewBox="0 0 24 24" width="28" height="28" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 4v15M6 13l6 6 6-6"/></svg>';

  function esc(s) { return String(s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }

  function copyText(text, done) {
    function fallback() {
      var ta = document.createElement("textarea");
      ta.value = text; ta.setAttribute("readonly", ""); ta.style.cssText = "position:fixed;opacity:0;inset-block-start:0";
      document.body.appendChild(ta); ta.select();
      var ok = false; try { ok = document.execCommand("copy"); } catch (e) {}
      ta.remove(); done(ok);
    }
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(text).then(function () { done(true); }, fallback);
      else fallback();
    } catch (e) { fallback(); }
  }

  function installScreen() {
    var o = document.createElement("div");
    o.id = "wy-install";
    o.setAttribute("dir", "rtl");
    o.setAttribute("lang", "fa");
    o.setAttribute("role", "dialog");
    o.setAttribute("aria-modal", "true");
    var css = document.createElement("style");
    css.textContent =
      "#wy-install{position:fixed;inset:0;z-index:100;overflow:auto;background:#1d2327;color:#fff;" +
      "font-family:var(--wy-font,system-ui,-apple-system,sans-serif);display:grid;place-items:center;" +
      "padding:calc(24px + env(safe-area-inset-top,0px)) 20px calc(24px + env(safe-area-inset-bottom,0px))}" +
      "#wy-install .wy-in{max-inline-size:420px;inline-size:100%;animation:wy-in-up .35s ease both}" +
      "@keyframes wy-in-up{from{opacity:0;transform:translateY(12px)}to{opacity:1;transform:none}}" +
      "@media (prefers-reduced-motion:reduce){#wy-install .wy-in{animation:none}}" +
      "#wy-install h1{font-size:1.5rem;line-height:1.35;margin:0 0 8px;font-weight:700}" +
      "#wy-install p{font-size:.9375rem;line-height:1.7;margin:0 0 16px;color:rgba(255,255,255,.78)}" +
      "#wy-install ol{list-style:none;margin:0 0 16px;padding:0;display:grid;gap:10px}" +
      "#wy-install li{display:flex;gap:14px;align-items:center;background:rgba(255,255,255,.07);" +
      "border-radius:18px;padding:12px 16px;font-size:.9375rem;line-height:1.6}" +
      "#wy-install li .ic{flex:none;inline-size:48px;block-size:48px;border-radius:14px;background:rgba(255,255,255,.1);display:grid;place-items:center;color:#fff}" +
      "#wy-install li b{display:block;font-weight:600}" +
      "#wy-install li small{color:rgba(255,255,255,.62);font-size:.84375rem}" +
      "#wy-install .wy-note{font-size:.84375rem;color:rgba(255,255,255,.62)}" +
      "#wy-install .wy-arrow{display:grid;place-items:center;color:#ef7828;margin:4px 0 12px}" +
      "#wy-install .wy-code{display:inline-block;direction:ltr;font-family:var(--wy-font-mono,monospace);font-size:1.125rem;letter-spacing:.12em;background:rgba(255,255,255,.1);border-radius:12px;padding:6px 12px;margin-inline-start:6px}" +
      "#wy-install button{font:inherit;font-weight:600;color:#fff;background:#ef7828;border:0;border-radius:999px;min-block-size:44px;padding:0 22px;cursor:pointer}" +
      "#wy-install img{inline-size:72px;block-size:72px;border-radius:18px;margin-block-end:16px;display:block}";
    var top = IS_IPAD || BROWSER !== "safari";
    var arrowTop = '<div class="wy-arrow" style="transform:rotate(180deg)">' + SVG_ARROW + "</div>";
    var arrowBottom = '<div class="wy-arrow">' + SVG_ARROW + "</div>";
    var body, steps = "";
    var pairBox = PAIR
      ? '<p>کد اتصال شما: <span class="wy-code">' + esc(PAIR) + '</span><br><span class="wy-note">بعد از نصب، این کد را داخل برنامه وارد کنید (ممکن است خودکار پر شود).</span></p>'
      : "";
    if (IN_APP) {
      body =
        "<h1>این صفحه را در Safari باز کنید</h1>" +
        "<p>برنامه‌های داخلی مثل تلگرام یا اینستاگرام اجازه نصب نمی‌دهند. از منوی صفحه (سه نقطه یا آیکن قطب‌نما) گزینه «Open in Safari» را بزنید، یا لینک را کپی کنید و در Safari باز کنید.</p>" +
        '<p><button type="button" id="wy-copy">کپی لینک</button> <span class="wy-note" id="wy-copied" hidden>کپی شد</span></p>' + pairBox;
    } else {
      var where = top
        ? (BROWSER === "safari" ? "در بالای صفحه" : "کنار نوار آدرس (بالا)")
        : "در نوار پایین صفحه";
      steps =
        "<ol>" +
        '<li><span class="ic">' + SVG_SHARE + "</span><span><b>دکمه اشتراک‌گذاری (Share) را بزنید</b><small>" + where + "</small></span></li>" +
        '<li><span class="ic">' + SVG_ADD + "</span><span><b>گزینه «Add to Home Screen» را انتخاب کنید</b><small>در لیست پایین بیایید و «Add» را بزنید</small></span></li>" +
        '<li><span class="ic">' + SVG_APP + "</span><span><b>برنامه را از آیکن ZeonYar باز کنید</b><small>از صفحه اصلی گوشی</small></span></li>" +
        "</ol>";
      body =
        "<h1>نصب ZeonYar روی آیفون</h1>" +
        "<p>برای استفاده از ZeonYar، اول آن را به صفحه اصلی اضافه کنید." +
        (BROWSER !== "safari" ? " اگر گزینه را پیدا نکردید، همین لینک را در Safari باز کنید." : "") + "</p>" +
        (top ? arrowTop : "") + steps + (top ? "" : arrowBottom) + pairBox +
        '<p class="wy-note">اتصال به سایت داخل خود برنامه نصب‌شده انجام می‌شود، چون آیفون برای برنامه صفحه اصلی حافظه جداگانه می‌دهد. آنجا کد QR را با اسکنر داخل برنامه بخوانید یا کد اتصال را تایپ کنید.</p>';
    }
    o.innerHTML = '<div class="wy-in"><img src="icon-192.png" alt="ZeonYar">' + body + "</div>";
    document.head.appendChild(css);
    document.body.appendChild(o);
    var cb = document.getElementById("wy-copy");
    if (cb) cb.addEventListener("click", function () {
      copyText(location.href, function (ok) {
        var c = document.getElementById("wy-copied");
        if (c) { c.hidden = false; c.textContent = ok ? "کپی شد" : "لینک را دستی کپی کنید"; }
      });
    });
  }

  /* ---------- UI glue: prefill site and pair code on the connect screen ---------- */
  function onReady(fn) {
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", fn);
    else fn();
  }
  function fill(el, v) {
    el.__wyPre = true;
    el.value = v;
    el.dispatchEvent(new Event("input", { bubbles: true }));
  }
  function prefill() {
    var el = document.getElementById("site");
    if (el && !el.value && !el.__wyPre) fill(el, SITE);
    var cd = document.getElementById("code");
    if (cd && PAIR && !cd.value && !cd.__wyPre) fill(cd, PAIR);
  }

  onReady(function () {
    if (W.__wyPwa.needsInstall) { installScreen(); }
    else {
      try { new MutationObserver(prefill).observe(document.body, { childList: true, subtree: true }); } catch (e) {}
      prefill();
      startPolling();
    }
    try {
      if ("serviceWorker" in navigator && (location.protocol === "https:" || location.hostname === "localhost" || location.hostname === "127.0.0.1")) {
        navigator.serviceWorker.register("sw.js").catch(function () {});
      }
    } catch (e) {}
  });
  // A finished pairing consumes the code: drop the hint.
  var _inv = W.__TAURI_INTERNALS__.invoke;
  W.__TAURI_INTERNALS__.invoke = function (cmd, args) {
    var p = _inv(cmd, args);
    if (cmd === "connect_code" || cmd === "connect_qr") p.then(clearPair, function () {});
    return p;
  };
})();
