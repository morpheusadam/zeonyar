//! Bridge between the wasm UI (async, serde over Tauri IPC) and the sync core traits.
//! The Tauri commands in `src-tauri` are thin wrappers over `Bridge`, so all logic is host-tested here.

use crate::{load_cache, save_cache, FileSecrets, HttpTransport};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use wpyar_core::connect::{callback_parse, direct_login, probe_style, DirectLogin, Outcome};
use wpyar_core::error::AppError;
use wpyar_core::http::{Method, Request, Transport};
use wpyar_core::pairing::exchange;
use wpyar_core::store::SecretStore;

#[derive(Debug, Clone, Deserialize)]
pub struct HttpRequestDto {
    pub method: String,
    pub url: String,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub body: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HttpResponseDto {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// Error shape sent to the UI: a stable code the UI maps to a plain-language message.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BridgeError {
    pub code: String,
    /// i18n key of the plain-language message (empty for internal errors).
    pub key: String,
    /// The site's own error text (WordPress `message`), when it sent one. Empty otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
}

/// Signed-in session the UI shows after connecting (secrets stay on the native side).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SessionDto {
    pub site: String,
    pub name: String,
    /// `done`, or `browser` when the site needs the in-app browser (2FA/captcha); then `url` is set.
    pub status: String,
    pub url: String,
}

/// One saved site in the switcher list.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SiteDto {
    pub site: String,
    pub name: String,
    pub active: bool,
    pub color: String,
    pub icon: String,
    /// Custom logo picked by the user (small `data:image/` URL), empty = use the site's own logo.
    pub logo: String,
}

impl From<AppError> for BridgeError {
    fn from(e: AppError) -> Self {
        Self {
            code: format!("{e:?}").to_lowercase(),
            key: e.key().to_owned(),
            message: String::new(),
        }
    }
}

pub struct Bridge {
    dir: PathBuf,
    http: HttpTransport,
    secrets: Mutex<FileSecrets>,
}

/// Site base URL, auth headers, plain-permalinks flag.
type ApiAuth = (String, Vec<(String, String)>, bool);

