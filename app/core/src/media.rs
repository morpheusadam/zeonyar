//! Media library model (More tab): image grid from `GET wpyar/v1/media`. Pure logic, host-testable.
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaItem {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub thumb: String,
    pub width: u32,
    pub height: u32,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaPage {
    pub items: Vec<MediaItem>,
    pub total: u32,
}

/// Rows without an id or any image url are dropped; thumb falls back to the full url.
#[must_use]
pub fn parse_media(v: &Value) -> MediaPage {
    let items: Vec<MediaItem> = v["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    let id = m["id"].as_u64()?;
                    let url = m["url"].as_str().unwrap_or_default().to_owned();
                    let thumb = m["thumb"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map_or_else(|| url.clone(), str::to_owned);
                    if thumb.is_empty() {
                        return None;
                    }
                    let n = |k: &str| u32::try_from(m[k].as_u64().unwrap_or(0)).unwrap_or(0);
                    Some(MediaItem {
                        id,
                        title: m["title"].as_str().unwrap_or_default().to_owned(),
                        url,
                        thumb,
                        width: n("width"),
                        height: n("height"),
                        date: m["date"].as_str().unwrap_or_default().to_owned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let total = u32::try_from(v["total"].as_u64().unwrap_or(0))
        .unwrap_or(0)
        .max(u32::try_from(items.len()).unwrap_or(0));
    MediaPage { items, total }
}

/// Request path for one page (24 per page); the search text is percent-encoded.
#[must_use]
pub fn media_path(search: &str, page: u32) -> String {
    let mut enc = String::new();
    for b in search.trim().bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            enc.push(char::from(b));
        } else {
            enc.push_str(&format!("%{b:02X}"));
        }
    }
    format!(
        "wpyar/v1/media?per_page=24&page={}&search={enc}",
        page.max(1)
    )
}

/// `1200×800` or empty when unknown.
#[must_use]
pub fn dims(m: &MediaItem) -> String {
    if m.width == 0 || m.height == 0 {
        String::new()
    } else {
        format!("{}×{}", m.width, m.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_and_drops_bad_rows() {
        let v = json!({"items":[
            {"id":5,"title":"a","url":"u","thumb":"t","width":100,"height":50,"date":"d"},
            {"id":6,"url":"only"},
            {"id":7},
            {"title":"no id","url":"x"}],"total":9});
        let p = parse_media(&v);
        assert_eq!(p.items.len(), 2);
        assert_eq!(p.items[1].thumb, "only");
        assert_eq!(p.total, 9);
        assert_eq!(dims(&p.items[0]), "100×50");
        assert_eq!(dims(&p.items[1]), "");
    }

    #[test]
    fn total_never_below_items_and_empty_ok() {
        assert_eq!(parse_media(&json!({})).total, 0);
        assert_eq!(parse_media(&json!({"items":[{"id":1,"url":"u"}]})).total, 1);
    }

    #[test]
    fn path_encodes_search() {
        assert_eq!(
            media_path(" blue sink&x ", 0),
            "wpyar/v1/media?per_page=24&page=1&search=blue%20sink%26x"
        );
        assert!(media_path("", 3).ends_with("page=3&search="));
    }
}
