//! Site logo sync helpers: cache keys, letter avatar, refresh decision.

use serde_json::Value;

/// Storage key for the cached logo of one site.
pub fn cache_key(site: &str) -> String {
    format!(
        "wy.logo2.{}", // v2: v1 entries could hold another site's logo (switch race)
        site.trim().trim_end_matches('/').to_lowercase()
    )
}

/// True when a `/site` response (`home`) belongs to `site`: same host, ignoring case and `www.`.
/// Guards the cache against a reply from a site the client switched to meanwhile.
pub fn same_site(site: &str, home: &str) -> bool {
    let h = |u: &str| {
        let h = crate::diag::host_only(u.trim()).to_lowercase();
        h.strip_prefix("www.").map(str::to_owned).unwrap_or(h)
    };
    !home.trim().is_empty() && h(site) == h(home)
}

/// First visible letter (uppercased) of a site name, or of its host, else "W".
pub fn letter(name: &str, site: &str) -> String {
    let host = site
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.");
    name.trim()
        .chars()
        .chain(host.chars())
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "W".to_owned())
}

/// `(logo_url, logo_hash)` from a `/site` response. Falls back to the old `logo` key.
pub fn from_site(site_json: &Value) -> (String, String) {
    let url = site_json["logo_url"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| site_json["logo"].as_str())
        .unwrap_or_default();
    let url = if url.starts_with("https://") { url } else { "" };
    let hash = site_json["logo_hash"].as_str().unwrap_or_default();
    (url.to_owned(), hash.to_owned())
}

/// Only fetch the logo payload when the site reports a logo whose hash differs from the cache.
pub fn needs_refresh(cached_hash: Option<&str>, new_hash: &str) -> bool {
    !new_hash.is_empty() && cached_hash != Some(new_hash)
}

/// `data_uri` from a `/site/logo` response, only when it is an image data URI.
pub fn data_uri(v: &Value) -> Option<String> {
    v["data_uri"]
        .as_str()
        .filter(|s| s.starts_with("data:image/"))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn key_is_stable() {
        assert_eq!(cache_key("https://A.test/"), "wy.logo2.https://a.test");
        assert!(same_site("https://www.A.test/", "https://a.test/"));
        assert!(!same_site("https://a.test", "https://b.test/"));
        assert!(!same_site("https://a.test", ""));
    }

    #[test]
    fn letter_avatar() {
        assert_eq!(letter("  موتور", "https://x.test"), "م");
        assert_eq!(letter("shop", ""), "S");
        assert_eq!(letter("", "https://www.demo.test/"), "D");
        assert_eq!(letter("", ""), "W");
    }

    #[test]
    fn site_fields_and_fallback() {
        let n = json!({"logo_url":"https://a.test/l.png","logo_hash":"h1"});
        assert_eq!(from_site(&n), ("https://a.test/l.png".into(), "h1".into()));
        let old = json!({"logo":"https://a.test/o.png"});
        assert_eq!(from_site(&old).0, "https://a.test/o.png");
        assert_eq!(from_site(&json!({"logo_url":"http://a.test/x.png"})).0, "");
        assert_eq!(from_site(&json!({})), (String::new(), String::new()));
    }

    #[test]
    fn refresh_rules() {
        assert!(needs_refresh(None, "h"));
        assert!(needs_refresh(Some("a"), "b"));
        assert!(!needs_refresh(Some("a"), "a"));
        assert!(!needs_refresh(None, ""));
    }

    #[test]
    fn data_uri_only_images() {
        assert!(data_uri(&json!({"data_uri":"data:image/png;base64,AA"})).is_some());
        assert!(data_uri(&json!({"data_uri":"data:text/html;base64,AA"})).is_none());
        assert!(data_uri(&json!({"data_uri":""})).is_none());
    }
}
