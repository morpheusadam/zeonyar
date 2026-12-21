use std::path::PathBuf;
use tauri::{Manager, State};
use wpyar_core::connect::DirectLogin;
use wpyar_native::bridge::{
    Bridge, BridgeError, HttpRequestDto, HttpResponseDto, SessionDto, SiteDto,
};

/// The WebView reports a Rust panic or JS error here; it lands in logcat (tag "wpyar", "panic:").
#[tauri::command]
fn log_panic(msg: String) {
    wpyar_native::panic_log(&msg);
}

#[tauri::command]
async fn http_send(
    b: State<'_, std::sync::Arc<Bridge>>,
    req: HttpRequestDto,
) -> Result<HttpResponseDto, BridgeError> {
    let b = b.inner().clone();
    tauri::async_runtime::spawn_blocking(move || b.http_send(req))
        .await
        .map_err(|_| BridgeError {
            code: "unknown".into(),
            key: "err.unknown".into(),
            message: String::new(),
        })?
}

async fn blocking<T: Send + 'static>(
    b: &State<'_, std::sync::Arc<Bridge>>,
    f: impl FnOnce(&Bridge) -> Result<T, BridgeError> + Send + 'static,
) -> Result<T, BridgeError> {
    let b = b.inner().clone();
    tauri::async_runtime::spawn_blocking(move || f(&b))
        .await
        .map_err(|_| BridgeError {
            code: "unknown".into(),
            key: "err.unknown".into(),
            message: String::new(),
        })?
}

#[tauri::command]
async fn connect_direct(
    b: State<'_, std::sync::Arc<Bridge>>,
    site: String,
    login_path: String,
    username: String,
    password: String,
    device_name: String,
) -> Result<SessionDto, BridgeError> {
    blocking(&b, move |b| {
        b.connect_direct(&DirectLogin {
            site,
            login_path,
            username,
            password,
            device_name,
        })
    })
    .await
}

#[tauri::command]
async fn connect_code(
    b: State<'_, std::sync::Arc<Bridge>>,
    site: String,
    code: String,
    device_name: String,
) -> Result<SessionDto, BridgeError> {
    blocking(&b, move |b| b.connect_code(&site, &code, &device_name)).await
}

#[cfg(mobile)]
#[tauri::command]
async fn connect_browser(
    app: tauri::AppHandle,
    b: State<'_, std::sync::Arc<Bridge>>,
    site: String,
    url: String,
) -> Result<SessionDto, BridgeError> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    let unknown = || BridgeError {
        code: "unknown".into(),
        key: "err.unknown".into(),
        message: String::new(),
    };
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let parsed: tauri::Url = url.parse().map_err(|_| unknown())?;
    let win = WebviewWindowBuilder::new(&app, "authorize", WebviewUrl::External(parsed))
        .on_navigation(move |u| {
            if u.scheme() == "wpyar" {
                let _ = tx.send(u.to_string());
                false
            } else {
                true
            }
        })
        .build()
        .map_err(|_| unknown())?;
    let cb = tauri::async_runtime::spawn_blocking(move || {
        rx.recv_timeout(std::time::Duration::from_secs(600)).ok()
    })
    .await
    .map_err(|_| unknown())?;
    let _ = win.close();
    let cb = cb.ok_or_else(unknown)?;
    blocking(&b, move |b| b.connect_callback(&site, &cb)).await
}
#[tauri::command]
async fn connect_qr(
    b: State<'_, std::sync::Arc<Bridge>>,
    text: String,
    device_name: String,
) -> Result<SessionDto, BridgeError> {
    blocking(&b, move |b| b.connect_qr(&text, &device_name)).await
}

#[tauri::command]
async fn api_get(
    b: State<'_, std::sync::Arc<Bridge>>,
    path: String,
) -> Result<serde_json::Value, BridgeError> {
    blocking(&b, move |b| b.api_get(&path)).await
}

#[tauri::command]
async fn api_send(
    b: State<'_, std::sync::Arc<Bridge>>,
    method: String,
    path: String,
    body: serde_json::Value,
) -> Result<serde_json::Value, BridgeError> {
    blocking(&b, move |b| b.api_send(&method, &path, &body)).await
}
#[tauri::command]
async fn api_upload(
    b: State<'_, std::sync::Arc<Bridge>>,
    filename: String,
    mime: String,
    data: String,
) -> Result<serde_json::Value, BridgeError> {
    blocking(&b, move |b| b.api_upload(&filename, &mime, &data)).await
}

/// One page of the chat thread (live, never cached). Raw JSON, parsed by the UI.
#[tauri::command]
async fn api_chat_page(
    b: State<'_, std::sync::Arc<Bridge>>,
    after_id: i64,
    before_id: Option<i64>,
    limit: u32,
) -> Result<serde_json::Value, BridgeError> {
    blocking(&b, move |b| b.chat_page(after_id, before_id, limit)).await
}

