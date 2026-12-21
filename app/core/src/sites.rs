//! Multi-site store (pure data; persistence done by the shell). Tokens live in secure storage, never here.

/// Site accent colours offered in site settings (brand-friendly, readable on white).
pub const COLORS: [&str; 8] = [
    "#0f8b8d", "#2563eb", "#0e7490", "#db2777", "#dc2626", "#ea580c", "#65a30d", "#475569",
];
/// Site icon ids (keys of the UI icon set).
pub const ICONS: [&str; 6] = ["globe", "bag", "msg", "mail", "inbox", "cloud"];

/// Valid colour or the first palette colour.
#[must_use]
pub fn clean_color(c: &str) -> &'static str {
    COLORS
        .iter()
        .find(|x| x.eq_ignore_ascii_case(c))
        .copied()
        .unwrap_or(COLORS[0])
}
/// Valid icon id or the first icon.
#[must_use]
pub fn clean_icon(i: &str) -> &'static str {
    ICONS.iter().find(|x| **x == i).copied().unwrap_or(ICONS[0])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub id: u32,
    pub name: String,
    pub url: String,
    pub color: String,
    /// Icon id from [`ICONS`] shown next to the site name.
    pub icon: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SiteStore {
    sites: Vec<Site>,
    active: Option<u32>,
    next_id: u32,
}

impl SiteStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
    /// Add a site (same URL re-pairs: replaces name, keeps id). The first site becomes active.
    pub fn add(&mut self, name: &str, url: &str, color: &str) -> u32 {
        let url = url.trim_end_matches('/').to_lowercase();
        if let Some(s) = self.sites.iter_mut().find(|s| s.url == url) {
            name.clone_into(&mut s.name);
            return s.id;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.sites.push(Site {
            id,
            name: name.to_owned(),
            url,
            color: color.to_owned(),
            icon: ICONS[0].to_owned(),
        });
        if self.active.is_none() {
            self.active = Some(id);
        }
        id
    }
    pub fn remove(&mut self, id: u32) {
        self.sites.retain(|s| s.id != id);
        if self.active == Some(id) {
            self.active = self.sites.first().map(|s| s.id);
        }
    }
    pub fn rename(&mut self, id: u32, name: &str) {
        if let Some(s) = self.sites.iter_mut().find(|s| s.id == id) {
            name.clone_into(&mut s.name);
        }
    }
    /// Set colour + icon (invalid values fall back to defaults).
    pub fn set_style(&mut self, id: u32, color: &str, icon: &str) {
        if let Some(s) = self.sites.iter_mut().find(|s| s.id == id) {
            clean_color(color).clone_into(&mut s.color);
            clean_icon(icon).clone_into(&mut s.icon);
        }
    }
    /// Switch the active site; unknown ids are ignored.
    pub fn switch(&mut self, id: u32) {
        if self.sites.iter().any(|s| s.id == id) {
            self.active = Some(id);
        }
    }
    #[must_use]
    pub fn active(&self) -> Option<&Site> {
        self.sites.iter().find(|s| Some(s.id) == self.active)
    }
    #[must_use]
    pub fn all(&self) -> &[Site] {
        &self.sites
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn add_switch_remove() {
        let mut s = SiteStore::new();
        let a = s.add("A", "https://a.com/", "#0aa");
        let b = s.add("B", "https://b.com", "#a00");
        assert_eq!(s.active().unwrap().id, a);
        s.switch(b);
        assert_eq!(s.active().unwrap().name, "B");
        s.remove(b);
        assert_eq!(s.active().unwrap().id, a);
        assert_eq!(s.add("A2", "HTTPS://a.com", "#0aa"), a);
        assert_eq!(s.all().len(), 1);
        assert_eq!(s.active().unwrap().name, "A2");
    }
    #[test]
    fn style_is_validated() {
        let mut s = SiteStore::new();
        let a = s.add("A", "https://a.com", "#0aa");
        s.set_style(a, "#2563EB", "bag");
        assert_eq!(s.active().unwrap().color, "#2563eb");
        assert_eq!(s.active().unwrap().icon, "bag");
        s.set_style(a, "red", "nope");
        assert_eq!(s.active().unwrap().color, COLORS[0]);
        assert_eq!(s.active().unwrap().icon, "globe");
    }
}
