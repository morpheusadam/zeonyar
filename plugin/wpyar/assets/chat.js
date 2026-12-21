/* ZeonYar chat: dashboard side. Vanilla JS, no dependencies. All text is set with textContent. */
(function () {
	'use strict';
	var C = window.wpyarChat;
	if (!C) { return; }
	var T = C.i18n || {};
	var POLL = C.poll || 5000;
	var BADGE_POLL = 15000;
	var st = null; // state of the mounted chat
	var timer = 0;
	var badgeTimer = 0;

	function el(tag, cls, text) {
		var e = document.createElement(tag);
		if (cls) { e.className = cls; }
		if (text !== undefined && text !== null) { e.textContent = text; }
		return e;
	}

	function api(method, route, opts) {
		opts = opts || {};
		var url = C.root + route;
		var init = { method: method, credentials: 'same-origin', headers: { 'X-WP-Nonce': C.nonce } };
		if (opts.query) {
			var q = [];
			Object.keys(opts.query).forEach(function (k) {
				if (opts.query[k] !== undefined && opts.query[k] !== null) { q.push(encodeURIComponent(k) + '=' + encodeURIComponent(opts.query[k])); }
			});
			url += (url.indexOf('?') > -1 ? '&' : '?') + q.join('&');
		}
		if (opts.json) {
			init.headers['Content-Type'] = 'application/json';
			init.body = JSON.stringify(opts.json);
		} else if (opts.form) {
			init.body = opts.form;
		}
		return fetch(url, init).then(function (r) {
			return r.json().catch(function () { return {}; }).then(function (data) {
				if (!r.ok) { var err = new Error((data && data.message) || ('HTTP ' + r.status)); err.status = r.status; err.data = data; throw err; }
				return data;
			});
		});
	}

	/* ---------- dates ---------- */
	function fmtTime(iso) {
		try {
			return new Intl.DateTimeFormat(C.locale || undefined, { hour: '2-digit', minute: '2-digit' }).format(new Date(iso));
		} catch (e) { return ''; }
	}
	function dayKey(iso) {
		var d = new Date(iso);
		return d.getFullYear() + '-' + d.getMonth() + '-' + d.getDate();
	}
	function fmtDay(iso) {
		var d = new Date(iso);
		var now = new Date();
		var y = new Date(); y.setDate(now.getDate() - 1);
		if (dayKey(iso) === dayKey(now.toISOString())) { return T.today || 'Today'; }
		if (dayKey(iso) === dayKey(y.toISOString())) { return T.yesterday || 'Yesterday'; }
		try {
			return new Intl.DateTimeFormat(C.locale || undefined, { year: 'numeric', month: 'long', day: 'numeric' }).format(d);
		} catch (e) { return iso.slice(0, 10); }
	}
	function fmtRel(iso) {
		if (!iso) { return ''; }
		var d = new Date(iso);
		if (dayKey(iso) === dayKey(new Date().toISOString())) { return fmtTime(iso); }
		try {
			return new Intl.DateTimeFormat(C.locale || undefined, { month: 'short', day: 'numeric' }).format(d);
		} catch (e) { return ''; }
	}
	function fmtSize(n) {
		if (n < 1024) { return n + ' B'; }
		if (n < 1048576) { return (n / 1024).toFixed(n < 10240 ? 1 : 0) + ' KB'; }
		return (n / 1048576).toFixed(1) + ' MB';
	}
	function num(n) {
		try { return new Intl.NumberFormat(C.locale || undefined).format(n); } catch (e) { return String(n); }
	}

	/* ---------- badges ---------- */
	function setBadges(total) {
		var list = document.querySelectorAll('[data-wpyar-chat-badge]');
		Array.prototype.forEach.call(list, function (b) {
			var pc = b.querySelector('.plugin-count');
			if (pc) { pc.textContent = String(total); }
			else { b.textContent = String(total); }
			if (b.className.indexOf('update-plugins') > -1) { b.className = 'update-plugins count-' + total; }
			b.hidden = !total;
		});
	}
	function pollBadge() {
		if (document.visibilityState !== 'visible' || st) { return; }
		api('GET', 'chat/unread').then(function (r) { setBadges(r.total || 0); }).catch(function () {});
	}

	/* ---------- rendering ---------- */
	function previewText(d) {
		if (!d.last) { return T.noPreview || ''; }
		if (d.last.deleted) { return T.deleted || ''; }
		var p = d.last.preview || {};
		var t = (C.lang === 'fa' ? p.fa : p.en) || p.en || p.fa || '';
		return (d.last.sender === 'site' ? (T.you || 'You') + ': ' : '') + t;
	}

	function renderDevices() {
		var ul = st.devs;
		ul.textContent = '';
		st.devices.forEach(function (d) {
			var li = el('li');
			var b = el('button', 'wpyar-chat-dev' + (d.id === st.active ? ' is-active' : ''));
			b.type = 'button';
			b.setAttribute('data-device', String(d.id));
			if (d.id === st.active) { b.setAttribute('aria-current', 'true'); }
			var av = el('span', 'wpyar-chat-avatar', (d.name || '?').trim().charAt(0).toUpperCase());
			var body = el('span', 'wpyar-chat-dev-body');
			var top = el('span', 'wpyar-chat-dev-top');
			top.appendChild(el('b', 'wpyar-chat-dev-name', d.name || ('#' + d.id)));
			top.appendChild(el('span', 'wpyar-chat-dev-time', d.last ? fmtRel(d.last.created_at) : ''));
			body.appendChild(top);
			var bot = el('span', 'wpyar-chat-dev-bot');
			bot.appendChild(el('span', 'wpyar-chat-dev-prev', previewText(d)));
			if (d.unread > 0) {
				var u = el('span', 'wpyar-chat-unread', num(d.unread));
				u.setAttribute('aria-label', d.unread + ' ' + (T.unread || 'unread'));
				bot.appendChild(u);
			}
			body.appendChild(bot);
			b.appendChild(av);
			b.appendChild(body);
			li.appendChild(b);
			ul.appendChild(li);
		});
	}

	function renderHead() {
		var h = st.head;
		h.textContent = '';
		var d = activeDevice();
		if (!d) { return; }
		var back = el('button', 'wpyar-chat-icon wpyar-chat-back', C.lang === 'fa' ? '\u203A' : '\u2039');
		back.type = 'button';
		back.setAttribute('data-chat-back', '1');
		back.setAttribute('aria-label', T.back || 'Back');
		h.appendChild(back);
		h.appendChild(el('span', 'wpyar-chat-avatar', (d.name || '?').trim().charAt(0).toUpperCase()));
		var t = el('div', 'wpyar-chat-head-t');
		t.appendChild(el('b', null, d.name || ('#' + d.id)));
		var sub = [];
		if (d.user) { sub.push(d.user); }
		if (d.platform) { sub.push(d.platform); }
		t.appendChild(el('span', null, sub.join(' · ')));
		h.appendChild(t);
	}

	function activeDevice() {
		for (var i = 0; i < st.devices.length; i++) { if (st.devices[i].id === st.active) { return st.devices[i]; } }
		return null;
	}

	function fileNode(m) {
		var f = m.file;
		if (!f) { return null; }
		if ((f.mime || '').indexOf('image/') === 0) {
			var a = el('a', 'wpyar-chat-img');
			a.href = f.url; a.target = '_blank'; a.rel = 'noopener noreferrer';
			var img = el('img');
			img.src = f.url; img.alt = f.name || (T.photo || 'Photo'); img.loading = 'lazy';
			a.appendChild(img);
			return a;
		}
		var c = el('a', 'wpyar-chat-file');
		c.href = f.url; c.target = '_blank'; c.rel = 'noopener noreferrer';
		c.setAttribute('aria-label', (T.download || 'Open file') + ': ' + f.name);
		c.appendChild(el('span', 'wpyar-chat-file-ic', (f.name.split('.').pop() || 'file').slice(0, 4).toUpperCase()));
		var meta = el('span', 'wpyar-chat-file-m');
		meta.appendChild(el('b', null, f.name));
		meta.appendChild(el('span', null, fmtSize(f.size)));
		c.appendChild(meta);
		return c;
	}

	function msgNode(m) {
		var mine = m.sender === 'site';
		var row = el('div', 'wpyar-chat-msg ' + (mine ? 'is-site' : 'is-app') + (m.deleted ? ' is-deleted' : '') + (m.type === 'update' && !m.deleted ? ' is-update' : ''));
		row.setAttribute('data-id', String(m.id));
		var bub = el('div', 'wpyar-chat-bubble');
		if (m.deleted) {
			bub.appendChild(el('span', 'wpyar-chat-gone', T.deleted || 'Deleted'));
		} else {
			if (m.type === 'update') {
				var tag = el('span', 'wpyar-chat-tag', T.update || 'Update');
				bub.appendChild(tag);
				if (m.title) { bub.appendChild(el('b', 'wpyar-chat-utitle', m.title)); }
			} else if (!mine && m.author) {
				bub.appendChild(el('span', 'wpyar-chat-author', m.author));
			}
			var fn = fileNode(m);
			if (fn) { bub.appendChild(fn); }
			if (m.body) { bub.appendChild(el('p', 'wpyar-chat-text', m.body)); }
		}
		var meta = el('span', 'wpyar-chat-meta');
		meta.appendChild(el('time', null, fmtTime(m.created_at)));
		if (mine && !m.deleted) {
			meta.appendChild(el('span', 'wpyar-chat-state', m.read ? (T.read || 'Read') : (T.sent || 'Sent')));
		}
		bub.appendChild(meta);
		row.appendChild(bub);
		if (mine && !m.deleted) {
			var acts = el('div', 'wpyar-chat-acts');
			var del = el('button', 'wpyar-chat-del', T.delete || 'Delete');
			del.type = 'button';
			del.setAttribute('data-del', String(m.id));
			acts.appendChild(del);
			row.appendChild(acts);
		}
		return row;
	}

	function nearBottom() {
		var s = st.scroll;
		return s.scrollHeight - s.scrollTop - s.clientHeight < 80;
	}

	function renderMessages(keepScroll) {
		var s = st.scroll;
		var stick = !keepScroll && nearBottom();
		var prevH = s.scrollHeight, prevT = s.scrollTop;
		s.textContent = '';
		if (!st.active) {
			s.appendChild(el('p', 'wpyar-chat-empty', T.pickDevice || ''));
			return;
		}
		if (st.hasMore) {
			var more = el('button', 'wpyar-btn is-ghost is-sm wpyar-chat-more', T.earlier || 'Load earlier messages');
			more.type = 'button';
			more.setAttribute('data-more', '1');
			s.appendChild(more);
		}
		if (!st.msgs.length) {
			s.appendChild(el('p', 'wpyar-chat-empty', T.noMessages || ''));
		}
		var last = '';
		st.msgs.forEach(function (m) {
			var k = dayKey(m.created_at);
			if (k !== last) {
				last = k;
				var sep = el('div', 'wpyar-chat-day');
				sep.appendChild(el('span', null, fmtDay(m.created_at)));
				s.appendChild(sep);
			}
			s.appendChild(msgNode(m));
		});
		if (keepScroll === 'prepend') { s.scrollTop = prevT + (s.scrollHeight - prevH); }
		else if (stick || st.forceBottom) { s.scrollTop = s.scrollHeight; st.forceBottom = false; }
		else { s.scrollTop = prevT; }
	}

	/* ---------- data ---------- */
	function merge(list) {
		var byId = {};
		st.msgs.forEach(function (m) { byId[m.id] = m; });
		var changed = false;
		list.forEach(function (m) {
			var o = byId[m.id];
			if (!o || o.deleted !== m.deleted || o.read !== m.read || o.body !== m.body) { changed = true; }
			byId[m.id] = m;
		});
		st.msgs = Object.keys(byId).map(function (k) { return byId[k]; }).sort(function (a, b) { return a.id - b.id; });
		return changed;
	}

	function loadDevices() {
		return api('GET', 'chat/devices').then(function (r) {
			st.devices = r.devices || [];
			var total = 0;
			st.devices.forEach(function (d) { total += d.unread || 0; });
			setBadges(total);
			if (!st.active && st.devices.length) { st.active = st.devices[0].id; st.fresh = true; }
			renderDevices();
			renderHead();
		});
	}

	function loadMessages(full) {
		if (!st.active) { renderMessages(); return Promise.resolve(); }
		var dev = st.active;
		return api('GET', 'chat/messages', { query: { device_id: dev, limit: 50 } }).then(function (r) {
			if (dev !== st.active) { return; }
			var list = r.messages || [];
			if (full) { st.msgs = []; st.hasMore = list.length >= 50; }
			var changed = merge(list);
			st.err.hidden = true;
			if (full || changed) { renderMessages(); }
			markRead();
		}).catch(function () {
			st.err.textContent = T.loadFailed || '';
			st.err.hidden = false;
		});
	}

	function markRead() {
		if (!st.active || document.visibilityState !== 'visible') { return; }
		var last = 0;
		st.msgs.forEach(function (m) { if (m.sender === 'app' && !m.deleted && m.id > last) { last = m.id; } });
		var d = activeDevice();
		if (!last || !d || !d.unread || st.readSent === last + ':' + st.active) { return; }
		st.readSent = last + ':' + st.active;
		api('POST', 'chat/read', { json: { device_id: st.active, last_id: last } }).then(function (r) {
			d.unread = 0;
			renderDevices();
			setBadges(r.total || 0);
		}).catch(function () { st.readSent = ''; });
	}

	function tick() {
		if (!st || document.visibilityState !== 'visible') { return; }
		loadDevices().then(function () { return loadMessages(false); }).catch(function () {});
	}

	function selectDevice(id) {
		if (st.active === id) { return; }
		st.active = id;
		st.msgs = [];
		st.hasMore = false;
		st.readSent = '';
		st.forceBottom = true;
		clearPending();
		renderDevices();
		renderHead();
		st.scroll.textContent = '';
		loadMessages(true);
		st.root.setAttribute('data-view', 'pane');
		st.input.focus();
	}

	function loadEarlier() {
		if (!st.msgs.length) { return; }
		var first = st.msgs[0].id;
		api('GET', 'chat/messages', { query: { device_id: st.active, before_id: first, limit: 50 } }).then(function (r) {
			var list = r.messages || [];
			st.hasMore = list.length >= 50;
			merge(list);
			renderMessages('prepend');
		}).catch(function () {});
	}

	/* ---------- composer ---------- */
	function clearPending() {
		st.file = null;
		st.fileInput.value = '';
		st.pending.textContent = '';
		st.pending.hidden = true;
	}
	function setPending(f) {
		if (f.size > (C.max || 0) && C.max) {
			flash(T.tooBig || 'Too large');
			st.fileInput.value = '';
			return;
		}
		st.file = f;
		st.pending.textContent = '';
		var chip = el('span', 'wpyar-chat-chip');
		chip.appendChild(el('b', null, f.name));
		chip.appendChild(el('span', null, fmtSize(f.size)));
		var x = el('button', 'wpyar-chat-chip-x', '×');
		x.type = 'button';
		x.setAttribute('aria-label', T.removeFile || 'Remove');
		x.setAttribute('data-unpick', '1');
		chip.appendChild(x);
		st.pending.appendChild(chip);
		st.pending.hidden = false;
	}
	function flash(text) {
		st.err.textContent = text;
		st.err.hidden = false;
		clearTimeout(st.flashT);
		st.flashT = setTimeout(function () { st.err.hidden = true; }, 8000);
	}
	function autosize() {
		var t = st.input;
		t.style.height = 'auto';
		t.style.height = Math.min(t.scrollHeight, 160) + 'px';
	}
	function setMode(on) {
		st.update = on;
		st.mode.setAttribute('aria-pressed', on ? 'true' : 'false');
		st.mode.classList.toggle('is-on', on);
		st.updRow.hidden = !on;
		if (on) { st.title.focus(); }
	}

	function send() {
		if (st.busy) { return; }
		if (!st.active) { flash(T.pickDevice || ''); return; }
		var body = st.input.value.trim();
		var title = st.title.value.trim();
		st.title.removeAttribute('aria-invalid');
		if (st.update && !title) { st.title.setAttribute('aria-invalid', 'true'); st.title.focus(); flash(T.titleNeeded || ''); return; }
		if (!body && !st.file && !(st.update && title)) { if (st.update) { st.input.focus(); flash(T.msgNeeded || ''); } return; }
		st.busy = true;
		st.sendBtn.disabled = true;
		var p;
		if (st.file) {
			var fd = new FormData();
			fd.append('device_id', String(st.active));
			fd.append('file', st.file);
			if (body) { fd.append('body', body); }
			if (st.update) { fd.append('type', 'update'); fd.append('title', title); }
			p = api('POST', 'chat/upload', { form: fd });
		} else {
			p = api('POST', 'chat/messages', { json: { device_id: st.active, type: st.update ? 'update' : 'text', title: st.update ? title : '', body: body } });
		}
		p.then(function (m) {
			st.input.value = '';
			st.title.value = '';
			autosize();
			clearPending();
			setMode(false);
			merge([m]);
			st.forceBottom = true;
			renderMessages();
			tick();
		}).catch(function (e) {
			flash(e && e.status === 413 ? (T.tooBig || '') : ((e && e.message) || T.failed || ''));
		}).then(function () {
			st.busy = false;
			st.sendBtn.disabled = false;
			st.input.focus();
		});
	}

	function askDelete(id, row) {
		var acts = row.querySelector('.wpyar-chat-acts');
		if (!acts || acts.querySelector('[data-confirm]')) { return; }
		acts.textContent = '';
		var box = el('span', 'wpyar-chat-confirm');
		box.setAttribute('data-confirm', '1');
		box.appendChild(el('span', null, T.confirmDel || 'Delete?'));
		var y = el('button', 'wpyar-btn is-danger is-sm', T.yes || 'Yes');
		y.type = 'button'; y.setAttribute('data-del-yes', String(id));
		var n = el('button', 'wpyar-btn is-ghost is-sm', T.no || 'No');
		n.type = 'button'; n.setAttribute('data-del-no', '1');
		box.appendChild(y); box.appendChild(n);
		acts.appendChild(box);
		y.focus();
	}
	function doDelete(id) {
		api('DELETE', 'chat/messages/' + id).then(function () {
			for (var i = 0; i < st.msgs.length; i++) {
				if (st.msgs[i].id === id) { st.msgs[i].deleted = true; st.msgs[i].body = ''; st.msgs[i].file = null; st.msgs[i].title = null; }
			}
			renderMessages(true);
			tick();
		}).catch(function () { flash(T.deleteFail || ''); renderMessages(true); });
	}

	/* ---------- mount ---------- */
	function mount(root) {
		root.setAttribute('data-wpyar-chat-ready', '1');
		st = {
			root: root,
			devs: root.querySelector('[data-chat-devs]'),
			head: root.querySelector('[data-chat-head]'),
			scroll: root.querySelector('[data-chat-scroll]'),
			form: root.querySelector('[data-chat-form]'),
			pending: root.querySelector('[data-chat-pending]'),
			updRow: root.querySelector('[data-chat-update-row]'),
			title: root.querySelector('[data-chat-title]'),
			attach: root.querySelector('[data-chat-attach]'),
			fileInput: root.querySelector('[data-chat-file]'),
			input: root.querySelector('[data-chat-input]'),
			mode: root.querySelector('[data-chat-mode]'),
			sendBtn: root.querySelector('[data-chat-send]'),
			devices: [], active: 0, msgs: [], hasMore: false, file: null, update: false, busy: false, readSent: '', forceBottom: true
		};
		st.err = el('p', 'wpyar-chat-err');
		st.err.setAttribute('role', 'status');
		st.err.hidden = true;
		st.form.insertBefore(st.err, st.form.firstChild);
		root.setAttribute('data-view', 'list');

		st.devs.addEventListener('click', function (e) {
			var b = e.target.closest('[data-device]');
			if (b) { selectDevice(parseInt(b.getAttribute('data-device'), 10)); }
		});
		st.scroll.addEventListener('click', function (e) {
			var t = e.target;
			var d = t.closest('[data-del]');
			if (d) { askDelete(parseInt(d.getAttribute('data-del'), 10), d.closest('.wpyar-chat-msg')); return; }
			var y = t.closest('[data-del-yes]');
			if (y) { doDelete(parseInt(y.getAttribute('data-del-yes'), 10)); return; }
			if (t.closest('[data-del-no]')) { renderMessages(true); return; }
			if (t.closest('[data-more]')) { loadEarlier(); }
		});
		st.attach.addEventListener('click', function () { st.fileInput.click(); });
		st.fileInput.addEventListener('change', function () {
			if (st.fileInput.files && st.fileInput.files[0]) { setPending(st.fileInput.files[0]); }
		});
		st.pending.addEventListener('click', function (e) { if (e.target.closest('[data-unpick]')) { clearPending(); } });
		st.mode.addEventListener('click', function () { setMode(!st.update); });
		st.input.addEventListener('input', autosize);
		st.input.addEventListener('keydown', function (e) {
			if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(); }
		});
		st.form.addEventListener('submit', function (e) { e.preventDefault(); send(); });
		root.addEventListener('click', function (e) {
			if (e.target.closest('[data-chat-back]')) { root.setAttribute('data-view', 'list'); }
		});

		loadDevices().then(function () {
			if (st.active) { root.setAttribute('data-view', 'pane'); return loadMessages(true); }
			renderMessages();
		}).catch(function () { st.err.textContent = T.loadFailed || ''; st.err.hidden = false; });

		clearInterval(timer);
		timer = setInterval(tick, POLL);
	}

	function unmount() {
		clearInterval(timer);
		st = null;
	}

	function scan() {
		var root = document.querySelector('[data-wpyar-chat]');
		if (root && !root.getAttribute('data-wpyar-chat-ready')) {
			mount(root);
		} else if (!root && st) {
			unmount();
		} else if (root && st && st.root !== root) {
			unmount();
			mount(root);
		}
	}

	document.addEventListener('visibilitychange', function () {
		if (document.visibilityState === 'visible') { if (st) { tick(); } else { pollBadge(); } }
	});

	function boot() {
		var app = document.querySelector('.wpyar-app');
		if (app) {
			new MutationObserver(scan).observe(app, { childList: true, subtree: true });
		}
		scan();
		badgeTimer = setInterval(pollBadge, BADGE_POLL);
		void badgeTimer;
		if (!document.querySelector('[data-wpyar-chat]')) { pollBadge(); }
	}
	if (document.readyState === 'loading') { document.addEventListener('DOMContentLoaded', boot); } else { boot(); }
})();
