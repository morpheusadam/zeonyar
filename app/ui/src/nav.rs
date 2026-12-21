//! Back-button stack. Every "layer" (a sheet, a sub-screen, a non-home tab) owns exactly one
//! browser-history entry. Android back (WebView history back) pops the top layer and closes it;
//! with no layer left the history is empty, so back leaves the app. Plain history API, so it
//! works in the Tauri WebView and in a browser alike.
use leptos::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;

type Close = Rc<dyn Fn()>;

thread_local! {
    static LAYERS: RefCell<Vec<(u32, Close)>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<u32> = const { Cell::new(1) };
    /// popstate events we caused ourselves (closing a layer from the UI) and must ignore.
    static SILENT: Cell<u32> = const { Cell::new(0) };
    /// history entries to drop on the next tick (batched into one `history.go(-n)`).
    static DROP: Cell<u32> = const { Cell::new(0) };
    static READY: Cell<bool> = const { Cell::new(false) };
}

fn history() -> Option<web_sys::History> {
    web_sys::window().and_then(|w| w.history().ok())
}

fn install() {
    if READY.replace(true) {
        return;
    }
    let Some(win) = web_sys::window() else { return };
    let cb = Closure::<dyn Fn()>::new(|| {
        if SILENT.get() > 0 {
            SILENT.set(SILENT.get() - 1);
            return;
        }
        let top = LAYERS.with(|l| l.borrow_mut().pop());
        if let Some((_, close)) = top {
            close();
        }
    });
    let _ = win.add_event_listener_with_callback("popstate", cb.as_ref().unchecked_ref());
    cb.forget();
}

/// Add a layer; `close` runs when the user presses back.
pub fn push(close: impl Fn() + 'static) -> u32 {
    install();
    let id = NEXT.get();
    NEXT.set(id + 1);
    LAYERS.with(|l| l.borrow_mut().push((id, Rc::new(close))));
    if let Some(h) = history() {
        let _ = h.push_state(&JsValue::NULL, "");
    }
    id
}

/// Remove a layer that the UI closed itself (X button, scrim, save): drop its history entry.
pub fn release(id: u32) {
    let removed = LAYERS.with(|l| {
        let mut l = l.borrow_mut();
        l.iter().position(|(i, _)| *i == id).map(|p| l.remove(p))
    });
    if removed.is_none() {
        return; // already closed by the back button
    }
    DROP.set(DROP.get() + 1);
    if DROP.get() == 1 {
        leptos::task::spawn_local(async {
            tick().await;
            let n = DROP.replace(0);
            if n > 0 {
                SILENT.set(SILENT.get() + 1);
                if let Some(h) = history() {
                    let _ = h.go_with_delta(-(n as i32));
                }
            }
        });
    }
}

async fn tick() {
    let p = js_sys::Promise::new(&mut |res, _| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&res, 0);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}

fn alive(id: u32) -> bool {
    LAYERS.with(|l| l.borrow().iter().any(|(i, _)| *i == id))
}

/// While `active()` is true the component owns one back layer; back runs `close`.
pub fn guard(
    active: impl Fn() -> bool + 'static,
    close: impl Fn() + Clone + Send + Sync + 'static,
) {
    let id: RwSignal<Option<u32>> = RwSignal::new(None);
    Effect::new(move |_| {
        if active() {
            if !id.get_untracked().is_some_and(alive) {
                id.set(Some(push(close.clone())));
            }
        } else if let Some(i) = id.get_untracked() {
            id.set(None);
            release(i);
        }
    });
    on_cleanup(move || {
        if let Some(i) = id.try_get_untracked().flatten() {
            release(i);
        }
    });
}