#[tauri::command]
async fn api_chat_send(
    b: State<'_, std::sync::Arc<Bridge>>,
    text: String,
) -> Result<serde_json::Value, BridgeError> {
    blocking(&b, move |b| b.chat_send(&text)).await
}

#[tauri::command]
async fn api_chat_upload(
    b: State<'_, std::sync::Arc<Bridge>>,
    filename: String,
    mime: String,
    data: String,
    caption: String,
) -> Result<serde_json::Value, BridgeError> {
    blocking(&b, move |b| {
        b.chat_upload(&filename, &mime, &data, &caption)
    })
    .await
}

#[tauri::command]
async fn api_chat_delete(
    b: State<'_, std::sync::Arc<Bridge>>,
    id: i64,
) -> Result<serde_json::Value, BridgeError> {
    blocking(&b, move |b| b.chat_delete(id)).await
}

#[tauri::command]
async fn api_chat_read(
    b: State<'_, std::sync::Arc<Bridge>>,
    last_id: i64,
) -> Result<serde_json::Value, BridgeError> {
    blocking(&b, move |b| b.chat_read(last_id)).await
}

/// Fetch one chat attachment (`{mime, size, b64}`). With `save`, also write it to the phone
/// Downloads folder under `name` and add its `path`.
#[tauri::command]
async fn api_chat_file(
    app: tauri::AppHandle,
    b: State<'_, std::sync::Arc<Bridge>>,
    id: i64,
    save: bool,
    name: String,
) -> Result<serde_json::Value, BridgeError> {
    let mut v = blocking(&b, move |b| b.chat_file(id)).await?;
    if save {
        let mut dirs = vec![PathBuf::from("/storage/emulated/0/Download")];
        if let Ok(d) = app.path().download_dir() {
            dirs.push(d);
        }
        if let Ok(d) = app.path().app_data_dir() {
            dirs.push(d.join("downloads"));
        }
        let bytes = v["b64"]
            .as_str()
            .and_then(wpyar_core::http::base64_decode)
            .unwrap_or_default();
        let path =
            wpyar_native::download::save_first(&dirs, &name, &bytes).map_err(|_| BridgeError {
                code: "unknown".into(),
                key: "err.unknown".into(),
                message: String::new(),
            })?;
        v["path"] = serde_json::Value::String(path.to_string_lossy().into_owned());
    }
    Ok(v)
}

#[tauri::command]
fn session(b: State<'_, std::sync::Arc<Bridge>>) -> Option<SessionDto> {
    b.session()
}

#[tauri::command]
fn sites(b: State<'_, std::sync::Arc<Bridge>>) -> Vec<SiteDto> {
    b.sites()
}

#[tauri::command]
fn switch_site(
    b: State<'_, std::sync::Arc<Bridge>>,
    site: String,
) -> Result<SessionDto, BridgeError> {
    b.switch_site(&site)
}

#[tauri::command]
fn site_update(
    b: State<'_, std::sync::Arc<Bridge>>,
    site: String,
    name: String,
    color: String,
    icon: String,
) -> Result<(), BridgeError> {
    b.site_update(&site, &name, &color, &icon)
}

#[tauri::command]
fn site_logo(
    b: State<'_, std::sync::Arc<Bridge>>,
    site: String,
    data: String,
) -> Result<(), BridgeError> {
    b.site_logo(&site, &data)
}

#[tauri::command]
fn site_remove(b: State<'_, std::sync::Arc<Bridge>>, site: String) {
    b.site_remove(&site);
}

#[tauri::command]
fn disconnect(b: State<'_, std::sync::Arc<Bridge>>) {
    b.disconnect();
}

/// Keys holding sessions, tokens and the site list stay native-side: the webview never reads
/// or writes them.
fn ui_key_denied(key: &str) -> bool {
    key.starts_with("session.") || key.starts_with("site:") || key.starts_with("sites.")
}

#[tauri::command]
fn secret_get(b: State<'_, std::sync::Arc<Bridge>>, key: String) -> Option<String> {
    if ui_key_denied(&key) {
        return None;
    }
    b.secret_get(&key)
}

#[tauri::command]
fn secret_set(b: State<'_, std::sync::Arc<Bridge>>, key: String, value: String) {
    if !ui_key_denied(&key) {
        b.secret_set(&key, &value);
    }
}

#[tauri::command]
fn secret_remove(b: State<'_, std::sync::Arc<Bridge>>, key: String) {
    if !ui_key_denied(&key) {
        b.secret_remove(&key);
    }
}

