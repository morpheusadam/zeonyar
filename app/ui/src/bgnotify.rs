//! Keeps background notifications in step with the open app: sync after start-up, poll while
//! the app is open, and open the right screen when a notification was tapped.
use crate::dashboard::demo_requested;
use crate::ipc::invoke;
use crate::shell::Screen;
use leptos::prelude::*;
use serde_json::{json, Value};
use wasm_bindgen::JsCast;
use wpyar_core::i18n::Lang;

/// How often the open app asks the worker to look for news.
const POLL_MS: i32 = 60_000;

fn visible() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .is_some_and(|d| !d.hidden())
}

fn in_app(screen: RwSignal<Screen>) -> bool {
    matches!(screen.try_get_untracked(), Some(Screen::Main(_)))
}

async fn poll_now() {
    let _ = invoke("notify_poll_now", json!({})).await;
}

fn schedule(screen: RwSignal<Screen>) {
    let cb = wasm_bindgen::closure::Closure::once_into_js(move || {
        if visible() && in_app(screen) {
            leptos::task::spawn_local(poll_now());
            crate::chat::refresh_unread();
        }
        schedule(screen);
    });
    if let Some(w) = web_sys::window() {
        let _ =
            w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), POLL_MS);
    }
}

/// Start the in-app polling timer and the "back to foreground" hook. Call once from the Shell.
pub fn start(screen: RwSignal<Screen>) {
    if demo_requested() {
        return;
    }
    schedule(screen);
    let _ = window_event_listener(leptos::ev::visibilitychange, move |_| {
        if visible() {
            leptos::task::spawn_local(resume(screen));
        }
    });
}

/// After the session is restored: push sites/prefs to the worker, then handle a tapped
/// notification and poll once.
pub async fn after_start(screen: RwSignal<Screen>, lang: Lang) {
    if demo_requested() {
        return;
    }
    crate::notify::auto_enable().await;
    crate::notify::sync(lang).await;
    resume(screen).await;
}

async fn resume(screen: RwSignal<Screen>) {
    if !in_app(screen) {
        return;
    }
    crate::chat::refresh_unread();
    if let Ok(v) = invoke("notify_launch", json!({})).await {
        open_target(screen, &v).await;
    }
    poll_now().await;
}

/// Tab of the bottom bar a notification target belongs to.
fn tab_for(target: &str) -> usize {
    if target.starts_with("order:") {
        3
    } else if target.starts_with("product:") {
        2
    } else if target.starts_with("work:") {
        4
    } else {
        0
    }
}

/// A tapped notification that belongs to the chat screen (event type or `chat` target).
fn is_chat(kind: &str, target: &str) -> bool {
    kind == "chat_message" || target == "chat" || target.starts_with("chat:")
}

/// A tapped notification that belongs to the Project/Work screen.
fn is_work(kind: &str, target: &str) -> bool {
    kind == "work" || target == "work" || target.starts_with("work:")
}

async fn open_target(screen: RwSignal<Screen>, v: &Value) {
    let site = v["site"].as_str().unwrap_or_default();
    let target = v["target"].as_str().unwrap_or_default();
    if site.is_empty() && target.is_empty() {
        return;
    }
    if v["type"].as_str() == Some("reconnect") || target == "reconnect" {
        let _ = screen.try_set(Screen::Login);
        return;
    }
    if !site.is_empty() {
        let active = invoke("sites", json!({}))
            .await
            .ok()
            .and_then(|rows| {
                rows.as_array()?
                    .iter()
                    .find(|s| s["active"].as_bool() == Some(true))
                    .and_then(|s| s["site"].as_str().map(str::to_owned))
            })
            .unwrap_or_default();
        if active != site {
            let _ = invoke("switch_site", json!({ "site": site })).await;
        }
    }
    if is_chat(v["type"].as_str().unwrap_or_default(), target) {
        // The hash is the route: the shell moves to the More tab with the chat open.
        if let Some(loc) = web_sys::window().map(|w| w.location()) {
            let _ = loc.set_hash(&crate::route::path_of(
                Screen::Main(4),
                crate::chat::MORE_ID,
            ));
        }
        return;
    }
    if is_work(v["type"].as_str().unwrap_or_default(), target) {
        if let Some(loc) = web_sys::window().map(|w| w.location()) {
            let _ = loc.set_hash(&crate::route::path_of(
                Screen::Main(4),
                crate::work::MORE_ID,
            ));
        }
        return;
    }
    let _ = screen.try_set(Screen::Main(tab_for(target)));
}

#[cfg(test)]
mod tests {
    use super::{is_chat, is_work, tab_for};

    #[test]
    fn chat_taps_are_recognised() {
        assert!(is_chat("chat_message", ""));
        assert!(is_chat("", "chat"));
        assert!(is_chat("", "chat:42"));
        assert!(!is_chat("order", "order:12"));
        assert!(!is_chat("", "chatty"));
    }

    #[test]
    fn work_taps_are_recognised() {
        assert!(is_work("work", ""));
        assert!(is_work("", "work:checklist"));
        assert!(!is_work("order", "order:12"));
    }

    #[test]
    fn targets_pick_the_tab() {
        assert_eq!(tab_for("order:12"), 3);
        assert_eq!(tab_for("product:5"), 2);
        assert_eq!(tab_for("work:checklist"), 4);
        assert_eq!(tab_for("dashboard"), 0);
        assert_eq!(tab_for(""), 0);
    }
}