impl Bridge {
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self::new_with(dir, &crate::NoWrap)
    }
    #[must_use]
    pub fn new_with(dir: PathBuf, wrap: &dyn crate::KeyWrap) -> Self {
        let secrets = Mutex::new(FileSecrets::open_with(dir.join("secrets.json"), wrap));
        Self {
            dir,
            http: HttpTransport::new(),
            secrets,
        }
    }

    /// # Errors
    /// Offline/Timeout when no answer arrives; `unknown` for an unsupported method.
    pub fn http_send(&self, r: HttpRequestDto) -> Result<HttpResponseDto, BridgeError> {
        let method = match r.method.to_uppercase().as_str() {
            "GET" => Method::Get,
            "POST" => Method::Post,
            "PUT" => Method::Put,
            "DELETE" => Method::Delete,
            _ => return Err(AppError::Unknown.into()),
        };
        // The webview may only reach https sites (plain http only for local dev hosts).
        if !r.url.to_ascii_lowercase().starts_with("https://") {
            wpyar_core::connect::normalise_site(&r.url)?;
            if !r.url.to_ascii_lowercase().starts_with("http://") {
                return Err(AppError::NotHttps.into());
            }
        }
        let resp = self.http.send(&Request {
            method,
            url: r.url,
            headers: r.headers,
            body: r.body,
        })?;
        Ok(HttpResponseDto {
            status: resp.status,
            headers: resp.headers,
            body: resp.body,
        })
    }

    #[must_use]
    pub fn secret_get(&self, key: &str) -> Option<String> {
        self.secrets.lock().ok()?.get(key)
    }

    pub fn secret_set(&self, key: &str, value: &str) {
        if let Ok(mut s) = self.secrets.lock() {
            s.set(key, value);
        }
    }

    pub fn secret_remove(&self, key: &str) {
        if let Ok(mut s) = self.secrets.lock() {
            s.remove(key);
        }
    }

    fn save_session(
        &self,
        site: &str,
        name: &str,
        kind: &str,
        user: &str,
        secret: &str,
        plain: bool,
    ) {
        self.secret_set("session.site", site);
        self.secret_set("session.name", name);
        self.secret_set("session.kind", kind);
        self.secret_set("session.user", user);
        self.secret_set("session.secret", secret);
        self.secret_set("session.plain", if plain { "1" } else { "0" });
        // Keep the per-site look (colour/icon) chosen in site settings across re-saves.
        let old: serde_json::Value = self
            .secret_get(&format!("site:{site}"))
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();
        let snap = serde_json::json!({"name": name, "kind": kind, "user": user, "secret": secret, "plain": plain,
            "color": old["color"].as_str().unwrap_or_default(), "icon": old["icon"].as_str().unwrap_or_default(),
            "logo": old["logo"].as_str().unwrap_or_default()});
        self.secret_set(&format!("site:{site}"), &snap.to_string());
        let mut idx = self.site_index();
        if !idx.iter().any(|u| u == site) {
            idx.push(site.to_owned());
            self.save_index(&idx);
        }
    }

    fn site_index(&self) -> Vec<String> {
        self.secret_get("sites.index")
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }

    fn save_index(&self, idx: &[String]) {
        self.secret_set(
            "sites.index",
            &serde_json::to_string(idx).unwrap_or_default(),
        );
    }

    /// Every connected site (no secrets); `active` marks the one in use.
    #[must_use]
    pub fn sites(&self) -> Vec<SiteDto> {
        let active = self.secret_get("session.site");
        self.site_index()
            .into_iter()
            .filter_map(|url| {
                let snap: serde_json::Value =
                    serde_json::from_str(&self.secret_get(&format!("site:{url}"))?).ok()?;
                Some(SiteDto {
                    name: snap["name"].as_str().unwrap_or_default().to_owned(),
                    color: snap["color"].as_str().unwrap_or_default().to_owned(),
                    icon: snap["icon"].as_str().unwrap_or_default().to_owned(),
                    logo: snap["logo"].as_str().unwrap_or_default().to_owned(),
                    active: active.as_deref() == Some(url.as_str()),
                    site: url,
                })
            })
            .collect()
    }

    /// What the Android background worker needs: every plugin-paired (bearer) site with its token,
    /// plus the notification preferences. Handed straight to the native plugin, never to the UI.
    #[must_use]
    pub fn notify_payload(&self) -> serde_json::Value {
        let sites: Vec<serde_json::Value> = self
            .site_index()
            .into_iter()
            .filter_map(|url| {
                let snap: serde_json::Value =
                    serde_json::from_str(&self.secret_get(&format!("site:{url}"))?).ok()?;
                if snap["kind"].as_str() != Some("bearer") {
                    return None;
                }
                let token = snap["secret"].as_str().filter(|t| !t.is_empty())?;
                Some(serde_json::json!({
                    "site": url, "name": snap["name"].as_str().unwrap_or_default(),
                    "token": token, "plain": snap["plain"].as_bool().unwrap_or(false),
                }))
            })
            .collect();
        let prefs = wpyar_core::notify::NotifyPrefs::from_json(
            &self.secret_get(wpyar_core::notify::KEY).unwrap_or_default(),
        );
        let prefs: serde_json::Value =
            serde_json::from_str(&prefs.to_json()).unwrap_or(serde_json::Value::Null);
        serde_json::json!({"sites": sites, "prefs": prefs})
    }

    /// Make a saved site the active session.
    ///
    /// # Errors
    /// `unknown` when the site is not saved.
    pub fn switch_site(&self, site: &str) -> Result<SessionDto, BridgeError> {
        let snap: serde_json::Value = self
            .secret_get(&format!("site:{site}"))
            .and_then(|j| serde_json::from_str(&j).ok())
            .ok_or_else(|| BridgeError::from(AppError::Unknown))?;
        let g = |k: &str| snap[k].as_str().unwrap_or_default().to_owned();
        self.save_session(
            site,
            &g("name"),
            &g("kind"),
            &g("user"),
            &g("secret"),
            snap["plain"].as_bool().unwrap_or(false),
        );
        Ok(SessionDto {
            site: site.to_owned(),
            name: g("name"),
            status: "done".into(),
            url: String::new(),
        })
    }

    /// Connect with a WordPress login (no plugin needed).
    ///
    /// # Errors
    /// Plain-language error code/key for the UI.
    pub fn connect_direct(&self, d: &DirectLogin) -> Result<SessionDto, BridgeError> {
        match direct_login(&self.http, d)? {
            Outcome::Done(c) => {
                self.save_session(
                    &c.site,
                    &c.site,
                    "basic",
                    &c.username,
                    &c.app_password,
                    c.plain_permalinks,
                );
                Ok(SessionDto {
                    site: c.site,
                    name: String::new(),
                    status: "done".into(),
                    url: String::new(),
                })
            }
            Outcome::NeedsBrowser(url) => Ok(SessionDto {
                site: d.site.clone(),
                name: String::new(),
                status: "browser".into(),
                url,
            }),
        }
    }

    /// Finish the in-app browser flow: `callback` is the `wpyar://connected?...` URL WordPress
    /// redirected to after the user approved the app password (2FA/captcha sites).
    ///
    /// # Errors
    /// Plain-language error when the user refused or the callback is incomplete.
    pub fn connect_callback(&self, site: &str, callback: &str) -> Result<SessionDto, BridgeError> {
        let (user, pass) = callback_parse(callback)?;
        let site = site.trim_end_matches('/').to_owned();
        let plain = probe_style(&self.http, &site).unwrap_or(false);
        self.save_session(&site, &site, "basic", &user, &pass, plain);
        Ok(SessionDto {
            site,
            name: String::new(),
            status: "done".into(),
            url: String::new(),
        })
    }
    /// Connect with a pairing code from the ZeonYar plugin page.
    ///
    /// # Errors
    /// Plain-language error code/key for the UI.
    pub fn connect_code(
        &self,
        site: &str,
        code: &str,
        device: &str,
    ) -> Result<SessionDto, BridgeError> {
        let p = exchange(&self.http, site, code, device)?;
        self.save_session(
            &p.site,
            &p.site_name,
            "bearer",
            "",
            &p.token,
            p.plain_permalinks,
        );
        Ok(SessionDto {
            site: p.site,
            name: p.site_name,
            status: "done".into(),
            url: String::new(),
        })
    }

    /// Connect with the text read from the pairing QR (JSON from the plugin).
    ///
    /// # Errors
    /// Plain-language error code/key for the UI (bad QR text included).
    pub fn connect_qr(&self, text: &str, device: &str) -> Result<SessionDto, BridgeError> {
        let p = wpyar_core::pairing::parse_qr(text)?;
        self.connect_code(&p.site, &p.code, device)
    }

    /// The saved session, if the phone is already connected.
    #[must_use]
    pub fn session(&self) -> Option<SessionDto> {
        let site = self.secret_get("session.site")?;
        self.secret_get("session.secret")?;
        Some(SessionDto {
            name: self.secret_get("session.name").unwrap_or_default(),
            site,
            status: "done".into(),
            url: String::new(),
        })
    }

    /// Rename a saved site and set its colour/icon (invalid style values fall back to defaults).
    ///
    /// # Errors
    /// `unknown` when the site is not saved.
    pub fn site_update(
        &self,
        site: &str,
        name: &str,
        color: &str,
        icon: &str,
    ) -> Result<(), BridgeError> {
        let key = format!("site:{site}");
        let mut snap: serde_json::Value = self
            .secret_get(&key)
            .and_then(|j| serde_json::from_str(&j).ok())
            .ok_or_else(|| BridgeError::from(AppError::Unknown))?;
        let name = name.trim();
        if !name.is_empty() {
            snap["name"] = name.into();
        }
        snap["color"] = wpyar_core::sites::clean_color(color).into();
        snap["icon"] = wpyar_core::sites::clean_icon(icon).into();
        self.secret_set(&key, &snap.to_string());
        if self.secret_get("session.site").as_deref() == Some(site) && !name.is_empty() {
            self.secret_set("session.name", name);
        }
        Ok(())
    }

    /// Set (or, with an empty string, clear) the custom logo of a saved site. Local only: the
    /// WordPress site is not touched. Only small `data:image/` URLs are accepted.
    ///
    /// # Errors
    /// `unknown` when the site is not saved or the image is not a small data URL.
    pub fn site_logo(&self, site: &str, data: &str) -> Result<(), BridgeError> {
        let key = format!("site:{site}");
        let mut snap: serde_json::Value = self
            .secret_get(&key)
            .and_then(|j| serde_json::from_str(&j).ok())
            .ok_or_else(|| BridgeError::from(AppError::Unknown))?;
        if !data.is_empty() && (!data.starts_with("data:image/") || data.len() > 200_000) {
            return Err(AppError::Unknown.into());
        }
        snap["logo"] = data.into();
        self.secret_set(&key, &snap.to_string());
        Ok(())
    }

    /// Remove one saved site (not only the active one). When it was active, another saved site
    /// becomes active, or the session is cleared when none is left.
    pub fn site_remove(&self, site: &str) {
        let was_active = self.secret_get("session.site").as_deref() == Some(site);
        self.secret_remove(&format!("site:{site}"));
        let idx: Vec<String> = self
            .site_index()
            .into_iter()
            .filter(|u| u != site)
            .collect();
        self.save_index(&idx);
        if was_active {
            for k in ["site", "name", "kind", "user", "secret", "plain"] {
                self.secret_remove(&format!("session.{k}"));
            }
            if let Some(next) = idx.first() {
                let _ = self.switch_site(next);
            }
        }
    }

    /// Forget the active site (log out); another saved site becomes active if there is one.
    pub fn disconnect(&self) {
        let cur = self.secret_get("session.site");
        for k in ["site", "name", "kind", "user", "secret", "plain"] {
            self.secret_remove(&format!("session.{k}"));
        }
        if let Some(cur) = cur {
            self.secret_remove(&format!("site:{cur}"));
            let idx: Vec<String> = self
                .site_index()
                .into_iter()
                .filter(|u| *u != cur)
                .collect();
            self.save_index(&idx);
            if let Some(next) = idx.first() {
                let _ = self.switch_site(next);
            }
        }
    }

    fn api_auth(&self, path: &str) -> Result<ApiAuth, BridgeError> {
        use wpyar_core::http::basic_auth;
        let site = self
            .secret_get("session.site")
            .filter(|_| path.starts_with('/') && !path.contains("://") && !path.contains(".."))
            .ok_or_else(|| BridgeError::from(AppError::Unknown))?;
        let secret = self.secret_get("session.secret").unwrap_or_default();
        let user = self.secret_get("session.user").unwrap_or_default();
        let auth = if self.secret_get("session.kind").as_deref() == Some("bearer") {
            format!("Bearer {secret}")
        } else {
            basic_auth(&user, &secret)
        };
        let plain = self.secret_get("session.plain").as_deref() == Some("1");
        Ok((site, vec![("Authorization".to_owned(), auth)], plain))
    }

    /// Authenticated POST/PUT with a JSON body on the active site (not cached, never replayed
    /// silently: the caller keeps its draft and retries). Result: the parsed JSON answer.
    ///
    /// # Errors
    /// Plain-language error; `unknown` without a session, for a path not starting with `/` or a
    /// method other than POST/PUT/DELETE.
    pub fn api_send(
        &self,
        method: &str,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, BridgeError> {
        use wpyar_core::http::rest_url;
        let method = match method {
            "POST" => Method::Post,
            "PUT" => Method::Put,
            "DELETE" => Method::Delete,
            _ => return Err(AppError::Unknown.into()),
        };
        let path = &norm_path(path);
        let (site, mut headers, plain) = self.api_auth(path)?;
        headers.push(("Accept".to_owned(), "application/json".to_owned()));
        headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
        let resp = self.http.send(&Request {
            method,
            url: rest_url(&site, plain, path),
            headers,
            body: Some(body.to_string()),
        })?;
        if resp.ok() {
            Ok(resp.json().unwrap_or(serde_json::Value::Null))
        } else {
            Err(http_fail(&resp, &rest_url(&site, plain, path)))
        }
    }

    /// Upload one file (base64 in, multipart out) to `POST /wpyar/v1/media` on the active site.
    /// Result: the plugin's media item (`id`, `url`, `thumb`...). Never cached or replayed.
    ///
    /// # Errors
    /// Plain-language error; `unknown` without a session or for undecodable/empty data.
    pub fn api_upload(
        &self,
        filename: &str,
        mime: &str,
        data_b64: &str,
    ) -> Result<serde_json::Value, BridgeError> {
        self.upload_at("/wpyar/v1/media", filename, mime, data_b64, "")
    }

    /// Multipart upload of one file (base64 in) to `path`, with an optional text caption (`body`).
    fn upload_at(
        &self,
        path: &str,
        filename: &str,
        mime: &str,
        data_b64: &str,
        caption: &str,
    ) -> Result<serde_json::Value, BridgeError> {
        use wpyar_core::http::{base64_decode, multipart_form, rest_url};
        let bytes = base64_decode(data_b64)
            .filter(|b| !b.is_empty())
            .ok_or_else(|| BridgeError::from(AppError::Unknown))?;
        let (site, mut headers, plain) = self.api_auth(path)?;
        let texts: Vec<(&str, &str)> = if caption.trim().is_empty() {
            Vec::new()
        } else {
            vec![("body", caption)]
        };
        let (ct, body) = multipart_form("file", filename, mime, &bytes, &texts);
        headers.push(("Accept".to_owned(), "application/json".to_owned()));
        headers.push(("Content-Type".to_owned(), ct));
        let url = rest_url(&site, plain, path);
        let resp = self.http.post_bytes(&url, &headers, &body)?;
        if resp.ok() {
            Ok(resp.json().unwrap_or(serde_json::Value::Null))
        } else {
            Err(http_fail(&resp, &url))
        }
    }

    /// GET on the active site that is never cached (live data such as the chat thread).
    fn get_live(&self, path: &str) -> Result<serde_json::Value, BridgeError> {
        use wpyar_core::http::rest_url;
        let (site, mut headers, plain) = self.api_auth(path)?;
        headers.push(("Accept".to_owned(), "application/json".to_owned()));
        let url = rest_url(&site, plain, path);
        let resp = self.http.send(&Request {
            method: Method::Get,
            url: url.clone(),
            headers,
            body: None,
        })?;
        if resp.ok() {
            Ok(resp.json().unwrap_or(serde_json::Value::Null))
        } else {
            Err(http_fail(&resp, &url))
        }
    }

    /// One page of the chat thread (`GET chat/messages`). Raw JSON: the UI parses it with
    /// `wpyar_core::chat::parse_page`.
    ///
    /// # Errors
    /// Plain-language error (with the site's own text when it sent one).
    pub fn chat_page(
        &self,
        after_id: i64,
        before_id: Option<i64>,
        limit: u32,
    ) -> Result<serde_json::Value, BridgeError> {
        self.get_live(&wpyar_core::chat::messages_path(after_id, before_id, limit))
    }

    /// Send a text message (`POST chat/messages`). Result: the created message JSON.
    ///
    /// # Errors
    /// Plain-language error.
    pub fn chat_send(&self, text: &str) -> Result<serde_json::Value, BridgeError> {
        self.api_send(
            "POST",
            &wpyar_core::chat::send_path(),
            &wpyar_core::chat::send_body(text),
        )
    }

    /// Send a file with an optional caption (`POST chat/upload`). Result: the created message.
    ///
    /// # Errors
    /// Plain-language error; the site's text when it rejects the file.
    pub fn chat_upload(
        &self,
        filename: &str,
        mime: &str,
        data_b64: &str,
        caption: &str,
    ) -> Result<serde_json::Value, BridgeError> {
        self.upload_at(
            &wpyar_core::chat::upload_path(),
            filename,
            mime,
            data_b64,
            caption,
        )
    }

    /// Delete one of the app's own messages (`DELETE chat/messages/<id>`).
    ///
    /// # Errors
    /// Plain-language error.
    pub fn chat_delete(&self, id: i64) -> Result<serde_json::Value, BridgeError> {
        self.api_send(
            "DELETE",
            &wpyar_core::chat::delete_path(id),
            &serde_json::json!({}),
        )
    }

    /// Tell the site everything up to `last_id` was read (`POST chat/read`).
    ///
    /// # Errors
    /// Plain-language error.
    pub fn chat_read(&self, last_id: i64) -> Result<serde_json::Value, BridgeError> {
        self.api_send(
            "POST",
            &wpyar_core::chat::read_path(),
            &serde_json::json!({ "last_id": last_id }),
        )
    }

    /// Download one chat attachment (`GET chat/file/<id>`, needs the auth headers, so the
    /// webview cannot fetch it itself). Result: `{"mime","b64","size"}`.
    ///
    /// # Errors
    /// Plain-language error; `unknown` for a file over the 12 MB cap.
    pub fn chat_file(&self, id: i64) -> Result<serde_json::Value, BridgeError> {
        use wpyar_core::http::{base64, rest_url};
        let path = wpyar_core::chat::file_path(id);
        let (site, headers, plain) = self.api_auth(&path)?;
        let url = rest_url(&site, plain, &path);
        let raw = self.http.get_bytes(&url, &headers, 12 * 1024 * 1024)?;
        if (200..300).contains(&raw.status) {
            Ok(serde_json::json!({
                "mime": raw.mime,
                "size": raw.body.len(),
                "b64": base64(&raw.body),
            }))
        } else {
            let resp = wpyar_core::http::Response {
                status: raw.status,
                headers: Vec::new(),
                body: String::from_utf8_lossy(&raw.body).into_owned(),
            };
            Err(http_fail(&resp, &url))
        }
    }

    /// Authenticated GET on the active site. A network answer is cached; with no network the last
    /// cached copy is returned (`cached: true`). Result: `{"data": ..., "cached": bool}`.
    ///
    /// # Errors
    /// Plain-language error; `unknown` without a session or for a path not starting with `/`.
    pub fn api_get(&self, path: &str) -> Result<serde_json::Value, BridgeError> {
        use wpyar_core::http::rest_url;
        let path = &norm_path(path);
        let (site, mut headers, plain) = self.api_auth(path)?;
        headers.push(("Accept".to_owned(), "application/json".to_owned()));
        let req = Request {
            method: Method::Get,
            url: rest_url(&site, plain, path),
            headers,
            body: None,
        };
        let key = format!("{site}{path}");
        let file = self.dir.join("cache.json");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        match self.http.send(&req) {
            Ok(resp) if resp.ok() => {
                let v = resp.json().unwrap_or(serde_json::Value::Null);
                let mut cache = load_cache(&file);
                cache.put(&key, now, v.clone());
                let _ = save_cache(&file, &cache);
                Ok(serde_json::json!({"data": v, "cached": false}))
            }
            Ok(resp) => Err(http_fail(&resp, &rest_url(&site, plain, path))),
            Err(e @ (AppError::Offline | AppError::Timeout)) => load_cache(&file)
                .stale(&key)
                .map(|v| serde_json::json!({"data": v, "cached": true}))
                .ok_or_else(|| e.into()),
            Err(e) => Err(e.into()),
        }
    }

    /// Cache as JSON text (empty cache when missing).
    #[must_use]
    pub fn cache_load(&self) -> String {
        load_cache(&self.dir.join("cache.json")).to_json()
    }

    /// # Errors
    /// `unknown` when the file cannot be written.
    pub fn cache_save(&self, json: &str) -> Result<(), BridgeError> {
        let cache = wpyar_core::store::Cache::from_json(json);
        save_cache(&self.dir.join("cache.json"), &cache).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wpyar-bridge-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// One-shot local site: answers the first request, returns the raw request text.
    fn serve(status: &str, mime: &str, body: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}", l.local_addr().unwrap());
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            // Read the whole request (headers + Content-Length body) before answering.
            let mut got = Vec::new();
            let mut chunk = [0_u8; 4096];
            loop {
                let n = s.read(&mut chunk).unwrap();
                got.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&got).to_lowercase();
                if let Some(end) = text.find("\r\n\r\n") {
                    let want = text
                        .split("content-length:")
                        .nth(1)
                        .and_then(|r| r.split("\r\n").next())
                        .and_then(|n| n.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if got.len() >= end + 4 + want {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            s.write_all(head.as_bytes()).unwrap();
            s.write_all(&body).unwrap();
            String::from_utf8_lossy(&got).to_string()
        });
        (site, h)
    }

    #[test]
    fn chat_calls_need_a_session_and_valid_data() {
        let b = Bridge::new(tmp("chat0"));
        assert_eq!(b.chat_page(0, None, 50).unwrap_err().code, "unknown");
        assert_eq!(b.chat_send("hi").unwrap_err().code, "unknown");
        assert_eq!(b.chat_delete(3).unwrap_err().code, "unknown");
        assert_eq!(b.chat_read(3).unwrap_err().code, "unknown");
        assert_eq!(b.chat_file(3).unwrap_err().code, "unknown");
        b.save_session("https://a.com", "A", "bearer", "", "wpy_x", true);
        assert_eq!(
            b.chat_upload("a.png", "image/png", "!!not-base64!!", "")
                .unwrap_err()
                .code,
            "unknown"
        );
        assert_eq!(
            b.chat_upload("a.png", "image/png", "", "")
                .unwrap_err()
                .code,
            "unknown"
        );
    }

    #[test]
    fn chat_file_returns_binary_as_base64_with_type() {
        let data: Vec<u8> = (0..=255u8).collect();
        let (site, h) = serve("200 OK", "image/png", data.clone());
        let b = Bridge::new(tmp("chatf"));
        b.save_session(&site, "A", "bearer", "", "wpy_tok", true);
        let v = b.chat_file(12).unwrap();
        assert_eq!(v["mime"], "image/png");
        assert_eq!(v["size"], 256);
        assert_eq!(
            wpyar_core::http::base64_decode(v["b64"].as_str().unwrap()).unwrap(),
            data
        );
        let req = h.join().unwrap();
        assert!(req.contains("chat/file/12"), "{req}");
        assert!(req.to_lowercase().contains("authorization: bearer wpy_tok"));
    }

    #[test]
    fn chat_errors_carry_the_sites_own_text() {
        let body = br#"{"code":"too_big","message":"File is larger than 10 MB"}"#.to_vec();
        let (site, h) = serve("413 Payload Too Large", "application/json", body);
        let b = Bridge::new(tmp("chate"));
        b.save_session(&site, "A", "bearer", "", "wpy_tok", true);
        let e = b
            .chat_upload("a.pdf", "application/pdf", "AAAA", "cap")
            .unwrap_err();
        assert_eq!(e.message, "File is larger than 10 MB");
        let req = h.join().unwrap();
        assert!(req.contains("chat/upload"), "{req}");
        assert!(req.contains("name=\"body\""), "caption sent: {req}");
    }

    #[test]
    fn chat_missing_route_maps_to_no_plugin() {
        let body = br#"{"code":"rest_no_route","message":"No route was found"}"#.to_vec();
        let (site, h) = serve("404 Not Found", "application/json", body);
        let b = Bridge::new(tmp("chatn"));
        b.save_session(&site, "A", "bearer", "", "wpy_tok", true);
        let e = b.chat_page(0, None, 1).unwrap_err();
        assert!(wpyar_core::chat::plugin_too_old(&e.key), "{e:?}");
        let _ = h.join();
    }

    #[test]
    fn bridge_error_hides_empty_message() {
        let e: BridgeError = AppError::BadLogin.into();
        assert!(serde_json::to_value(&e).unwrap().get("message").is_none());
    }

    #[test]
    fn callback_rejected_is_error() {
        let b = Bridge::new(tmp("cb"));
        assert!(b
            .connect_callback("https://x.test", "wpyar://connected?success=false")
            .is_err());
        assert!(b.session().is_none());
    }
    #[test]
    fn secrets_roundtrip_and_persist() {
        let d = tmp("sec");
        let b = Bridge::new(d.clone());
        assert_eq!(b.secret_get("k"), None);
        b.secret_set("k", "v");
        assert_eq!(b.secret_get("k").as_deref(), Some("v"));
        assert_eq!(Bridge::new(d.clone()).secret_get("k").as_deref(), Some("v"));
        b.secret_remove("k");
        assert_eq!(b.secret_get("k"), None);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn session_save_and_disconnect() {
        let b = Bridge::new(tmp("sess"));
        assert_eq!(b.session(), None);
        b.save_session("https://a.com", "A", "bearer", "", "wpy_x", false);
        assert_eq!(b.session().unwrap().site, "https://a.com");
        b.disconnect();
        assert_eq!(b.session(), None);
    }

    #[test]
    fn notify_payload_has_only_plugin_sites_and_prefs() {
        let b = Bridge::new(tmp("npay"));
        b.save_session("https://a.com", "A", "bearer", "", "wpy_a", true);
        b.save_session("https://b.com", "B", "basic", "u", "pb", false);
        let p = b.notify_payload();
        assert_eq!(p["sites"].as_array().unwrap().len(), 1);
        assert_eq!(p["sites"][0]["site"], "https://a.com");
        assert_eq!(p["sites"][0]["token"], "wpy_a");
        assert_eq!(p["sites"][0]["plain"], true);
        assert_eq!(p["prefs"]["enabled"], false);
        assert_eq!(p["prefs"]["sound"], "default");
    }

    #[test]
    fn multi_site_switch_and_disconnect() {
        let b = Bridge::new(tmp("multi"));
        b.save_session("https://a.com", "A", "bearer", "", "ta", false);
        b.save_session("https://b.com", "B", "basic", "u", "pb", true);
        let l = b.sites();
        assert_eq!(l.len(), 2);
        assert!(l[1].active && !l[0].active);
        assert_eq!(b.switch_site("https://a.com").unwrap().name, "A");
        assert_eq!(b.session().unwrap().site, "https://a.com");
        assert!(b.sites()[0].active);
        assert!(b.switch_site("https://zzz.com").is_err());
        b.disconnect();
        assert_eq!(b.session().unwrap().site, "https://b.com");
        assert_eq!(b.sites().len(), 1);
        b.disconnect();
        assert_eq!(b.session(), None);
        assert!(b.sites().is_empty());
    }

    #[test]
    fn connect_qr_rejects_garbage() {
        let b = Bridge::new(tmp("qr"));
        assert!(b.connect_qr("hello", "t").is_err());
        assert_eq!(b.session(), None);
    }

    #[test]
    fn errors_carry_i18n_key() {
        let e: BridgeError = AppError::BadLogin.into();
        assert_eq!(e.key, "err.bad_login");
    }

    #[test]
    fn cache_roundtrip() {
        let d = tmp("cache");
        let b = Bridge::new(d.clone());
        let empty = b.cache_load();
        b.cache_save(&empty).unwrap();
        assert_eq!(b.cache_load(), empty);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn bad_method_and_offline_map_to_codes() {
        let b = Bridge::new(tmp("http"));
        let bad = b.http_send(HttpRequestDto {
            method: "TRACE".into(),
            url: "http://x".into(),
            headers: vec![],
            body: None,
        });
        assert_eq!(bad.unwrap_err().code, "unknown");
        let off = b.http_send(HttpRequestDto {
            method: "get".into(),
            url: "http://127.0.0.1:9/".into(),
            headers: vec![],
            body: None,
        });
        assert_eq!(off.unwrap_err().code, "offline");
        let plain = b.http_send(HttpRequestDto {
            method: "GET".into(),
            url: "http://example.com/".into(),
            headers: vec![],
            body: None,
        });
        assert_eq!(plain.unwrap_err().code, "nothttps");
    }
}

/// A non-2xx answer as a UI error: the mapped plain-language key plus the site's own text.
fn http_fail(resp: &wpyar_core::http::Response, url: &str) -> BridgeError {
    let mut e = BridgeError::from(wpyar_core::http::error_at(resp, url));
    e.message = resp.error_message().unwrap_or_default();
    e
}

/// API paths from the UI may omit the leading slash (`wpyar/v1/brand`): add it.
fn norm_path(path: &str) -> String {
    if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    }
}

#[cfg(test)]
mod norm_path_tests {
    use super::norm_path;

    #[test]
    fn adds_leading_slash() {
        assert_eq!(norm_path("wpyar/v1/brand"), "/wpyar/v1/brand");
        assert_eq!(norm_path("/wpyar/v1/brand"), "/wpyar/v1/brand");
    }
}