#[tauri::command]
fn cache_load(b: State<'_, std::sync::Arc<Bridge>>) -> String {
    b.cache_load()
}

#[tauri::command]
fn cache_save(b: State<'_, std::sync::Arc<Bridge>>, json: String) -> Result<(), BridgeError> {
    b.cache_save(&json)
}

/// The installable ZeonYar plugin: a hosted link (config `plugin_download_url`) when set,
/// else the zip bundled in the app, saved to the phone Downloads folder (+ base64 for the share sheet).
#[tauri::command]
fn plugin_package(
    app: tauri::AppHandle,
    b: State<'_, std::sync::Arc<Bridge>>,
) -> Result<serde_json::Value, String> {
    use wpyar_core::plugin_dl::{file_name, source, Source};
    const ZIP: &[u8] = include_bytes!("../assets/wpyar.zip");
    const VERSION: &str = include_str!("../assets/wpyar.version");
    let configured = b.secret_get("cfg.plugin_download_url").unwrap_or_default();
    if let Source::Hosted(url) = source(&configured) {
        return Ok(serde_json::json!({"kind": "url", "url": url}));
    }
    let name = file_name(VERSION);
    let mut dirs = vec![PathBuf::from("/storage/emulated/0/Download")];
    if let Ok(d) = app.path().download_dir() {
        dirs.push(d);
    }
    if let Ok(d) = app.path().app_data_dir() {
        dirs.push(d.join("downloads"));
    }
    let path = wpyar_native::download::save_first(&dirs, &name, ZIP).map_err(|_| "err.unknown")?;
    Ok(serde_json::json!({
        "kind": "file",
        "name": name,
        "version": VERSION.trim(),
        "path": path.to_string_lossy(),
        "b64": wpyar_core::http::base64(ZIP),
    }))
}

/// Secret-free diagnostics report saved to the phone Downloads folder (+ base64 for the share sheet).
#[tauri::command]
fn export_logs(
    app: tauri::AppHandle,
    b: State<'_, std::sync::Arc<Bridge>>,
) -> Result<serde_json::Value, String> {
    let version = env!("CARGO_PKG_VERSION");
    let saved = b.secret_get(wpyar_core::settings::KEY).unwrap_or_default();
    let lang = if saved.contains("\"lang\":\"en\"") {
        "en"
    } else {
        "fa"
    };
    let hosts: Vec<String> = b.sites().into_iter().map(|s| s.site).collect();
    let text = wpyar_core::diag::report(version, lang, std::env::consts::OS, &hosts);
    let name = wpyar_core::diag::file_name(version);
    let mut dirs = vec![PathBuf::from("/storage/emulated/0/Download")];
    if let Ok(d) = app.path().download_dir() {
        dirs.push(d);
    }
    if let Ok(d) = app.path().app_data_dir() {
        dirs.push(d.join("downloads"));
    }
    let path = wpyar_native::download::save_first(&dirs, &name, text.as_bytes())
        .map_err(|_| "err.unknown")?;
    Ok(serde_json::json!({
        "name": name,
        "path": path.to_string_lossy(),
        "b64": wpyar_core::http::base64(text.as_bytes()),
    }))
}

/// Whether the device can unlock with a fingerprint / face (false on desktop and in tests).
#[tauri::command]
async fn biometric_status(app: tauri::AppHandle) -> bool {
    #[cfg(mobile)]
    {
        tauri::async_runtime::spawn_blocking(move || {
            app.state::<tauri_plugin_wpyar_biometric::Biometric<tauri::Wry>>()
                .available()
        })
        .await
        .unwrap_or(false)
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        false
    }
}

/// Shows the system fingerprint / face prompt; `true` only when the owner confirmed.
#[tauri::command]
async fn biometric_auth(app: tauri::AppHandle, title: String, cancel: String) -> bool {
    #[cfg(mobile)]
    {
        tauri::async_runtime::spawn_blocking(move || {
            app.state::<tauri_plugin_wpyar_biometric::Biometric<tauri::Wry>>()
                .authenticate(&title, &cancel)
        })
        .await
        .unwrap_or(false)
    }
    #[cfg(not(mobile))]
    {
        let _ = (app, title, cancel);
        false
    }
}

/// Runs one call on the background-notification plugin (Android only). The answer always carries
/// `supported`: false on desktop/iOS or when the plugin is unreachable, so the UI hides the controls.
#[cfg(mobile)]
async fn notify_call(
    app: tauri::AppHandle,
    f: impl FnOnce(&tauri_plugin_wpyar_notify::Notify<tauri::Wry>) -> Result<serde_json::Value, String>
        + Send
        + 'static,
) -> serde_json::Value {
    let r = tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<tauri_plugin_wpyar_notify::Notify<tauri::Wry>>();
        f(&st)
    })
    .await;
    match r {
        Ok(Ok(mut v)) => {
            if let Some(o) = v.as_object_mut() {
                o.insert("supported".into(), true.into());
            }
            v
        }
        _ => serde_json::json!({"supported": false}),
    }
}

