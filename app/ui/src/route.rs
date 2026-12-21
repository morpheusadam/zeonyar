//! Hash routes: the address bar (`#/more/comments`) mirrors the shell state, and a pasted or
//! restored hash restores it. History entries stay owned by `nav.rs` (back layers); routes only
//! rewrite the current entry, so back-button behaviour is identical. Legacy `#key=value` hashes
//! (golden screenshots, demo flags) are left alone: no route is written over them.
use crate::shell::Screen;
use leptos::prelude::*;
use wasm_bindgen::prelude::*;

/// More sub-screens: 1 comments, 2 messages, 3 notifications, 4 media, 5 sites, 6 settings,
/// 7 notification settings, 8 plugin pages. 0 = the menu itself.
const MORE: [&str; 15] = [
    "",
    "comments",
    "messages",
    "notifications",
    "media",
    "sites",
    "settings",
    "notify",
    "pages",
    "customers",
    "coupons",
    "reports",
    "products",
    "chat",
    "work",
];
const TAB: [&str; 7] = [
    "", "posts", "products", "orders", "more", "store", "settings",
];

/// Shared by the shell and the More tab so the route can read and drive the sub-screen.
#[derive(Clone, Copy)]
pub struct MoreView(pub RwSignal<u8>);

/// `/path` for a state (no leading `#`).
#[must_use]
pub fn path_of(screen: Screen, more: u8) -> String {
    match screen {
        Screen::Onboarding(i) => format!("/onboarding/{}", u32::from(i) + 1),
        Screen::Login => "/login".into(),
        Screen::Direct => "/login/direct".into(),
        Screen::Code => "/login/code".into(),
        Screen::NotifySetup => "/login/notifications".into(),
        Screen::Main(t) => {
            let t = t.min(6);
            if t == 4 && more > 0 && usize::from(more) < MORE.len() {
                format!("/more/{}", MORE[usize::from(more)])
            } else {
                format!("/{}", TAB[t])
            }
        }
    }
}

/// State for a hash such as `#/more/comments`. `None` for anything that is not a route.
#[must_use]
pub fn parse(hash: &str) -> Option<(Screen, u8)> {
    let p = hash.strip_prefix("#/")?;
    let p = p.split('?').next().unwrap_or("").trim_end_matches('/');
    let mut it = p.splitn(2, '/');
    let head = it.next().unwrap_or("");
    let rest = it.next().unwrap_or("");
    let s = match head {
        "" => (Screen::Main(0), 0),
        "onboarding" => {
            let n: u8 = rest.parse().unwrap_or(1);
            (Screen::Onboarding(n.clamp(1, 3) - 1), 0)
        }
        "login" => match rest {
            "direct" => (Screen::Direct, 0),
            "code" => (Screen::Code, 0),
            "notifications" => (Screen::NotifySetup, 0),
            _ => (Screen::Login, 0),
        },
        h => {
            let t = TAB.iter().position(|x| *x == h)?;
            let more = if t == 4 {
                MORE.iter()
                    .position(|x| !x.is_empty() && *x == rest)
                    .unwrap_or(0)
            } else {
                0
            };
            (Screen::Main(t), u8::try_from(more).unwrap_or(0))
        }
    };
    Some(s)
}

fn hash() -> String {
    web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default()
}

/// The route in the address bar, if it holds one.
#[must_use]
pub fn current() -> Option<(Screen, u8)> {
    parse(&hash())
}

/// Rewrite the address bar for this state (current history entry, no new one). Skipped while a
/// legacy `#key=value` hash is in use.
pub fn write(screen: Screen, more: u8) {
    let h = hash();
    if !(h.is_empty() || h.starts_with("#/")) {
        return;
    }
    let want = format!("#{}", path_of(screen, more));
    if h == want || (h.is_empty() && want == "#/") {
        return;
    }
    if let Some(hist) = web_sys::window().and_then(|w| w.history().ok()) {
        let _ = hist.replace_state_with_url(&JsValue::NULL, "", Some(&want));
    }
}

/// Call `f` when the user edits the hash by hand or a link changes it. History traversal (back)
/// is owned by `nav.rs`: its `hashchange` is ignored and `resync` runs afterwards so the
/// address matches the screen again.
pub fn on_change(f: impl Fn(Screen, u8) + 'static, resync: impl Fn() + 'static) {
    use std::cell::Cell;
    use std::rc::Rc;
    let Some(win) = web_sys::window() else { return };
    let popped = Rc::new(Cell::new(false));
    let resync = Rc::new(resync);
    let p = popped.clone();
    let w2 = win.clone();
    let pop = Closure::<dyn Fn()>::new(move || {
        p.set(true);
        let p2 = p.clone();
        let rs = resync.clone();
        let done = Closure::once_into_js(move || {
            p2.set(false);
            rs();
        });
        let resync_later =
            w2.set_timeout_with_callback_and_timeout_and_arguments_0(done.unchecked_ref(), 30);
        let _ = resync_later;
    });
    let _ = win.add_event_listener_with_callback("popstate", pop.as_ref().unchecked_ref());
    pop.forget();
    let cb = Closure::<dyn Fn()>::new(move || {
        if popped.get() {
            return;
        }
        if let Some((s, m)) = current() {
            f(s, m);
        }
    });
    let _ = win.add_event_listener_with_callback("hashchange", cb.as_ref().unchecked_ref());
    cb.forget();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        for s in [
            Screen::Onboarding(0),
            Screen::Onboarding(2),
            Screen::Login,
            Screen::Direct,
            Screen::Code,
            Screen::NotifySetup,
            Screen::Main(0),
            Screen::Main(1),
            Screen::Main(3),
            Screen::Main(4),
            Screen::Main(5),
            Screen::Main(6),
        ] {
            let p = format!("#{}", path_of(s, 0));
            assert_eq!(parse(&p), Some((s, 0)), "{p}");
        }
        for m in 1..=14u8 {
            let p = format!("#{}", path_of(Screen::Main(4), m));
            assert_eq!(parse(&p), Some((Screen::Main(4), m)), "{p}");
        }
    }

    #[test]
    fn more_is_a_real_route() {
        assert_eq!(path_of(Screen::Main(4), 0), "/more");
        assert_eq!(parse("#/more"), Some((Screen::Main(4), 0)));
        assert_eq!(parse("#/more/comments"), Some((Screen::Main(4), 1)));
        assert_eq!(parse("#/more/chat"), Some((Screen::Main(4), 13)));
        assert_eq!(path_of(Screen::Main(4), 13), "/more/chat");
        assert_eq!(parse("#/more/nope"), Some((Screen::Main(4), 0)));
    }

    #[test]
    fn non_routes_are_ignored() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("#screen=main1&lang=en"), None);
        assert_eq!(parse("#/bogus"), None);
    }
}
