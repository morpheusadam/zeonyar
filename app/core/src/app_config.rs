//! What the site admin lets the app show and do (plugin page: Features, Menus and plugins).
//! Parsed from `GET wpyar/v1/app-config`. Anything missing or invalid means "allowed", so an
//! old plugin or a failed call never hides screens.
use serde_json::Value;

/// How much of one area the app may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Off,
    Read,
    Write,
}

impl Access {
    fn parse(v: &Value) -> Self {
        match v.as_str() {
            Some("off") => Self::Off,
            Some("read") => Self::Read,
            _ => Self::Write,
        }
    }
}

/// One shown plugin or core menu entry, with its submenus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuEntry {
    pub id: String,
    pub title: String,
    /// wp-admin path such as `admin.php?page=acme`.
    pub url: String,
    pub access: Access,
    /// The plugin says this entry may be opened inside the app (`plugin-pages/open`).
    pub openable: bool,
    pub children: Vec<MenuEntry>,
}

/// One plugin admin page the app may open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PagePick {
    pub id: String,
    pub title: String,
    /// Parent title for a submenu, empty for a top entry.
    pub group: String,
    pub access: Access,
}

/// A checked one-time link from `plugin-pages/open`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageLink {
    pub url: String,
    pub access: Access,
    pub expires_in: u32,
}

/// Parsed app configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppConfig {
    /// `(area, access)` for posts, pages, media, comments, forms, shop.
    areas: Vec<(String, Access)>,
    pub push: bool,
    pub home_grid: bool,
    pub menus: Vec<MenuEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            areas: Vec::new(),
            push: true,
            home_grid: true,
            menus: Vec::new(),
        }
    }
}

fn entry(v: &Value, depth: u8) -> Option<MenuEntry> {
    let id = v["id"].as_str()?.to_string();
    let access = Access::parse(&v["access"]);
    if id.is_empty() || access == Access::Off {
        return None;
    }
    let children = match (depth, v["children"].as_array()) {
        (0..=1, Some(a)) => a.iter().filter_map(|c| entry(c, depth + 1)).collect(),
        _ => Vec::new(),
    };
    Some(MenuEntry {
        id,
        title: v["title"].as_str().unwrap_or("").trim().to_string(),
        url: v["url"].as_str().unwrap_or("").to_string(),
        access,
        openable: v["openable"].as_bool().unwrap_or(false),
        children,
    })
}