/// Pushes the paired sites, their tokens and the notification preferences to the background worker
/// (tokens never pass through the WebView). Also (re)schedules or cancels the periodic check.
#[tauri::command]
async fn notify_sync(
    app: tauri::AppHandle,
    b: State<'_, std::sync::Arc<Bridge>>,
    lang: String,
) -> Result<serde_json::Value, BridgeError> {
    #[cfg(mobile)]
    {
        let payload = blocking(&b, |b| Ok(b.notify_payload())).await?;
        Ok(notify_call(app, move |n| n.configure(&payload, &lang)).await)
    }
    #[cfg(not(mobile))]
    {
        let _ = (app, b, lang);
        Ok(serde_json::json!({"supported": false}))
    }
}

/// `{permission, xiaomi, lastRun, needsLogin}` of the background checks.
#[tauri::command]
async fn notify_status(app: tauri::AppHandle) -> serde_json::Value {
    #[cfg(mobile)]
    {
        notify_call(app, |n| n.status()).await
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        serde_json::json!({"supported": false})
    }
}

/// Shows the system notification-permission dialog (Android 13+).
#[tauri::command]
async fn notify_permission(app: tauri::AppHandle) -> serde_json::Value {
    #[cfg(mobile)]
    {
        notify_call(app, |n| n.ask()).await
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        serde_json::json!({"supported": false})
    }
}

/// Opens a phone settings page: `app`, `autostart` or `battery`.
#[tauri::command]
async fn notify_open(app: tauri::AppHandle, kind: String) -> serde_json::Value {
    #[cfg(mobile)]
    {
        notify_call(app, move |n| n.settings(&kind)).await
    }
    #[cfg(not(mobile))]
    {
        let _ = (app, kind);
        serde_json::json!({"supported": false})
    }
}

/// Checks every site right now and notifies (the in-app poll while the app is open).
#[tauri::command]
async fn notify_poll_now(app: tauri::AppHandle) -> serde_json::Value {
    #[cfg(mobile)]
    {
        notify_call(app, |n| n.poll()).await
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        serde_json::json!({"supported": false})
    }
}

/// The notification tap that opened the app (once): `{site, type, object_id, target}` or `{}`.
#[tauri::command]
async fn notify_launch(app: tauri::AppHandle) -> serde_json::Value {
    #[cfg(mobile)]
    {
        notify_call(app, |n| n.launch()).await
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        serde_json::json!({"supported": false})
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(mobile)]
    let builder = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_barcode_scanner::init())
        .plugin(tauri_plugin_wpyar_keystore::init())
        .plugin(tauri_plugin_wpyar_biometric::init())
        .plugin(tauri_plugin_wpyar_notify::init());
    builder
        .setup(|app| {
            let dir: PathBuf = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("wpyar"));
            #[cfg(mobile)]
            let bridge = {
                let ks = app.state::<tauri_plugin_wpyar_keystore::Keystore<tauri::Wry>>();
                Bridge::new_with(dir, &*ks)
            };
            #[cfg(not(mobile))]
            let bridge = Bridge::new(dir);
            app.manage(std::sync::Arc::new(bridge));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            log_panic,
            http_send,
            #[cfg(mobile)]
            connect_browser,
            connect_direct,
            connect_code,
            connect_qr,
            api_get,
            api_send,
            api_upload,
            api_chat_page,
            api_chat_send,
            api_chat_upload,
            api_chat_delete,
            api_chat_read,
            api_chat_file,
            session,
            sites,
            switch_site,
            disconnect,
            site_update,
            site_logo,
            site_remove,
            secret_get,
            secret_set,
            secret_remove,
            cache_load,
            cache_save,
            plugin_package,
            export_logs,
            biometric_status,
            biometric_auth,
            notify_sync,
            notify_status,
            notify_permission,
            notify_open,
            notify_poll_now,
            notify_launch
        ])
        .run(tauri::generate_context!())
        .expect("error while running ZeonYar");
}

#[cfg(test)]
mod key_tests {
    use super::ui_key_denied;

    #[test]
    fn session_and_site_keys_denied() {
        assert!(ui_key_denied("session.secret"));
        assert!(ui_key_denied("site:https://x.test"));
        assert!(ui_key_denied("sites.index"));
        assert!(!ui_key_denied("app.settings"));
        assert!(!ui_key_denied("cfg.contact_email"));
    }
}
