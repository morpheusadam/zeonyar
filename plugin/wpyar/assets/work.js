/* ZeonYar "Project" tab: checklists and invoices. DOM is built with textContent only. */
(function () {
	'use strict';
	var cfg = window.wpyarWork;
	var root = document.getElementById('wpyar-work');
	if (!cfg || !root) { return; }
	var T = cfg.i18n || {};
	var S = { checklists: [], invoices: [], currency: cfg.currency, next: '', rev: 0 };
	var view = 'lists';
	var open = {};          // expanded checklist ids
	var confirmKey = '';    // inline delete confirmation, e.g. "l12" / "i3" / "v5"
	var editItem = 0;       // item being edited
	var editList = 0;       // list being renamed
	var inv = null;         // invoice draft being edited: {id, ...} or {id:0}
	var flash = '';
	var busy = false;

	function el(tag, attrs) {
		var n = document.createElement(tag);
		var k;
		if (attrs) {
			for (k in attrs) {
				if (!Object.prototype.hasOwnProperty.call(attrs, k)) { continue; }
				if (k === 'class') { n.className = attrs[k]; }
				else if (k === 'text') { n.textContent = attrs[k]; }
				else if (k.slice(0, 2) === 'on') { n.addEventListener(k.slice(2), attrs[k]); }
				else if (attrs[k] === true) { n.setAttribute(k, ''); }
				else if (attrs[k] !== false && attrs[k] !== null && attrs[k] !== undefined) { n.setAttribute(k, attrs[k]); }
			}
		}
		for (var i = 2; i < arguments.length; i++) {
			var c = arguments[i];
			if (c === null || c === undefined || c === false) { continue; }
			n.appendChild(typeof c === 'string' ? document.createTextNode(c) : c);
		}
		return n;
	}

	function num(v) { var n = parseFloat(v); return isFinite(n) ? n : 0; }
	function fmt(v) {
		var n = Math.round(num(v) * 100) / 100;
		var s = n.toLocaleString(cfg.rtl ? 'fa-IR' : 'en-US', { maximumFractionDigits: 2 });
		return s;
	}
	function money(v, cur) { return fmt(v) + ' ' + (cur || S.currency); }

	function post(op, data, done) {
		var fd = new FormData();
		var k;
		fd.append('action', 'wpyar_work');
		fd.append('nonce', cfg.nonce);
		fd.append('op', op);
		for (k in (data || {})) {
			if (Object.prototype.hasOwnProperty.call(data, k)) { fd.append(k, data[k]); }
		}
		busy = true;
		fetch(cfg.ajax, { method: 'POST', credentials: 'same-origin', body: fd })
			.then(function (r) { return r.json().catch(function () { return { success: false, data: {} }; }); })
			.then(function (j) {
				busy = false;
				if (j && j.success) {
					S = j.data;
					done && done(j.data, null);
				} else {
					done && done(null, (j && j.data && j.data.message) || T.failed);
				}
				render();
			})
			.catch(function () { busy = false; done && done(null, T.failed); render(); });
	}

	function say(msg) { flash = msg || ''; }

	/* ------------------------------------------------------------ pieces */

	function badge(status) {
		var lvl = { draft: 'muted', sent: 'info', paid: 'ok', cancelled: 'warn' }[status] || 'muted';
		return el('span', { class: 'wpyar-badge is-' + lvl, text: T[status] || status });
	}

	function btn(label, kind, fn, extra) {
		var a = { type: 'button', class: 'wpyar-btn is-' + (kind || 'secondary'), onclick: fn };
		var k;
		for (k in (extra || {})) { a[k] = extra[k]; }
		return el('button', a, label);
	}

	function iconBtn(label, glyph, fn, disabled) {
		return el('button', {
			type: 'button', class: 'wpw-ico', 'aria-label': label, title: label,
			onclick: fn, disabled: !!disabled
		}, glyph);
	}

	function field(label, input, cls) {
		return el('label', { class: 'wpyar-field ' + (cls || '') }, el('span', { class: 'wpw-lbl', text: label }), input);
	}

	function tabs() {
		function seg(id, label, count) {
			return el('button', {
				type: 'button', class: 'wpw-seg' + (view === id ? ' is-on' : ''), role: 'tab',
				'aria-selected': view === id ? 'true' : 'false',
				onclick: function () { view = id; inv = null; confirmKey = ''; say(''); render(); }
			}, label, el('span', { class: 'wpw-count', text: String(count) }));
		}
		return el('div', { class: 'wpw-segs', role: 'tablist' },
			seg('lists', T.checklists, S.checklists.length),
			seg('invoices', T.invoices, S.invoices.length));
	}

	/* --------------------------------------------------------- checklists */

	function listCard(l, idx) {
		var p = l.progress;
		var pct = p.total ? Math.round(100 * p.done / p.total) : 0;
		var isOpen = !!open[l.id];
		var head = el('div', { class: 'wpw-lhead' },
			el('button', {
				type: 'button', class: 'wpw-toggle', 'aria-expanded': isOpen ? 'true' : 'false',
				onclick: function () { open[l.id] = !isOpen; render(); }
			},
				el('span', { class: 'wpw-chev' + (isOpen ? ' is-open' : ''), 'aria-hidden': 'true', text: cfg.rtl ? '‹' : '›' }),
				el('span', { class: 'wpw-ltitle', text: l.title })),
			el('span', { class: 'wpw-prog-txt', text: p.done + ' ' + T.of + ' ' + p.total })
		);
		var bar = el('div', { class: 'wpw-bar', role: 'progressbar', 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-valuenow': String(pct) },
			el('span', { style: 'width:' + pct + '%' }));
		var card = el('section', { class: 'wpyar-card wpw-list' }, head, bar);
		if (!isOpen) { return card; }

		var tools = el('div', { class: 'wpw-tools' });
		if (editList === l.id) {
			var inp = el('input', { type: 'text', value: l.title, 'aria-label': T.listTitle, maxlength: '200' });
			inp.addEventListener('keydown', function (e) { if (e.key === 'Enter') { saveName(); } });
			var saveName = function () {
				post('list_rename', { id: l.id, title: inp.value }, function (d, err) { editList = err ? l.id : 0; say(err); });
			};
			tools.appendChild(inp);
			tools.appendChild(btn(T.save, 'primary', saveName));
			tools.appendChild(btn(T.cancel, 'ghost', function () { editList = 0; render(); }));
		} else if (confirmKey === 'l' + l.id) {
			tools.appendChild(el('span', { class: 'wpw-sure', text: T.sure }));
			tools.appendChild(btn(T.yesDelete, 'danger', function () { confirmKey = ''; post('list_delete', { id: l.id }); }));
			tools.appendChild(btn(T.cancel, 'ghost', function () { confirmKey = ''; render(); }));
		} else {
			tools.appendChild(iconBtn(T.up, '↑', function () { post('list_move', { id: l.id, dir: 'up' }); }, idx === 0));
			tools.appendChild(iconBtn(T.down, '↓', function () { post('list_move', { id: l.id, dir: 'down' }); }, idx === S.checklists.length - 1));
			tools.appendChild(btn(T.edit, 'ghost', function () { editList = l.id; render(); }));
			tools.appendChild(btn(T.delete, 'ghost', function () { confirmKey = 'l' + l.id; render(); }));
		}
		card.appendChild(tools);

		var ul = el('ul', { class: 'wpw-items' });
		if (!l.items.length) { ul.appendChild(el('li', { class: 'wpw-none', text: T.emptyItems })); }
		l.items.forEach(function (it, k) { ul.appendChild(itemRow(l, it, k)); });
		card.appendChild(ul);

		var add = el('input', { type: 'text', placeholder: T.addItem, 'aria-label': T.addItem, maxlength: '300' });
		var go = function () {
			if (!add.value.trim()) { return; }
			post('item_add', { list_id: l.id, title: add.value }, function (d, err) { say(err); });
		};
		add.addEventListener('keydown', function (e) { if (e.key === 'Enter') { e.preventDefault(); go(); } });
		card.appendChild(el('div', { class: 'wpw-add' }, add, btn(T.add, 'secondary', go)));
		return card;
	}

	function itemRow(l, it, k) {
		var li = el('li', { class: 'wpw-item' + (it.done ? ' is-done' : '') });
		if (editItem === it.id) {
			var t = el('input', { type: 'text', value: it.title, 'aria-label': T.itemTitle, maxlength: '300' });
			var n = el('input', { type: 'text', value: it.note || '', placeholder: T.note, 'aria-label': T.note, maxlength: '1000' });
			li.appendChild(el('div', { class: 'wpw-edit' }, t, n,
				el('div', { class: 'wpw-tools' },
					btn(T.save, 'primary', function () {
						post('item_edit', { id: it.id, title: t.value, note: n.value }, function (d, err) { editItem = err ? it.id : 0; say(err); });
					}),
					btn(T.cancel, 'ghost', function () { editItem = 0; render(); }))));
			return li;
		}
		var cb = el('input', { type: 'checkbox', class: 'wpw-check', 'aria-label': it.title });
		cb.checked = !!it.done;
		cb.addEventListener('change', function () {
			// optimistic: show the new state at once, the server answer replaces it
			it.done = cb.checked;
			li.classList.toggle('is-done', it.done);
			l.progress.done += it.done ? 1 : -1;
			post('item_toggle', { id: it.id, done: it.done ? '1' : '0' }, function (d, err) { say(err); });
		});
		var txt = el('span', { class: 'wpw-itxt' }, el('span', { class: 'wpw-ititle', text: it.title }));
		if (it.note) { txt.appendChild(el('span', { class: 'wpw-note', text: it.note })); }
		li.appendChild(cb);
		li.appendChild(txt);
		if (confirmKey === 'i' + it.id) {
			li.appendChild(el('span', { class: 'wpw-tools' },
				el('span', { class: 'wpw-sure', text: T.sure }),
				btn(T.yesDelete, 'danger', function () { confirmKey = ''; post('item_delete', { id: it.id }); }),
				btn(T.cancel, 'ghost', function () { confirmKey = ''; render(); })));
		} else {
			li.appendChild(el('span', { class: 'wpw-tools' },
				iconBtn(T.up, '↑', function () { post('item_move', { id: it.id, dir: 'up' }); }, k === 0),
				iconBtn(T.down, '↓', function () { post('item_move', { id: it.id, dir: 'down' }); }, k === l.items.length - 1),
				btn(T.edit, 'ghost', function () { editItem = it.id; render(); }),
				btn(T.delete, 'ghost', function () { confirmKey = 'i' + it.id; render(); })));
		}
		return li;
	}

	function listsView() {
		var box = el('div', { class: 'wpw-stack' });
		var t = el('input', { type: 'text', id: 'wpw-new-title', placeholder: T.listTitle, maxlength: '200', 'aria-describedby': 'wpw-new-err' });
		var err = el('p', { class: 'wpw-err', id: 'wpw-new-err', role: 'alert', hidden: 'hidden' });
		var go = function () {
			if (!t.value.trim()) {
				err.textContent = T.listTitle;
				err.hidden = false;
				t.setAttribute('aria-invalid', 'true');
				t.focus();
				return;
			}
			err.hidden = true;
			t.setAttribute('aria-invalid', 'false');
			post('list_add', { title: t.value }, function (d, e2) { if (!e2 && d) { say(''); } else { say(e2); } });
		};
		t.addEventListener('keydown', function (e) { if (e.key === 'Enter') { e.preventDefault(); go(); } });
		t.addEventListener('input', function () { if (t.value.trim()) { err.hidden = true; t.setAttribute('aria-invalid', 'false'); } });
		box.appendChild(el('div', { class: 'wpyar-card wpw-new' }, el('label', { class: 'wpw-lbl', for: 'wpw-new-title', text: T.newList }), el('div', { class: 'wpw-add' }, t, btn(T.create, 'primary', go)), err));
		if (!S.checklists.length) { box.appendChild(el('div', { class: 'wpyar-empty', text: T.emptyLists })); }
		S.checklists.forEach(function (l, i) { box.appendChild(listCard(l, i)); });
		return box;
	}

	/* ------------------------------------------------------------ invoices */

	function blank() {
		return { id: 0, number: S.next, title: '', currency: S.currency, items: [{ desc: '', qty: 1, price: 0 }], discount: 0, tax_percent: 0, issued_at: cfg.today, due_at: '', note: '', status: 'draft' };
	}

	function invoicesView() {
		var box = el('div', { class: 'wpw-stack' });
		box.appendChild(el('div', { class: 'wpw-bar-top' }, el('p', { class: 'wpw-hint', text: T.visibleNote }), btn(T.newInvoice, 'primary', function () { inv = blank(); say(''); render(); })));
		if (!S.invoices.length) { box.appendChild(el('div', { class: 'wpyar-empty', text: T.emptyInvoices })); return box; }
		var list = el('div', { class: 'wpyar-card wpw-inv-list' });
		S.invoices.forEach(function (v) {
			var row = el('div', { class: 'wpw-inv-row' },
				el('button', {
					type: 'button', class: 'wpw-inv-main',
					onclick: function () {
						inv = JSON.parse(JSON.stringify(v));
						inv.items = inv.items.length ? inv.items : [{ desc: '', qty: 1, price: 0 }];
						say(''); render();
					}
				},
					el('span', { class: 'wpw-inv-no', text: v.number }),
					el('span', { class: 'wpw-inv-title', text: v.title || '' }),
					badge(v.status),
					el('span', { class: 'wpw-inv-total', text: money(v.total, v.currency) })));
			list.appendChild(row);
		});
		box.appendChild(list);
		return box;
	}

	function calc(d) {
		var sub = 0;
		d.items.forEach(function (l) { sub += Math.round(num(l.qty) * num(l.price) * 100) / 100; });
		var disc = Math.min(Math.max(0, num(d.discount)), sub);
		var tax = Math.round((sub - disc) * Math.max(0, num(d.tax_percent))) / 100;
		tax = Math.round(tax * 100) / 100;
		return { sub: sub, disc: disc, tax: tax, total: Math.round((sub - disc + tax) * 100) / 100 };
	}

	function editor() {
		var d = inv;
		var locked = d.id && d.status !== 'draft' && d.status !== 'sent';
		var wrap = el('div', { class: 'wpw-stack' });
		var totals = el('div', { class: 'wpw-totals' });
		var lines = el('div', { class: 'wpw-lines' });

		function paintTotals() {
			var c = calc(d);
			totals.textContent = '';
			var r = function (k, v, strong) { totals.appendChild(el('div', { class: 'wpw-trow' + (strong ? ' is-strong' : '') }, el('span', { text: k }), el('span', { text: money(v, d.currency) }))); };
			r(T.subtotal, c.sub);
			if (c.disc > 0) { r(T.discount, -c.disc); }
			if (num(d.tax_percent) > 0) { r(T.tax + ' ' + fmt(d.tax_percent), c.tax); }
			r(T.total, c.total, true);
		}

		function bind(input, obj, key, isNum) {
			input.addEventListener('input', function () {
				obj[key] = isNum ? input.value : input.value;
				paintTotals();
			});
			return input;
		}

		function paintLines() {
			lines.textContent = '';
			lines.appendChild(el('div', { class: 'wpw-line wpw-line-head' }, el('span', { text: T.desc }), el('span', { text: T.qty }), el('span', { text: T.price }), el('span', { text: T.amount }), el('span')));
			d.items.forEach(function (l, i) {
				var desc = bind(el('input', { type: 'text', value: l.desc, 'aria-label': T.desc, maxlength: '200', disabled: !!locked }), l, 'desc');
				var qty = bind(el('input', { type: 'number', value: String(l.qty), min: '0', step: 'any', 'aria-label': T.qty, disabled: !!locked }), l, 'qty', true);
				var pr = bind(el('input', { type: 'number', value: String(l.price), min: '0', step: 'any', 'aria-label': T.price, disabled: !!locked }), l, 'price', true);
				var amt = el('span', { class: 'wpw-amt', text: fmt(num(l.qty) * num(l.price)) });
				var upd = function () { amt.textContent = fmt(num(l.qty) * num(l.price)); };
				qty.addEventListener('input', upd);
				pr.addEventListener('input', upd);
				var rm = iconBtn(T.removeLine, '×', function () { d.items.splice(i, 1); if (!d.items.length) { d.items.push({ desc: '', qty: 1, price: 0 }); } paintLines(); paintTotals(); }, !!locked);
				lines.appendChild(el('div', { class: 'wpw-line' }, desc, qty, pr, amt, rm));
			});
			if (!locked) {
				lines.appendChild(btn(T.addLine, 'ghost', function () { d.items.push({ desc: '', qty: 1, price: 0 }); paintLines(); paintTotals(); }));
			}
		}

		var head = el('div', { class: 'wpw-bar-top' },
			btn(T.back, 'ghost', function () { inv = null; confirmKey = ''; say(''); render(); }),
			d.id ? badge(d.status) : null);
		wrap.appendChild(head);

		var dis = !!locked;
		var grid = el('div', { class: 'wpyar-card wpw-form' },
			el('div', { class: 'wpyar-grid2' },
				field(T.number, bind(el('input', { type: 'text', value: d.number, maxlength: '40', disabled: dis }), d, 'number')),
				field(T.title, bind(el('input', { type: 'text', value: d.title, maxlength: '200', disabled: dis }), d, 'title')),
				field(T.currency, bind(el('input', { type: 'text', value: d.currency, maxlength: '5', disabled: dis, class: 'wpw-cur' }), d, 'currency')),
				field(T.issued, bind(el('input', { type: 'date', value: d.issued_at || '', disabled: dis }), d, 'issued_at')),
				field(T.due, bind(el('input', { type: 'date', value: d.due_at || '', disabled: dis }), d, 'due_at'))),
			el('h3', { text: T.lines }), lines,
			el('div', { class: 'wpyar-grid2' },
				field(T.discount, bind(el('input', { type: 'number', min: '0', step: 'any', value: String(d.discount || 0), disabled: dis }), d, 'discount', true)),
				field(T.tax, bind(el('input', { type: 'number', min: '0', max: '100', step: 'any', value: String(d.tax_percent || 0), disabled: dis }), d, 'tax_percent', true))),
			totals,
			field(T.note, (function () { var ta = el('textarea', { rows: '3', maxlength: '2000', disabled: dis }); ta.value = d.note || ''; ta.addEventListener('input', function () { d.note = ta.value; }); return ta; })(), 'wpw-wide'));
		wrap.appendChild(grid);
		paintLines();
		paintTotals();

		var payload = function () {
			return {
				id: d.id, number: d.number, title: d.title, currency: d.currency, issued_at: d.issued_at || '', due_at: d.due_at || '',
				discount: d.discount, tax_percent: d.tax_percent, note: d.note,
				items: JSON.stringify(d.items.map(function (l) { return { desc: l.desc, qty: num(l.qty), price: num(l.price) }; }))
			};
		};
		var save = function (then) {
			post('inv_save', payload(), function (s, err) {
				if (err) { say(err); return; }
				var saved = (s.invoices.filter(function (x) { return x.id === s.saved; })[0]) || null;
				if (then && saved) { then(saved.id); } else { inv = saved ? JSON.parse(JSON.stringify(saved)) : null; say(T.saved); }
			});
		};
		var status = function (st) {
			return function () {
				var go = function (id) { post('inv_status', { id: id, status: st }, function (s2, err2) { if (err2) { say(err2); return; } inv = JSON.parse(JSON.stringify(s2.invoices.filter(function (x) { return x.id === id; })[0] || null)); say(T.saved); }); };
				if (locked) { go(d.id); } else { save(go); }
			};
		};

		var acts = el('div', { class: 'wpw-actions' });
		if (d.status === 'draft') {
			acts.appendChild(btn(T.saveDraft, 'secondary', function () { save(); }));
			acts.appendChild(btn(T.send, 'primary', status('sent')));
		} else if (d.status === 'sent') {
			acts.appendChild(btn(T.saveChanges, 'secondary', function () { save(); }));
			acts.appendChild(btn(T.markPaid, 'primary', status('paid')));
		} else if (d.status === 'cancelled') {
			acts.appendChild(btn(T.reopen, 'secondary', status('draft')));
		}
		if (d.id) {
			acts.appendChild(el('a', { class: 'wpyar-btn is-ghost', href: cfg.print + '&id=' + d.id + '&_wpnonce=' + encodeURIComponent(cfg.nonce), target: '_blank', rel: 'noopener', text: T.print }));
		}
		if (d.id && (d.status === 'draft' || d.status === 'sent')) {
			acts.appendChild(btn(T.cancelInvoice, 'ghost', status('cancelled')));
		}
		if (d.id && (d.status === 'draft' || d.status === 'cancelled')) {
			if (confirmKey === 'v' + d.id) {
				acts.appendChild(el('span', { class: 'wpw-sure', text: T.sure }));
				acts.appendChild(btn(T.yesDelete, 'danger', function () { confirmKey = ''; post('inv_delete', { id: d.id }, function (s, err) { if (err) { say(err); } else { inv = null; } }); }));
				acts.appendChild(btn(T.cancel, 'ghost', function () { confirmKey = ''; render(); }));
			} else {
				acts.appendChild(btn(T.delete, 'danger', function () { confirmKey = 'v' + d.id; render(); }));
			}
		}
		wrap.appendChild(acts);
		return wrap;
	}

	/* ---------------------------------------------------------------- render */

	function render() {
		var keep = document.activeElement && document.activeElement.getAttribute ? document.activeElement.getAttribute('aria-label') : null;
		root.textContent = '';
		if (flash) { root.appendChild(el('div', { class: 'wpyar-flash', role: 'status', text: flash })); }
		if (inv) { root.appendChild(editor()); }
		else {
			root.appendChild(tabs());
			root.appendChild(view === 'lists' ? listsView() : invoicesView());
		}
		if (keep && !inv) {
			var f = root.querySelector('[aria-label="' + keep.replace(/"/g, '') + '"]');
			if (f && f.tagName === 'INPUT' && f.type === 'text' && !f.value) { f.focus(); }
		}
	}

	render();
	post('load', {}, function (d, err) {
		if (!err) { S.checklists.forEach(function (l) { if (S.checklists.length === 1) { open[l.id] = true; } }); }
		else { say(err); }
	});
}());