/// Check the reply of `plugin-pages/open`: the url must be a `?wpyar_open=<40 hex>` link on the
/// paired site itself (same scheme and host), never anything else, so a bad or hijacked reply
/// cannot send the user to another site.
#[must_use]
pub fn parse_open_reply(v: &Value, site: &str) -> Option<PageLink> {
    let url = v["url"].as_str()?;
    let base = site.trim_end_matches('/');
    let rest = url.strip_prefix(base)?;
    let token = rest.strip_prefix("/?wpyar_open=")?;
    if base.is_empty()
        || token.len() != 40
        || !token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    let expires_in = v["expires_in"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(60)
        .min(600);
    Some(PageLink {
        url: url.to_string(),
        access: Access::parse(&v["access"]),
        expires_in,
    })
}

impl AppConfig {
    /// Parse the `/app-config` reply (the `data` object). Garbage gives the permissive default.
    #[must_use]
    pub fn parse(v: &Value) -> Self {
        let mut areas = Vec::new();
        if let Some(o) = v["areas"].as_object() {
            for (k, a) in o {
                areas.push((k.clone(), Access::parse(a)));
            }
        }
        Self {
            areas,
            push: v["features"]["push"].as_bool().unwrap_or(true),
            home_grid: v["display"]["home_grid"].as_bool().unwrap_or(true),
            menus: v["menus"]
                .as_array()
                .map(|a| a.iter().filter_map(|m| entry(m, 0)).collect())
                .unwrap_or_default(),
        }
    }

    /// Access for a built-in area (`posts`, `pages`, `media`, `comments`, `forms`, `shop`).
    #[must_use]
    pub fn access(&self, area: &str) -> Access {
        self.areas
            .iter()
            .find(|(k, _)| k == area)
            .map_or(Access::Write, |(_, a)| *a)
    }

    #[must_use]
    pub fn can_see(&self, area: &str) -> bool {
        self.access(area) != Access::Off
    }

    #[must_use]
    pub fn can_write(&self, area: &str) -> bool {
        self.access(area) == Access::Write
    }

    /// Tab index: 0 Home, 1 Posts, 2 Products, 3 Orders, 4 More, 5 Store (Woo hub).
    #[must_use]
    pub fn tab_visible(&self, tab: usize) -> bool {
        match tab {
            1 => self.can_see("posts"),
            2 | 3 | 5 => self.can_see("shop"),
            _ => true,
        }
    }

    /// Plugin entries the admin switched on (everything not tied to a built-in screen).
    #[must_use]
    pub fn plugin_menus(&self) -> Vec<&MenuEntry> {
        self.menus.iter().collect()
    }

    /// Plugin pages the app may open: every openable entry and submenu, flattened.
    #[must_use]
    pub fn plugin_pages(&self) -> Vec<PagePick> {
        fn walk(e: &MenuEntry, group: &str, out: &mut Vec<PagePick>) {
            if e.openable {
                out.push(PagePick {
                    id: e.id.clone(),
                    title: e.title.clone(),
                    group: group.to_string(),
                    access: e.access,
                });
            }
            for c in &e.children {
                walk(c, &e.title, out);
            }
        }
        let mut out = Vec::new();
        for e in &self.menus {
            walk(e, "", &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_or_garbage_allows_everything() {
        for v in [json!(null), json!({}), json!("x"), json!({"areas": 3})] {
            let c = AppConfig::parse(&v);
            assert!(c.can_write("posts") && c.can_write("shop"));
            assert!(c.tab_visible(1) && c.tab_visible(2) && c.tab_visible(3));
            assert!(c.push && c.home_grid && c.menus.is_empty());
        }
    }

    #[test]
    fn off_and_read_follow_the_plugin() {
        let c = AppConfig::parse(&json!({
            "areas": {"posts":"read","shop":"off","comments":"write","forms":"bogus"},
            "features": {"push": false},
            "display": {"home_grid": false}
        }));
        assert!(c.can_see("posts") && !c.can_write("posts"));
        assert!(!c.can_see("shop"));
        assert!(!c.tab_visible(2) && !c.tab_visible(3) && c.tab_visible(1));
        assert!(c.can_write("comments"));
        assert!(c.can_write("forms"), "an unknown value is not a lock-out");
        assert!(
            c.can_write("media"),
            "an area that is not listed stays allowed"
        );
        assert!(!c.push && !c.home_grid);
    }

    #[test]
    fn menu_tree_drops_off_entries_and_caps_depth() {
        let c = AppConfig::parse(&json!({"menus": [
            {"id":"m_a","title":" Acme ","url":"admin.php?page=acme","access":"read","children":[
                {"id":"m_a_1","title":"Sub","url":"admin.php?page=s","access":"write","children":[
                    {"id":"m_a_1_1","title":"Deep","url":"x","access":"write","children":[
                        {"id":"m_a_1_1_1","title":"Too deep","url":"y","access":"write"}]}]},
                {"id":"m_a_2","title":"Hidden","url":"z","access":"off"}]},
            {"id":"m_b","title":"Off","url":"q","access":"off"},
            {"title":"No id","access":"write"}
        ]}));
        assert_eq!(c.plugin_menus().len(), 1);
        let a = &c.menus[0];
        assert_eq!(a.title, "Acme");
        assert_eq!(a.access, Access::Read);
        assert_eq!(a.children.len(), 1);
        let deep = &a.children[0].children[0];
        assert_eq!(deep.title, "Deep");
        assert!(deep.children.is_empty(), "depth is capped at three levels");
    }

    #[test]
    fn openable_pages_are_flattened_and_default_to_closed() {
        let c = AppConfig::parse(&json!({"menus": [
            {"id":"m_a","title":"Acme","url":"admin.php?page=a","access":"read","openable":true,"children":[
                {"id":"m_a_1","title":"Sub","url":"admin.php?page=s","access":"write","openable":true},
                {"id":"m_a_2","title":"Closed","url":"admin.php?page=c","access":"read"}]},
            {"id":"m_p","title":"Posts","url":"edit.php","access":"write"}
        ]}));
        let p = c.plugin_pages();
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].id.as_str(), p[0].group.as_str()), ("m_a", ""));
        assert_eq!(p[0].access, Access::Read);
        assert_eq!((p[1].id.as_str(), p[1].group.as_str()), ("m_a_1", "Acme"));
        assert_eq!(p[1].access, Access::Write);
        assert!(AppConfig::parse(&json!({})).plugin_pages().is_empty());
    }

    #[test]
    fn open_reply_only_accepts_a_token_link_on_the_site() {
        let tok = "0123456789abcdef0123456789abcdef01234567";
        let ok = json!({"url": format!("https://shop.test/?wpyar_open={tok}"), "access": "read", "expires_in": 60});
        let l = parse_open_reply(&ok, "https://shop.test/").expect("valid link");
        assert_eq!(l.access, Access::Read);
        assert_eq!(l.expires_in, 60);
        for bad in [
            format!("https://evil.test/?wpyar_open={tok}"),
            format!("https://shop.test.evil.test/?wpyar_open={tok}"),
            format!("http://shop.test/?wpyar_open={tok}"),
            format!("https://shop.test/wp-admin/?wpyar_open={tok}"),
            format!("https://shop.test/?wpyar_open={tok}&x=1"),
            "https://shop.test/?wpyar_open=short".to_string(),
            format!("https://shop.test/?wpyar_open={}", tok.to_uppercase()),
            "javascript:alert(1)".to_string(),
        ] {
            assert!(
                parse_open_reply(&json!({"url": bad}), "https://shop.test").is_none(),
                "{bad}"
            );
        }
        assert!(parse_open_reply(&json!({}), "https://shop.test").is_none());
        assert!(parse_open_reply(&ok, "").is_none());
    }
}
