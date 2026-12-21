//! Voice dictation through the WebView's speech recognition. Feature-detected: when the WebView has
//! none (many Android WebViews), `available()` is false and the microphone button is not shown.
use wasm_bindgen_futures::JsFuture;

/// True when this WebView can do speech recognition.
pub fn available() -> bool {
    crate::glue::call("voiceAvailable", &[])
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// Start listening (call from the tap handler). `lang` = "fa" or "en".
pub fn start(lang: &str) -> Result<js_sys::Promise, String> {
    let tag = if lang == "fa" { "fa-IR" } else { "en-GB" };
    crate::glue::call_promise("voiceListen", &[tag.into()])
}

/// Wait for the spoken text ("" = nothing heard).
pub async fn finish(p: js_sys::Promise) -> Result<String, String> {
    JsFuture::from(p)
        .await
        .map(|v| v.as_string().unwrap_or_default())
        .map_err(|e| e.as_string().unwrap_or_else(|| "err.unknown".to_owned()))
}
