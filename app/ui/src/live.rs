//! Live search plumbing: a quiet-period debounce and a "latest request wins" guard.
//! Tauri `invoke` cannot be aborted, so a stale answer is dropped when it arrives instead.
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

/// Wait this long after the last keystroke before searching.
pub const QUIET_MS: i32 = 300;

thread_local! {
    static TICKETS: RefCell<HashMap<&'static str, u32>> = RefCell::new(HashMap::new());
}

/// Start a new request for `key`; every older ticket becomes stale.
pub fn ticket(key: &'static str) -> u32 {
    TICKETS.with(|t| {
        let mut t = t.borrow_mut();
        let n = t.entry(key).or_insert(0);
        *n += 1;
        *n
    })
}

/// True while `t` is still the newest ticket of `key`.
pub fn is_current(key: &'static str, t: u32) -> bool {
    TICKETS.with(|m| m.borrow().get(key).copied() == Some(t))
}

/// Run `f` once typing has paused for [`QUIET_MS`]; a newer call for the same key replaces it.
pub fn after_quiet(key: &'static str, f: impl FnOnce() + 'static) {
    let t = ticket(key);
    let cb = Closure::once_into_js(move || {
        if is_current(key, t) {
            f();
        }
    });
    if let Some(w) = web_sys::window() {
        let _ =
            w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), QUIET_MS);
    }
}

/// Minimum gap between two accepted taps on a wizard button.
pub const TAP_GAP_MS: f64 = 250.0;

/// A tap is real when at least [`TAP_GAP_MS`] passed since the last accepted one.
#[must_use]
pub fn tap_allowed(now: f64, last: f64) -> bool {
    now - last >= TAP_GAP_MS
}

thread_local! {
    static LAST_TAP: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// Guard for step buttons: drops a ghost or double tap that the WebView re-dispatches onto the
/// next step (the device showed onboarding at step 2/3 and Next skipping a step).
pub fn accept_tap() -> bool {
    let now = js_sys::Date::now();
    LAST_TAP.with(|l| {
        if tap_allowed(now, l.get()) {
            l.set(now);
            true
        } else {
            false
        }
    })
}

/// Start the quiet window now (a screen just appeared; taps right after it are ghosts).
pub fn arm_tap() {
    LAST_TAP.with(|l| l.set(js_sys::Date::now()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ghost_taps_are_dropped() {
        assert!(!tap_allowed(1100.0, 1000.0));
        assert!(tap_allowed(1300.0, 1000.0));
    }

    #[test]
    fn newest_ticket_wins() {
        let a = ticket("t-a");
        let b = ticket("t-a");
        assert!(!is_current("t-a", a));
        assert!(is_current("t-a", b));
    }

    #[test]
    fn keys_are_independent() {
        let a = ticket("t-b1");
        let _ = ticket("t-b2");
        assert!(is_current("t-b1", a));
    }
}
