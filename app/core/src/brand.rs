//! White-label brand from the plugin settings page (name, accent, logo).
use serde_json::Value;

/// Brand shown instead of the app defaults; empty fields mean "keep default".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brand {
    pub name: String,
    /// `#RRGGBB` or empty.
    pub accent: String,
    /// https URL or empty.
    pub logo: String,
}

impl Brand {
    /// Parse the `/brand` reply, dropping anything invalid.
    pub fn parse(v: &Value) -> Self {
        let name: String = v["name"]
            .as_str()
            .unwrap_or("")
            .trim()
            .chars()
            .take(40)
            .collect();
        let a = v["accent"].as_str().unwrap_or("").trim_start_matches('#');
        let accent = if a.len() == 6 && a.chars().all(|c| c.is_ascii_hexdigit()) {
            format!("#{}", a.to_ascii_uppercase())
        } else {
            String::new()
        };
        let l = v["logo"].as_str().unwrap_or("").trim();
        let logo = if l.starts_with("https://") && !l.contains(char::is_whitespace) {
            l.to_string()
        } else {
            String::new()
        };
        Self { name, accent, logo }
    }

    /// Fill a missing name or logo from the `/site` reply (site title, custom logo or icon).
    pub fn or_site(mut self, site: &Value) -> Self {
        let s = Self::parse(site);
        if self.name.is_empty() {
            self.name = s.name;
        }
        if self.logo.is_empty() {
            self.logo = s.logo;
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.name.is_empty() && self.accent.is_empty() && self.logo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn site_fills_missing_name_and_logo() {
        let site = json!({"name":"Acme Ltd","logo":"https://x.test/s.png","accent":"ff0000"});
        let b = Brand::parse(&json!({})).or_site(&site);
        assert_eq!(b.name, "Acme Ltd");
        assert_eq!(b.logo, "https://x.test/s.png");
        assert!(b.accent.is_empty(), "site never sets the accent");
        let own = Brand::parse(&json!({"name":"Mine"})).or_site(&site);
        assert_eq!(own.name, "Mine");
    }

    #[test]
    fn parses_and_validates() {
        let b =
            Brand::parse(&json!({"name":" Acme ","accent":"12ab34","logo":"https://x.test/l.png"}));
        assert_eq!(b.name, "Acme");
        assert_eq!(b.accent, "#12AB34");
        assert_eq!(b.logo, "https://x.test/l.png");
        assert!(!b.is_empty());
    }

    #[test]
    fn rejects_bad_values() {
        let b = Brand::parse(&json!({"name":"","accent":"red","logo":"http://x.test/l.png"}));
        assert!(b.is_empty());
        assert!(Brand::parse(&json!(null)).is_empty());
        let long = "x".repeat(80);
        assert_eq!(
            Brand::parse(&json!({ "name": long })).name.chars().count(),
            40
        );
    }
}
