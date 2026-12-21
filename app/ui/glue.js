// CSP-safe JS glue for the WebView (no eval / new Function: the release CSP forbids it).
// Rust reaches these through window.__wy (see app/ui/src/glue.rs).
(function () {
  // Splash: hide once the app has rendered its first screen (or after 10 s at the latest).
  (function () {
    var done = false;
    function hide() {
      if (done) return; done = true;
      var s = document.getElementById('wy-splash');
      if (!s) return;
      s.classList.add('is-out');
      setTimeout(function () { if (s.parentNode) s.parentNode.removeChild(s); }, 400);
    }
    document.addEventListener('DOMContentLoaded', function () {
      var mo = new MutationObserver(function () {
        if (document.querySelector('.wy-app, #wy-fatal')) { mo.disconnect(); setTimeout(hide, 250); }
      });
      mo.observe(document.body, { childList: true, subtree: true });
      setTimeout(hide, 10000);
    });
  })();
  // Uncaught JS errors: console + native logcat ("panic:" line, tag wpyar). Fire and forget.
  function nativeLog(text) {
    try {
      var t = window.__TAURI_INTERNALS__;
      if (t && t.invoke) { var p = t.invoke('log_panic', { msg: String(text).slice(0, 3000) }); if (p && p.catch) p.catch(function () {}); }
    } catch (e) {}
  }
  window.addEventListener('error', function (e) {
    console.error('[wpyar] window.error', e.message, e.filename, e.lineno);
    nativeLog('js error: ' + e.message + ' at ' + e.filename + ':' + e.lineno + ':' + e.colno + (e.error && e.error.stack ? '\n' + e.error.stack : ''));
  });
  window.addEventListener('unhandledrejection', function (e) {
    console.error('[wpyar] unhandled rejection', String(e.reason));
    nativeLog('js unhandled rejection: ' + String(e.reason) + (e.reason && e.reason.stack ? '\n' + e.reason.stack : ''));
  });
  window.__wy = {
    // Copy text (panic overlay): Clipboard API, else a hidden textarea + execCommand.
    copyText: function (text, btn) {
      function done(ok) { if (btn) { var o = btn.textContent; btn.textContent = ok ? 'Copied' : 'Select the text'; setTimeout(function () { btn.textContent = o; }, 1500); } }
      function fallback() {
        try {
          var ta = document.createElement('textarea'); ta.value = text; ta.style.cssText = 'position:fixed;opacity:0;top:0;left:0';
          document.body.appendChild(ta); ta.focus(); ta.select();
          var ok = document.execCommand('copy'); document.body.removeChild(ta); done(ok);
        } catch (e) { done(false); }
      }
      try {
        if (navigator.clipboard && navigator.clipboard.writeText) { navigator.clipboard.writeText(text).then(function () { done(true); }, fallback); }
        else { fallback(); }
      } catch (e) { fallback(); }
    },
    photoPick: function () {
      return new Promise(function (res, rej) {
        var i = document.createElement('input'); i.type = 'file'; i.accept = 'image/*';
        i.onchange = async function () {
          var f = i.files && i.files[0];
          if (!f) { res(''); return; }
          try { var b = await createImageBitmap(f); window.__wyPhoto = { b: b, n: f.name }; res(JSON.stringify({ w: b.width, h: b.height, name: f.name })); }
          catch (e) { rej('err.unknown'); }
        };
        i.oncancel = function () { res(''); };
        i.click();
      });
    },
    photoEncode: function (w, h, q) {
      var p = window.__wyPhoto;
      if (!p) { return Promise.reject('err.unknown'); }
      var c = document.createElement('canvas'); c.width = w; c.height = h;
      c.getContext('2d').drawImage(p.b, 0, 0, w, h); window.__wyPhoto = null;
      return new Promise(function (res, rej) {
        c.toBlob(function (bl) {
          if (!bl) { rej('err.unknown'); return; }
          var r = new FileReader();
          r.onload = function () { var s = String(r.result); res(s.slice(s.indexOf(',') + 1)); };
          r.readAsDataURL(bl);
        }, 'image/jpeg', q);
      });
    },
    /* Chat: generic file picker. Resolves '' on cancel, else JSON {name,mime,size,b64}; files over
       `maxBytes` come back with size only (b64 empty) so the app can explain without reading them. */
    filePick: function (maxBytes) {
      return new Promise(function (res, rej) {
        var i = document.createElement('input'); i.type = 'file';
        i.onchange = function () {
          var f = i.files && i.files[0];
          if (!f) { res(''); return; }
          var info = { name: f.name, mime: f.type || 'application/octet-stream', size: f.size, b64: '' };
          if (f.size === 0 || f.size > maxBytes) { res(JSON.stringify(info)); return; }
          var r = new FileReader();
          r.onload = function () { var s = String(r.result); info.b64 = s.slice(s.indexOf(',') + 1); res(JSON.stringify(info)); };
          r.onerror = function () { rej('chat.err.pick'); };
          r.readAsDataURL(f);
        };
        i.oncancel = function () { res(''); };
        i.click();
      });
    },
    /* Chat: hand a downloaded attachment to the system share sheet. 'shared' or '' when unsupported. */
    shareFile: async function (b64, name, mime) {
      try {
        var bin = atob(b64), n = bin.length, u = new Uint8Array(n);
        for (var k = 0; k < n; k++) { u[k] = bin.charCodeAt(k); }
        var f = new File([u], name, { type: mime || 'application/octet-stream' });
        if (navigator.canShare && navigator.canShare({ files: [f] })) { await navigator.share({ files: [f], title: name }); return 'shared'; }
      } catch (e) { /* cancelled or unsupported */ }
      return '';
    },
    /* Chat: long press on a bubble (any element with data-mid inside #id) calls cb(mid). */
    bindHold: function (id, cb) {
      var root = document.getElementById(id);
      if (!root || root.__wyHold) { return; }
      root.__wyHold = true;
      var timer = 0, sx = 0, sy = 0;
      function stop() { if (timer) { clearTimeout(timer); timer = 0; } }
      function hit(e) { return e.target && e.target.closest ? e.target.closest('[data-mid]') : null; }
      root.addEventListener('touchstart', function (e) {
        var el = hit(e); if (!el || !e.touches[0]) { return; }
        sx = e.touches[0].clientX; sy = e.touches[0].clientY; stop();
        timer = setTimeout(function () { timer = 0; try { navigator.vibrate && navigator.vibrate(12); } catch (x) { /* none */ } cb(el.getAttribute('data-mid')); }, 450);
      }, { passive: true });
      root.addEventListener('touchmove', function (e) {
        var t = e.touches[0]; if (t && (Math.abs(t.clientX - sx) > 10 || Math.abs(t.clientY - sy) > 10)) { stop(); }
      }, { passive: true });
      root.addEventListener('touchend', stop, { passive: true });
      root.addEventListener('touchcancel', stop, { passive: true });
      root.addEventListener('contextmenu', function (e) { var el = hit(e); if (el) { e.preventDefault(); cb(el.getAttribute('data-mid')); } });
    },
    /* Chat: keep the list pinned to its newest message. */
    scrollEnd: function (id) { var el = document.getElementById(id); if (el) { el.scrollTop = el.scrollHeight; } },
    voiceAvailable: function () { return !!(window.SpeechRecognition || window.webkitSpeechRecognition); },
    voiceListen: function (lang) {
      return new Promise(function (res, rej) {
        var R = window.SpeechRecognition || window.webkitSpeechRecognition;
        if (!R) { rej('err.unknown'); return; }
        var r = new R(); r.lang = lang; r.interimResults = false; r.continuous = false;
        r.onresult = function (e) { res(Array.from(e.results).map(function (x) { return x[0].transcript; }).join(' ').trim()); };
        r.onerror = function () { rej('err.unknown'); };
        r.onend = function () { res(''); };
        try { r.start(); } catch (e) { rej('err.unknown'); }
      });
    },
    share: async function (b64, name) {
      try {
        var bin = atob(b64), u = new Uint8Array(bin.length);
        for (var i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
        var f = new File([u], name, { type: 'application/zip' });
        if (navigator.canShare && navigator.canShare({ files: [f] })) { await navigator.share({ files: [f], title: name }); return 'shared'; }
      } catch (e) { /* fall through */ }
      return '';
    },
    countUp: function () {
      if (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) { return; }
      if (document.documentElement.getAttribute('data-motion') === 'reduce') { return; }
      var FA = '\u06F0\u06F1\u06F2\u06F3\u06F4\u06F5\u06F6\u06F7\u06F8\u06F9';
      var re = /[0-9\u06F0-\u06F9]+(?:[,\u066C][0-9\u06F0-\u06F9]{3})*/;
      document.querySelectorAll('.wy-cu:not([data-cu])').forEach(function (el) {
        el.setAttribute('data-cu', '1');
        if (el.closest('.wy-dash--static') || el.children.length) { return; }
        var txt = el.textContent || '', m = re.exec(txt);
        if (!m) { return; }
        var raw = m[0], fa = /[\u06F0-\u06F9]/.test(raw), sep = raw.indexOf('\u066C') >= 0 ? '\u066C' : (raw.indexOf(',') >= 0 ? ',' : '');
        var digits = raw.replace(/[,\u066C]/g, '').replace(/[\u06F0-\u06F9]/g, function (c) { return String(FA.indexOf(c)); });
        var end = parseInt(digits, 10);
        if (!(end > 1) || end > 1e12) { return; }
        var pre = txt.slice(0, m.index), post = txt.slice(m.index + raw.length), t0 = null;
        function fmt(n) {
          var s = String(n);
          if (sep) { s = s.replace(/\B(?=(\d{3})+(?!\d))/g, sep); }
          if (fa) { s = s.replace(/[0-9]/g, function (c) { return FA.charAt(+c); }); }
          return pre + s + post;
        }
        function step(ts) {
          if (t0 === null) { t0 = ts; }
          var k = Math.min(1, (ts - t0) / 700), e = 1 - Math.pow(1 - k, 3);
          el.textContent = k >= 1 ? txt : fmt(Math.round(end * e));
          if (k < 1) { window.requestAnimationFrame(step); }
        }
        el.textContent = fmt(0);
        window.requestAnimationFrame(step);
      });
    },
    tone: function (tones) {
      var A = window.AudioContext || window.webkitAudioContext;
      if (A) {
        var c = new A();
        tones.forEach(function (t) {
          var o = c.createOscillator(), g = c.createGain();
          o.frequency.value = t[0]; o.connect(g); g.connect(c.destination);
          var s = c.currentTime + t[1];
          g.gain.setValueAtTime(0.0001, s); g.gain.exponentialRampToValueAtTime(0.3, s + 0.02); g.gain.exponentialRampToValueAtTime(0.0001, s + 0.4);
          o.start(s); o.stop(s + 0.45);
        });
      }
      if (navigator.vibrate) { navigator.vibrate(60); }
    }
  };
  // ---- QR scanner (camera + gallery). Decoder: native BarcodeDetector when present, else jsQR
  // (github.com/cozmo/jsQR, Apache-2.0, bundled as /jsQR.js). Overlay styles live in qr.css.
  (function () {
    var IC = {
      close: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>',
      torch: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 2h8l-1 6H9zM9 8h6l-1 6v8h-4v-8z"/></svg>',
      gallery: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="9" cy="10" r="2"/><path d="M21 16l-5-5-9 9"/></svg>'
    };
    var det = null;
    try { if (window.BarcodeDetector) { det = new window.BarcodeDetector({ formats: ['qr_code'] }); } } catch (e) { det = null; }

    async function decode(src, w, h, hard) {
      if (det) {
        try { var r = await det.detect(src); if (r && r.length && r[0].rawValue) { return r[0].rawValue; } } catch (e) { det = null; }
      }
      if (!window.jsQR) { return ''; }
      var c = document.createElement('canvas'); c.width = w; c.height = h;
      var x = c.getContext('2d', { willReadFrequently: true });
      x.drawImage(src, 0, 0, w, h);
      var d = x.getImageData(0, 0, w, h);
      var q = window.jsQR(d.data, w, h, { inversionAttempts: hard ? 'attemptBoth' : 'dontInvert' });
      return (q && q.data) || '';
    }

    async function decodeBitmap(b) {
      var sizes = [1400, 900, 600, 2000];
      for (var i = 0; i < sizes.length; i++) {
        var k = Math.min(1, sizes[i] / Math.max(b.width, b.height));
        var t = await decode(b, Math.round(b.width * k), Math.round(b.height * k), true);
        if (t) { return t; }
        if (k === 1) { break; }
      }
      return '';
    }

    function pickFile() {
      return new Promise(function (res) {
        // Attached (hidden) so Android WebView keeps it alive while the picker activity is open.
        var i = document.createElement('input'); i.type = 'file'; i.accept = 'image/*';
        i.style.cssText = 'position:fixed;left:-9999px;width:1px;height:1px;opacity:0';
        var settled = false;
        function done(f) { if (settled) { return; } settled = true; if (i.parentNode) { i.parentNode.removeChild(i); } res(f); }
        i.onchange = function () { done((i.files && i.files[0]) || null); };
        i.oncancel = function () { done(null); };
        document.body.appendChild(i);
        i.click();
      });
    }

    async function fromFile(f) {
      if (!f) { return null; }
      var b;
      try { b = await createImageBitmap(f); } catch (e) { return ''; }
      try { return await decodeBitmap(b); } finally { try { b.close(); } catch (e) {} }
    }

    // Gallery picture -> centred 192px square -> small data URL ('' = cancelled).
    window.__wy.logoPick = function () {
      return pickFile().then(async function (f) {
        if (!f) { return ''; }
        var b;
        try { b = await createImageBitmap(f); } catch (e) { return Promise.reject('err.unknown'); }
        try {
          var s = Math.min(b.width, b.height), c = document.createElement('canvas');
          c.width = 192; c.height = 192;
          c.getContext('2d').drawImage(b, (b.width - s) / 2, (b.height - s) / 2, s, s, 0, 0, 192, 192);
          var d = c.toDataURL('image/webp', 0.9);
          if (d.indexOf('data:image/webp') !== 0) { d = c.toDataURL('image/png'); }
          return d;
        } finally { try { b.close(); } catch (e) {} }
      });
    };

    function el(tag, cls, html) { var e = document.createElement(tag); if (cls) { e.className = cls; } if (html) { e.innerHTML = html; } return e; }

    window.__wy.qrPick = function () {
      // '' = cancelled; rejects 'err.qr_none' when the picture holds no QR.
      return pickFile().then(fromFile).then(function (t) {
        if (t === null) { return ''; }
        if (!t) { return Promise.reject('err.qr_none'); }
        return t;
      });
    };

    window.__wy.qrScan = function (labelsJson) {
      if (document.querySelector('.wy-qr')) { return Promise.resolve(''); }
      var L = {}; try { L = JSON.parse(labelsJson || '{}'); } catch (e) { L = {}; }
      return new Promise(function (resolve) {
        var root = el('div', 'wy-qr'); root.setAttribute('role', 'dialog'); root.setAttribute('aria-modal', 'true');
        var video = el('video', 'wy-qr__video'); video.setAttribute('playsinline', ''); video.muted = true; video.autoplay = true;
        var frame = el('div', 'wy-qr__frame', '<i class="wy-qr__c wy-qr__c--tl"></i><i class="wy-qr__c wy-qr__c--tr"></i><i class="wy-qr__c wy-qr__c--bl"></i><i class="wy-qr__c wy-qr__c--br"></i><span class="wy-qr__grid"></span><span class="wy-qr__ring"></span><span class="wy-qr__tag">SCANNING</span><span class="wy-qr__laser"></span>');
        var top = el('div', 'wy-qr__top');
        var bClose = el('button', 'wy-qr__icon', IC.close); bClose.type = 'button'; bClose.setAttribute('aria-label', L.close || 'Close');
        var bTorch = el('button', 'wy-qr__icon', IC.torch); bTorch.type = 'button'; bTorch.setAttribute('aria-label', L.torch || 'Flash'); bTorch.hidden = true;
        var title = el('p', 'wy-qr__title'); title.textContent = L.title || '';
        top.appendChild(bClose); top.appendChild(title); top.appendChild(bTorch);
        var hint = el('p', 'wy-qr__hint'); hint.textContent = L.hint || '';
        hint.setAttribute('aria-live', 'polite');
        var bar = el('div', 'wy-qr__bar');
        var bGal = el('button', 'wy-qr__gallery', IC.gallery + '<span></span>'); bGal.type = 'button';
        bGal.lastChild.textContent = L.gallery || 'Gallery';
        bar.appendChild(bGal);
        root.appendChild(video); root.appendChild(frame); root.appendChild(top); root.appendChild(hint); root.appendChild(bar);
        document.body.appendChild(root);
        requestAnimationFrame(function () { root.classList.add('is-in'); });

        var stream = null, done = false, timer = null, busy = false, torchOn = false;
        function stop() {
          if (timer) { clearTimeout(timer); timer = null; }
          if (stream) { stream.getTracks().forEach(function (t) { try { t.stop(); } catch (e) { } }); stream = null; }
        }
        function finish(text) {
          if (done) { return; } done = true;
          stop();
          if (text) {
            root.classList.add('is-hit');
            if (navigator.vibrate) { navigator.vibrate(40); }
          }
          setTimeout(function () {
            root.classList.remove('is-in');
            setTimeout(function () { if (root.parentNode) { root.parentNode.removeChild(root); } resolve(text || ''); }, 220);
          }, text ? 420 : 0);
        }
        function say(t, bad) { hint.textContent = t || ''; hint.classList.toggle('is-bad', !!bad); }

        bClose.onclick = function () { finish(''); };
        bGal.onclick = function (ev) {
          if (ev) { ev.preventDefault(); ev.stopPropagation(); }
          pickFile().then(function (f) {
            if (!f) { return; }
            say(L.reading || '', false);
            return fromFile(f).then(function (t) { if (t) { finish(t); } else { say(L.none || 'No QR code found.', true); } });
          });
        };
        bTorch.onclick = function () {
          var tr = stream && stream.getVideoTracks()[0];
          if (!tr) { return; }
          torchOn = !torchOn;
          tr.applyConstraints({ advanced: [{ torch: torchOn }] }).catch(function () { });
          bTorch.classList.toggle('is-on', torchOn);
        };

        function loop() {
          if (done) { return; }
          timer = setTimeout(async function () {
            if (done || busy) { loop(); return; }
            var w = video.videoWidth, h = video.videoHeight;
            if (w && h && video.readyState >= 2) {
              busy = true;
              try {
                // Decode the centre square (the visible frame) at <= 720 px.
                var s = Math.min(w, h), k = Math.min(1, 720 / s);
                var c = document.createElement('canvas'); c.width = Math.round(s * k); c.height = Math.round(s * k);
                c.getContext('2d').drawImage(video, (w - s) / 2, (h - s) / 2, s, s, 0, 0, c.width, c.height);
                var t = await decode(c, c.width, c.height, false);
                if (t) { busy = false; finish(t); return; }
              } catch (e) { }
              busy = false;
            }
            loop();
          }, 180);
        }

        if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
          root.classList.add('is-nocam'); say(L.nocam || '', true); return;
        }
        navigator.mediaDevices.getUserMedia({ audio: false, video: { facingMode: { ideal: 'environment' }, width: { ideal: 1280 }, height: { ideal: 1280 } } })
          .then(function (s) {
            if (done) { s.getTracks().forEach(function (t) { t.stop(); }); return; }
            stream = s; video.srcObject = s;
            var p = video.play(); if (p && p.catch) { p.catch(function () { }); }
            try {
              var cap = s.getVideoTracks()[0].getCapabilities ? s.getVideoTracks()[0].getCapabilities() : {};
              if (cap && cap.torch) { bTorch.hidden = false; }
              if (cap && cap.focusMode && cap.focusMode.indexOf('continuous') >= 0) {
                s.getVideoTracks()[0].applyConstraints({ advanced: [{ focusMode: 'continuous' }] }).catch(function () { });
              }
            } catch (e) { }
            root.classList.add('is-live');
            loop();
          })
          .catch(function (e) {
            console.error('[wpyar] camera', e && e.name, e && e.message);
            root.classList.add('is-nocam'); say(L.nocam || '', true);
          });
      });
    };
  })();
})();
