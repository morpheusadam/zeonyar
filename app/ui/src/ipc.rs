//! Calls into the Tauri native side (`window.__TAURI_INTERNALS__.invoke`). Outside Tauri (plain
//! browser, trunk dev, screenshot tests) every call fails with `err.unknown`-style `Err`.
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

const UNKNOWN: &str = "err.unknown";

fn to_js(v: &Value) -> JsValue {
    js_sys::JSON::parse(&v.to_string()).unwrap_or(JsValue::NULL)
}

fn from_js(v: &JsValue) -> Value {
    js_sys::JSON::stringify(v)
        .ok()
        .and_then(|s| s.as_string())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null)
}

/// Pick the i18n key out of a native error (`{code, key}`); anything else is `err.unknown`.
#[must_use]
pub fn error_key(e: &Value) -> String {
    e.get("key")
        .and_then(Value::as_str)
        .filter(|k| !k.is_empty())
        .unwrap_or(UNKNOWN)
        .to_owned()
}

/// The site's own error text carried by a native error (`{code, key, message}`), or empty.
#[must_use]
pub fn error_message(e: &Value) -> String {
    e.get("message")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_owned()
}

/// A failed native call: the i18n key plus the site's own words when it sent any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub key: String,
    pub message: String,
}

impl Failure {
    fn key_only(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            message: String::new(),
        }
    }
}

/// True when a barcode-scanner permission reply means the camera may be used (`"granted"` or
/// `{"camera":"granted"}` depending on the plugin version).
#[must_use]
#[allow(dead_code)]
pub fn camera_granted(v: &Value) -> bool {
    v.as_str() == Some("granted") || v.get("camera").and_then(Value::as_str) == Some("granted")
}

/// Whether the site can be reached right now and whether the data on screen is a saved copy.
#[derive(Clone, Copy)]
pub struct Reach {
    pub down: leptos::prelude::RwSignal<bool>,
    pub cached: leptos::prelude::RwSignal<bool>,
}

thread_local! {
    static REACH: std::cell::Cell<Option<Reach>> = const { std::cell::Cell::new(None) };
    /// Owns the reachability signals. Without it they belong to whatever component asks first
    /// (the banner), die with it when the screen changes, and the next `get()` panics.
    static ROOT: leptos::prelude::Owner = leptos::prelude::Owner::new_root(None);
}
/// The app-wide reachability signals (created on first use, owned by a root that never drops).
pub fn reach() -> Reach {
    use leptos::prelude::RwSignal;
    REACH.with(|c| {
        c.get().unwrap_or_else(|| {
            let r = ROOT.with(|root| {
                root.with(|| Reach {
                    down: RwSignal::new(false),
                    cached: RwSignal::new(false),
                })
            });
            c.set(Some(r));
            r
        })
    })
}
/// True for errors that mean "the site cannot be reached" (not a problem with one request).
#[must_use]
pub fn is_unreachable(key: &str) -> bool {
    matches!(key, "err.offline" | "err.timeout")
}

/// Invoke a native command. `Err` holds the i18n key of the plain-language message. Calls to the
/// site (`api_*`) also feed the reachability banner.
pub async fn invoke(cmd: &str, args: Value) -> Result<Value, String> {
    let res = invoke_raw(cmd, args).await;
    note_reach(cmd, res.as_ref().map_err(String::as_str));
    res
}

/// Like `invoke`, but a failure also carries the site's own error text (chat shows it).
pub async fn invoke_full(cmd: &str, args: Value) -> Result<Value, Failure> {
    let res = call_native(cmd, args).await;
    note_reach(cmd, res.as_ref().map_err(|f| f.key.as_str()));
    res
}

/// Feed the reachability banner from the outcome of an `api_*` call.
fn note_reach(cmd: &str, res: Result<&Value, &str>) {
    use leptos::prelude::Set;
    if !cmd.starts_with("api_") {
        return;
    }
    let r = reach();
    match res {
        Ok(v) => {
            r.down.set(false);
            if cmd == "api_get" {
                r.cached.set(v["cached"].as_bool() == Some(true));
            }
        }
        Err(k) if is_unreachable(k) => r.down.set(true),
        Err(_) => {}
    }
}

async fn invoke_raw(cmd: &str, args: Value) -> Result<Value, String> {
    call_native(cmd, args).await.map_err(|f| f.key)
}

async fn call_native(cmd: &str, args: Value) -> Result<Value, Failure> {
    let unknown = || Failure::key_only(UNKNOWN);
    let internals = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"__TAURI_INTERNALS__".into()).ok())
        .filter(|v| !v.is_undefined())
        .ok_or_else(unknown)?;
    let f: js_sys::Function = js_sys::Reflect::get(&internals, &"invoke".into())
        .ok()
        .and_then(|f| f.dyn_into().ok())
        .ok_or_else(unknown)?;
    let p = f
        .call2(&internals, &cmd.into(), &to_js(&args))
        .map_err(|_| unknown())?;
    let p: js_sys::Promise = p.dyn_into().map_err(|_| unknown())?;
    // Never wait forever: if the native side does not answer in 40 s, report a timeout.
    let timeout = js_sys::Promise::new(&mut |resolve, _| {
        let cb = wasm_bindgen::closure::Closure::once_into_js(move || {
            let _ = resolve.call1(&JsValue::NULL, &JsValue::from_str("__timeout__"));
        });
        if let Some(w) = web_sys::window() {
            let _ =
                w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), 40_000);
        }
    });
    let race = js_sys::Promise::race(&js_sys::Array::of2(&p, &timeout));
    match JsFuture::from(race).await {
        Ok(v) if v.as_string().as_deref() == Some("__timeout__") => {
            Err(Failure::key_only("err.timeout"))
        }
        Ok(v) => Ok(from_js(&v)),
        Err(e) => {
            let e = from_js(&e);
            Err(Failure {
                key: error_key(&e),
                message: error_message(&e),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn camera_permission_replies() {
        assert!(camera_granted(&json!("granted")));
        assert!(camera_granted(&json!({"camera":"granted"})));
        assert!(!camera_granted(&json!("denied")));
        assert!(!camera_granted(&json!("prompt")));
        assert!(!camera_granted(&Value::Null));
    }

    #[test]
    fn unreachable_keys() {
        assert!(is_unreachable("err.offline"));
        assert!(is_unreachable("err.timeout"));
        assert!(!is_unreachable("err.server"));
        assert!(!is_unreachable("err.no_permission"));
    }

    #[test]
    fn carries_the_sites_own_text() {
        let e = json!({"code":"unknown","key":"err.unknown","message":"  File is too large  "});
        assert_eq!(error_message(&e), "File is too large");
        assert_eq!(error_message(&json!({"key":"err.offline"})), "");
        assert_eq!(error_message(&Value::Null), "");
    }

    #[test]
    fn picks_key_or_unknown() {
        assert_eq!(
            error_key(&json!({"code":"badlogin","key":"err.bad_login"})),
            "err.bad_login"
        );
        assert_eq!(error_key(&json!({"code":"x","key":""})), UNKNOWN);
        assert_eq!(error_key(&Value::Null), UNKNOWN);
    }
}
