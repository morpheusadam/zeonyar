//! Typed access to the CSP-safe JS helpers in `glue.js` (`window.__wy`). Never use
//! `js_sys::Function::new*` / `eval`: the release CSP has no `unsafe-eval`, so they throw.
use wasm_bindgen::{JsCast, JsValue};

/// Call `window.__wy[name](args...)`.
pub fn call(name: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let ns = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("__wy"))?;
    let f: js_sys::Function = js_sys::Reflect::get(&ns, &JsValue::from_str(name))?.dyn_into()?;
    let arr = js_sys::Array::new();
    for a in args {
        arr.push(a);
    }
    f.apply(&ns, &arr)
}

/// Like [`call`] for helpers that return a Promise.
pub fn call_promise(name: &str, args: &[JsValue]) -> Result<js_sys::Promise, String> {
    call(name, args)
        .map(js_sys::Promise::from)
        .map_err(|_| "err.unknown".to_owned())
}
