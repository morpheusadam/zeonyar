//! Per-site logo cache (browser storage) plus the avatar view.

use crate::ipc::invoke;
use leptos::prelude::*;
use serde_json::json;
use wpyar_core::logo;

fn store() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Cached `(hash, data)` for a site.
pub fn cached(site: &str) -> Option<(String, String)> {
    let raw = store()?.get_item(&logo::cache_key(site)).ok().flatten()?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    Some((
        v["hash"].as_str()?.to_owned(),
        v["data"].as_str()?.to_owned(),
    ))
}

fn save(site: &str, hash: &str, data: &str) {
    if let Some(s) = store() {
        let _ = s.set_item(
            &logo::cache_key(site),
            &json!({"hash": hash, "data": data}).to_string(),
        );
    }
}

/// Sync the active site's logo: ask `/site`, fetch `/site/logo` only when the hash changed.
/// Sets `out` to the best source (cached data URI, else the https URL).
pub async fn sync(site: String, out: RwSignal<Option<String>>) {
    if let Some((_, d)) = cached(&site) {
        out.set(Some(d));
    }
    let Ok(info) = invoke("api_get", json!({"path": "wpyar/v1/site"})).await else {
        return;
    };
    // The client may already point at another site (switch in flight): never file its logo here.
    if !logo::same_site(&site, info["data"]["url"].as_str().unwrap_or("")) {
        return;
    }
    let (url, hash) = logo::from_site(&info["data"]);
    if hash.is_empty() && url.is_empty() {
        out.set(None);
        return;
    }
    // Newer plugins send a small square `icon` URL (site icon, else custom logo): use it first.
    if let Some(icon) = info["data"]["icon"]
        .as_str()
        .filter(|u| u.starts_with("https://"))
    {
        save(&site, &format!("icon:{icon}"), icon);
        out.set(Some(icon.to_owned()));
        return;
    }
    let have = cached(&site);
    if logo::needs_refresh(have.as_ref().map(|c| c.0.as_str()), &hash) {
        if let Ok(p) = invoke("api_get", json!({"path": "wpyar/v1/site/logo"})).await {
            if let Some(d) = logo::data_uri(&p["data"]) {
                save(&site, &hash, &d);
                out.set(Some(d));
                return;
            }
        }
    }
    if have.is_none() && !url.is_empty() {
        out.set(Some(url));
    }
}

/// Logo to show for a site: the user's own pick, else the cached site logo, else none.
pub fn effective(site: &str, custom: &str) -> Option<String> {
    if custom.is_empty() {
        cached(site).map(|c| c.1)
    } else {
        Some(custom.to_owned())
    }
}

/// Round logo, or a letter avatar when there is no logo.
#[component]
pub fn SiteAvatar(name: String, site: String, #[prop(optional)] src: String) -> impl IntoView {
    let src = if src.is_empty() {
        cached(&site).map(|c| c.1)
    } else {
        Some(src)
    };
    let l = logo::letter(&name, &site);
    match src {
        Some(s) => view! { <img class="wy-avatar" src=s alt="" loading="lazy" decoding="async" /> }
            .into_any(),
        None => view! { <span class="wy-avatar wy-avatar--letter" aria-hidden="true">{l}</span> }
            .into_any(),
    }
}
