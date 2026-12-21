//! Phone photo pick + compression: the system file picker (camera or gallery), the image is drawn
//! on a canvas at the size `wpyar_core::posts::fit_dimensions` gives and re-encoded as JPEG.
use wasm_bindgen_futures::JsFuture;
use wpyar_core::posts::{fit_dimensions, PHOTO_MAX_SIDE};

/// Open the picker. MUST be called synchronously from the tap handler (browsers only allow the
/// picker inside a user gesture); await the returned promise afterwards.
pub fn open_picker() -> Result<js_sys::Promise, String> {
    crate::glue::call_promise("photoPick", &[])
}

/// Wait for the choice, compress it, return (file name ending .jpg, base64 JPEG). `Ok(None)` = cancelled.
pub async fn finish(p: js_sys::Promise) -> Result<Option<(String, String)>, String> {
    let info = JsFuture::from(p)
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| "err.unknown".to_owned()))?
        .as_string()
        .unwrap_or_default();
    if info.is_empty() {
        return Ok(None);
    }
    let v: serde_json::Value = serde_json::from_str(&info).map_err(|_| "err.unknown".to_owned())?;
    let dim = |k: &str| u32::try_from(v[k].as_u64().unwrap_or(0)).unwrap_or(0);
    let (w, h) = fit_dimensions(dim("w"), dim("h"), PHOTO_MAX_SIDE);
    let promise = crate::glue::call_promise("photoEncode", &[w.into(), h.into(), 0.82_f64.into()])?;
    let b64 = JsFuture::from(promise)
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| "err.unknown".to_owned()))?
        .as_string()
        .unwrap_or_default();
    let stem = v["name"].as_str().unwrap_or("photo");
    let stem = stem.rsplit_once('.').map_or(stem, |(a, _)| a);
    Ok(Some((format!("{stem}.jpg"), b64)))
}
