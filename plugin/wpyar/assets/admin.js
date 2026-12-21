(function () {
	'use strict';
	var T = window.wpyarUi || {};
	var N = window.wpyarNotify || {};
	var app = document.querySelector('.wpyar-app');
	if (!app) {
		return;
	}
	app.classList.add('is-js');
	var dirty = false;
	var busy = false;

	function main() {
		return app.querySelector('.wpyar-main');
	}

	/* ---------- toasts ---------- */
	var box = document.createElement('div');
	box.className = 'wpyar-toasts';
	box.setAttribute('role', 'status');
	box.setAttribute('aria-live', 'polite');
	document.body.appendChild(box);
	function toast(text, kind) {
		if (!text) {
			return;
		}
		var el = document.createElement('div');
		el.className = 'wpyar-toast' + (kind === 'error' ? ' is-error' : '');
		el.textContent = text;
		box.appendChild(el);
		setTimeout(function () {
			el.classList.add('is-out');
			setTimeout(function () { if (el.parentNode) { el.parentNode.removeChild(el); } }, 260);
		}, 3800);
	}

	/* ---------- dirty tracking ---------- */
	function setDirty(on) {
		dirty = on;
		var notes = app.querySelectorAll('.wpyar-dirtynote');
		Array.prototype.forEach.call(notes, function (n) { n.hidden = !on; });
	}
	app.addEventListener('input', function (e) {
		if (e.target.closest && e.target.closest('form[data-wpyar-track]')) {
			setDirty(true);
		}
	});
	app.addEventListener('change', function (e) {
		if (e.target.closest && e.target.closest('form[data-wpyar-track]')) {
			setDirty(true);
		}
	});
	window.addEventListener('beforeunload', function (e) {
		if (dirty) {
			e.preventDefault();
			e.returnValue = '';
		}
	});

	/* ---------- QR ---------- */
	function renderQrUrl() {
		var el = document.getElementById('wpyar-qr-ios');
		if (!el || typeof qrcode !== 'function' || !el.getAttribute('data-url') || el.getAttribute('data-done')) {
			return;
		}
		try {
			var q = qrcode(0, 'M');
			q.addData(el.getAttribute('data-url'));
			q.make();
			el.innerHTML = q.createSvgTag({ cellSize: 4, margin: 0, scalable: true });
			el.setAttribute('data-done', '1');
		} catch (err) {
			return;
		}
	}
	function renderQr() {
		renderQrUrl();
		var el = document.getElementById('wpyar-qr');
		if (!el || typeof qrcode !== 'function' || !el.getAttribute('data-payload') || el.getAttribute('data-done')) {
			return;
		}
		try {
			var q = qrcode(0, 'M');
			q.addData(JSON.parse(el.getAttribute('data-payload')));
			q.make();
			el.innerHTML = q.createSvgTag({ cellSize: 4, margin: 0, scalable: true });
			el.setAttribute('data-done', '1');
		} catch (err) {
			return;
		}
	}

	/* ---------- panel swap ---------- */
	function flashToToasts() {
		var fl = app.querySelectorAll('.wpyar-flash');
		Array.prototype.forEach.call(fl, function (f) {
			toast(f.textContent.trim(), f.getAttribute('data-kind') === 'error' ? 'error' : 'ok');
			f.parentNode.removeChild(f);
		});
	}
	function cleanUrl(u) {
		try {
			var x = new URL(u, location.href);
			['saved', 'revoked', 'branded', 'tested', 'badtoken', 'shown'].forEach(function (k) { x.searchParams.delete(k); });
			return x.toString();
		} catch (err) {
			return u;
		}
	}
	function swap(html, url, push) {
		var doc = new DOMParser().parseFromString(html, 'text/html');
		var nApp = doc.querySelector('.wpyar-app');
		if (!nApp || !nApp.querySelector('.wpyar-main')) {
			return false;
		}
		var m = main();
		m.innerHTML = nApp.querySelector('.wpyar-main').innerHTML;
		var nav = app.querySelector('.wpyar-nav');
		var nNav = nApp.querySelector('.wpyar-nav');
		if (nav && nNav) {
			nav.innerHTML = nNav.innerHTML;
		}
		var chip = app.querySelector('.wpyar-ver');
		var nChip = nApp.querySelector('.wpyar-ver');
		if (chip && nChip) {
			chip.innerHTML = nChip.innerHTML;
		}
		var nt = doc.querySelector('title');
		if (nt) {
			document.title = nt.textContent;
		}
		m.classList.remove('is-loading');
		setDirty(false);
		var clean = cleanUrl(url);
		if (push) {
			history.pushState({ wpyar: 1 }, '', clean);
		} else {
			history.replaceState({ wpyar: 1 }, '', clean);
		}
		renderQr();
		fmtDates();
		flashToToasts();
		var h = m.querySelector('.wpyar-pagehead h2');
		if (h) {
			h.setAttribute('tabindex', '-1');
		}
		return true;
	}
	function skeleton(m) {
		m.innerHTML = '<div class="wpyar-skel"></div><div class="wpyar-skel"></div><div class="wpyar-skel"></div>';
	}
	function go(url, push) {
		if (busy) {
			return;
		}
		if (dirty && !window.confirm(T.leave || 'Leave without saving?')) {
			return;
		}
		busy = true;
		var m = main();
		m.classList.add('is-loading');
		var timer = setTimeout(function () { skeleton(m); }, 220);
		fetch(url, { credentials: 'same-origin' })
			.then(function (r) { return r.text(); })
			.then(function (html) {
				clearTimeout(timer);
				if (!swap(html, url, push)) {
					dirty = false;
					location.href = url;
				}
			})
			.catch(function () {
				clearTimeout(timer);
				dirty = false;
				location.href = url;
			})
			.then(function () { busy = false; });
	}
	app.addEventListener('click', function (e) {
		var a = e.target.closest ? e.target.closest('a[data-wpyar-nav]') : null;
		if (!a || e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || !window.fetch || !window.URL) {
			return;
		}
		e.preventDefault();
		go(a.href, true);
	});
	window.addEventListener('popstate', function () {
		go(location.href, false);
	});

	/* ---------- form submit via fetch (falls back to a normal post) ---------- */
	app.addEventListener('submit', function (e) {
		var f = e.target;
		if (!f || !f.matches || !f.matches('form[data-wpyar-form]') || !window.fetch || !window.FormData) {
			return;
		}
		e.preventDefault();
		if (busy) {
			return;
		}
		var sub = e.submitter || f.querySelector('button[type=submit]');
		if (sub && sub.hasAttribute('data-wpyar-confirm') && !window.confirm(sub.getAttribute('data-wpyar-confirm'))) {
			return;
		}
		busy = true;
		if (sub) {
			sub.classList.add('is-busy');
			sub.disabled = true;
		}
		var fallback = function () {
			dirty = false;
			f.submit();
		};
		fetch(f.action, { method: 'POST', body: new FormData(f), credentials: 'same-origin' })
			.then(function (r) {
				return r.text().then(function (t) { return { ok: r.ok, url: r.url, text: t }; });
			})
			.then(function (r) {
				if (!r.ok || !swap(r.text, r.url, false)) {
					fallback();
					return;
				}
				window.scrollTo({ top: 0, behavior: 'smooth' });
			})
			.catch(fallback)
			.then(function () {
				busy = false;
				if (sub && sub.isConnected) {
					sub.classList.remove('is-busy');
					sub.disabled = false;
				}
			});
	});

	/* ---------- clicks: copy, detect, filters ---------- */
	function copyText(txt, done) {
		if (navigator.clipboard && navigator.clipboard.writeText) {
			navigator.clipboard.writeText(txt).then(done, done);
			return;
		}
		var ta = document.createElement('textarea');
		ta.value = txt;
		ta.style.position = 'fixed';
		ta.style.opacity = '0';
		document.body.appendChild(ta);
		ta.select();
		try { document.execCommand('copy'); } catch (err) { /* ignore */ }
		document.body.removeChild(ta);
		done();
	}
	app.addEventListener('click', function (e) {
		var t = e.target;
		if (!t.closest) {
			return;
		}
		var c = t.closest('[data-wpyar-copy]');
		if (c) {
			copyText(c.getAttribute('data-wpyar-copy'), function () { toast(T.copied || 'Copied'); });
			return;
		}
		var d = t.closest('[data-wpyar-detect]');
		if (d) {
			detect(d);
			return;
		}
		var fc = t.closest('[data-wpyar-filter]');
		if (fc) {
			filter(fc);
		}
	});
	function detect(btn) {
		if (!N.ajax || !window.fetch) {
			return;
		}
		var what = btn.getAttribute('data-wpyar-detect');
		var input = app.querySelector('[data-wpyar-date="' + what + '"]');
		var msg = app.querySelector('[data-wpyar-msg="' + what + '"]');
		var dom = app.querySelector('[data-wpyar-domain]');
		var body = new URLSearchParams();
		body.set('action', 'wpyar_detect_expiry');
		body.set('nonce', N.nonce);
		body.set('what', what);
		body.set('domain', dom ? dom.value : '');
		if (msg) {
			msg.textContent = N.working;
		}
		btn.disabled = true;
		btn.classList.add('is-busy');
		fetch(N.ajax, { method: 'POST', credentials: 'same-origin', body: body })
			.then(function (r) { return r.json(); })
			.then(function (j) {
				var r = j && j.success ? j.data : null;
				if (r && r.ok && input) {
					input.value = r.date;
					setDirty(true);
				}
				if (msg) {
					msg.textContent = r && r.message ? r.message : N.failed;
				}
			})
			.catch(function () {
				if (msg) {
					msg.textContent = N.failed;
				}
			})
			.then(function () {
				btn.disabled = false;
				btn.classList.remove('is-busy');
			});
	}
	function filter(chip) {
		var want = chip.getAttribute('data-wpyar-filter');
		var chips = app.querySelectorAll('[data-wpyar-filter]');
		Array.prototype.forEach.call(chips, function (c) {
			c.setAttribute('aria-pressed', c === chip ? 'true' : 'false');
		});
		var rows = app.querySelectorAll('.wpyar-event');
		var shown = 0;
		Array.prototype.forEach.call(rows, function (r) {
			var ok = want === 'all' || r.getAttribute('data-sev') === want;
			r.hidden = !ok;
			if (ok) {
				shown++;
			}
		});
		var none = app.querySelector('[data-wpyar-nomatch]');
		if (none) {
			none.hidden = shown !== 0;
		}
	}


	/* Expiry cards: edit dialog, presets, Jalali readout, optimistic save. */
	var xOpener = null;
	function xDlg() {
		return app.querySelector('#wpyar-xdlg');
	}
	function pad(n) {
		return (n < 10 ? '0' : '') + n;
	}
	function iso(d) {
		return d.getFullYear() + '-' + pad(d.getMonth() + 1) + '-' + pad(d.getDate());
	}
	function parseIso(v) {
		var m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(v || '');
		return m ? new Date(+m[1], +m[2] - 1, +m[3]) : null;
	}
	function addMonths(d, n) {
		var r = new Date(d.getFullYear(), d.getMonth() + n, 1);
		var last = new Date(r.getFullYear(), r.getMonth() + 1, 0).getDate();
		r.setDate(Math.min(d.getDate(), last));
		return r;
	}
	function human(v, loc) {
		var d = parseIso(v);
		if (!d) {
			return '';
		}
		try {
			return new Intl.DateTimeFormat(loc === 'fa' ? 'fa-IR-u-ca-persian' : undefined, { dateStyle: 'long' }).format(d);
		} catch (e) {
			return v;
		}
	}
	function xJal(dlg) {
		var out = dlg.querySelector('#wpyar-xjal');
		var v = dlg.querySelector('[name=date]').value;
		out.textContent = v ? human(v, dlg.getAttribute('data-loc')) : '';
	}
	function xErr(dlg, text, field) {
		var e = dlg.querySelector('#wpyar-xerr');
		e.textContent = text || '';
		e.hidden = !text;
		['date', 'link'].forEach(function (n) {
			var f = dlg.querySelector('[name=' + n + ']');
			if (f) {
				f.setAttribute('aria-invalid', text && field === n ? 'true' : 'false');
			}
		});
		if (text && field) {
			dlg.querySelector('[name=' + field + ']').focus();
		}
	}
	function daysFrom(v) {
		var d = parseIso(v);
		var t = new Date();
		t = new Date(t.getFullYear(), t.getMonth(), t.getDate());
		return d ? Math.round((d - t) / 86400000) : null;
	}
	function xPaint(card, dlg, v, prov) {
		var days = daysFrom(v);
		var lvl = days === null ? 'empty' : days < 0 ? 'crit' : days <= 30 ? 'warn' : 'ok';
		card.className = 'wpyar-xcard is-' + lvl;
		var n = card.querySelector('.wpyar-ring-n');
		var val = card.querySelector('.wpyar-ring .val');
		var circ = 163.36;
		if (n) {
			n.textContent = days === null ? '+' : String(Math.abs(days));
		}
		if (val) {
			val.setAttribute('stroke-dashoffset', String(days === null ? circ : circ * (1 - (days < 0 ? 1 : Math.min(1, days / 365)))));
		}
		var dt = card.querySelector('.wpyar-xdate');
		if (dt) {
			dt.textContent = v || dlg.getAttribute('data-add');
		}
		var lab = card.querySelector('.wpyar-xlab');
		if (lab) {
			lab.textContent = days === null ? '' : days < 0 ? dlg.getAttribute('data-over') : days === 0 ? dlg.getAttribute('data-today') : dlg.getAttribute('data-left');
		}
		var pv = card.querySelector('.wpyar-xprov');
		if (pv) {
			pv.textContent = prov || '';
		}
	}
	function xOpen(btn) {
		var dlg = xDlg();
		if (!dlg || typeof dlg.showModal !== 'function') {
			return;
		}
		var key = btn.getAttribute('data-wpyar-xedit');
		xOpener = btn;
		dlg.querySelector('[name=key]').value = key;
		dlg.querySelector('#wpyar-xdlg-t').textContent = btn.getAttribute('data-title');
		dlg.querySelector('[name=date]').value = btn.getAttribute('data-date') || '';
		dlg.querySelector('[name=provider]').value = btn.getAttribute('data-provider') || '';
		dlg.querySelector('[name=link]').value = btn.getAttribute('data-link') || '';
		var ssl = dlg.querySelector('[data-xssl]');
		ssl.hidden = key !== 'ssl';
		xErr(dlg, '');
		xJal(dlg);
		dlg.showModal();
		dlg.querySelector('[name=date]').focus();
	}
	function xClose(dlg) {
		if (dlg.open) {
			dlg.close();
		}
		if (xOpener && document.body.contains(xOpener)) {
			xOpener.focus();
		}
	}
	function xPreset(dlg, p) {
		var f = dlg.querySelector('[name=date]');
		var t = new Date();
		t = new Date(t.getFullYear(), t.getMonth(), t.getDate());
		var cur = parseIso(f.value);
		var base = cur && cur > t ? cur : t;
		var r = p === '1m' ? addMonths(base, 1) : p === '6m' ? addMonths(base, 6) : p === '1y' ? addMonths(base, 12) : addMonths(t, 12);
		f.value = iso(r);
		xErr(dlg, '');
		xJal(dlg);
	}
	function xSave(dlg, form, clear) {
		var f = form.elements;
		var v = clear ? '' : f.date.value;
		var link = f.link.value.trim();
		if (v && !parseIso(v)) {
			xErr(dlg, dlg.getAttribute('data-baddate'), 'date');
			return;
		}
		if (link && !/^https?:\/\/[^\s\/]+/i.test(link)) {
			xErr(dlg, dlg.getAttribute('data-badlink'), 'link');
			return;
		}
		xErr(dlg, '');
		var key = f.key.value;
		var card = app.querySelector('.wpyar-xcard[data-key="' + key + '"]');
		var old = card ? card.outerHTML : '';
		var fd = new FormData(form);
		fd.set('action', 'wpyar_expiry_ajax');
		if (clear) {
			fd.set('date', '');
		}
		if (card) {
			xPaint(card, dlg, v, f.provider.value);
		}
		var save = form.querySelector('.is-primary');
		save.classList.add('is-busy');
		save.disabled = true;
		var done = function () {
			save.classList.remove('is-busy');
			save.disabled = false;
		};
		fetch(dlg.getAttribute('data-ajax'), { method: 'POST', credentials: 'same-origin', body: fd })
			.then(function (r) {
				return r.json();
			})
			.then(function (r) {
				done();
				if (r && r.success && r.data && r.data.html) {
					if (card) {
						card.outerHTML = r.data.html;
						fmtDates();
					}
					xClose(dlg);
					var nc = app.querySelector('.wpyar-xcard[data-key="' + key + '"] .wpyar-xcard-in');
					if (nc) {
						xOpener = nc;
						nc.focus();
					}
					toast(dlg.getAttribute('data-ok'));
				} else {
					throw new Error(r && r.data && r.data.message ? r.data.message : '');
				}
			})
			.catch(function (e) {
				done();
				if (card && old) {
					var cur = app.querySelector('.wpyar-xcard[data-key="' + key + '"]');
					if (cur) {
						cur.outerHTML = old;
					}
				}
				xErr(dlg, (e && e.message) || dlg.getAttribute('data-fail'));
				toast(dlg.getAttribute('data-fail'), 'error');
			});
	}
	app.addEventListener('click', function (e) {
		var open = e.target.closest('[data-wpyar-xedit]');
		if (open) {
			e.preventDefault();
			xOpen(open);
			return;
		}
		var dlg = xDlg();
		if (!dlg || !dlg.contains(e.target) && e.target !== dlg) {
			return;
		}
		if (e.target === dlg) {
			xClose(dlg);
			return;
		}
		var pr = e.target.closest('[data-xpreset]');
		if (pr) {
			xPreset(dlg, pr.getAttribute('data-xpreset'));
		} else if (e.target.closest('[data-xclose]')) {
			xClose(dlg);
		} else if (e.target.closest('[data-xclear]')) {
			xSave(dlg, dlg.querySelector('form'), true);
		}
	});
	app.addEventListener('input', function (e) {
		var dlg = xDlg();
		if (dlg && e.target.name === 'date' && dlg.contains(e.target)) {
			xJal(dlg);
		}
	});
	app.addEventListener(
		'submit',
		function (e) {
			var dlg = xDlg();
			if (dlg && e.target.closest('#wpyar-xdlg')) {
				e.preventDefault();
				e.stopImmediatePropagation();
				xSave(dlg, e.target, false);
			}
		},
		true
	);
	app.addEventListener('close', function () {
		if (xOpener && document.body.contains(xOpener)) {
			xOpener.focus();
		}
	}, true);
	function fmtDates() {
		Array.prototype.forEach.call(app.querySelectorAll('.wpyar-xdate[data-iso]'), function (el) {
			var d = xDlg();
			if (d) {
				el.textContent = human(el.getAttribute('data-iso'), d.getAttribute('data-loc'));
			}
		});
	}
	fmtDates();

	renderQr();
	flashToToasts();
})();
