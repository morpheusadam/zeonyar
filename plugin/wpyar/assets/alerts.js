(function () {
	'use strict';
	var T = window.wpyarTg || {};
	function post(data) {
		var fd = new FormData();
		Object.keys(data).forEach(function (k) { fd.append(k, data[k]); });
		fd.append('nonce', T.nonce);
		return fetch(T.ajax, { method: 'POST', credentials: 'same-origin', body: fd }).then(function (r) { return r.json(); });
	}
	function card(el) { return el.closest('.wpyar-tg'); }
	function say(node, text, kind) {
		if (!node) { return; }
		node.textContent = text || '';
		node.setAttribute('data-kind', kind || '');
	}
	document.addEventListener('change', function (e) {
		var t = e.target;
		if (t && t.name === 'provider' && t.type === 'radio') {
			var c = card(t);
			if (c) { c.setAttribute('data-provider', t.value); }
		}
	});
	document.addEventListener('click', function (e) {
		var b = e.target.closest ? e.target.closest('[data-wpyar-eye],[data-wpyar-detect],[data-wpyar-test],[data-wpyar-chip]') : null;
		if (!b) { return; }
		var c = card(b);
		if (!c) { return; }
		if (b.hasAttribute('data-wpyar-eye')) {
			var inp = c.querySelector('#wpyar-token');
			var show = inp.type === 'password';
			inp.type = show ? 'text' : 'password';
			b.textContent = show ? T.hide : T.show;
			b.setAttribute('aria-pressed', show ? 'true' : 'false');
		} else if (b.hasAttribute('data-wpyar-chip')) {
			var chat = c.querySelector('#wpyar-chat');
			chat.value = b.getAttribute('data-wpyar-chip');
			chat.dispatchEvent(new Event('input', { bubbles: true }));
		} else if (b.hasAttribute('data-wpyar-detect')) {
			var msg = c.querySelector('[data-wpyar-detect-msg]');
			var chips = c.querySelector('[data-wpyar-chips]');
			var prov = c.querySelector('input[name=provider]:checked');
			b.disabled = true;
			say(msg, T.working, '');
			post({
				action: 'wpyar_detect_chat',
				token: c.querySelector('#wpyar-token').value,
				provider: prov ? prov.value : ''
			}).then(function (r) {
				chips.textContent = '';
				if (r && r.ok) {
					var chat2 = c.querySelector('#wpyar-chat');
					chat2.value = r.chat;
					chat2.dispatchEvent(new Event('input', { bubbles: true }));
					say(msg, T.found + ': ' + (r.title || r.chat), 'ok');
					(r.chats || []).forEach(function (x) {
						var a = document.createElement('button');
						a.type = 'button';
						a.className = 'wpyar-chip';
						a.setAttribute('data-wpyar-chip', x.id);
						a.textContent = (x.title || '') + ' ' + x.id;
						chips.appendChild(a);
					});
				} else {
					say(msg, (r && r.message) || T.failed, 'err');
				}
			}).catch(function () { say(msg, T.failed, 'err'); }).then(function () { b.disabled = false; });
		} else if (b.hasAttribute('data-wpyar-test')) {
			var tm = c.querySelector('[data-wpyar-test-msg]');
			b.disabled = true;
			say(tm, T.working, '');
			post({ action: 'wpyar_mirror_test' }).then(function (r) {
				say(tm, (r && r.message) || T.failed, r && r.ok ? 'ok' : 'err');
			}).catch(function () { say(tm, T.failed, 'err'); }).then(function () { b.disabled = false; });
		}
	});
})();
