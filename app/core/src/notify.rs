//! Notification preferences: which event types each site may notify about, quiet hours and the
//! sound. Stored as one JSON in the secret store under `KEY`; every value is validated on load.
//! Pure logic, host-testable. Used by the notifications centre now and the push receiver later.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const KEY: &str = "app.notify";
/// Event types the plugin emits (same ids as `wpyar/v1/events`).
pub const TYPES: [&str; 10] = [
    "order",
    "comment",
    "form",
    "low_stock",
    "summary",
    "security",
    "expiry",
    "reminder",
    "chat_message",
    "work",
];
pub const SOUNDS: [&str; 3] = ["default", "chime", "silent"];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NotifyPrefs {
    /// site url -> muted event types (everything is on by default).
    muted: BTreeMap<String, BTreeSet<String>>,
    pub quiet: bool,
    /// Quiet window start / end as minutes after midnight (0..1440); the window may cross midnight.
    pub quiet_from: u16,
    pub quiet_to: u16,
    pub sound: String,
    /// Master switch for background delivery (the Android worker). Off until the user opts in.
    pub enabled: bool,
}

impl Default for NotifyPrefs {
    fn default() -> Self {
        Self {
            muted: BTreeMap::new(),
            quiet: false,
            quiet_from: 22 * 60,
            quiet_to: 7 * 60,
            sound: "default".into(),
            enabled: false,
        }
    }
}

/// `"HH:MM"` -> minutes after midnight.
#[must_use]
pub fn parse_hhmm(s: &str) -> Option<u16> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Minutes after midnight -> `"HH:MM"` (24 h, wraps at a day).
#[must_use]
pub fn hhmm(min: u16) -> String {
    let min = min % 1440;
    format!("{:02}:{:02}", min / 60, min % 60)
}

impl NotifyPrefs {
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let d = Self::default();
        let mut muted = BTreeMap::new();
        if let Some(o) = v.get("muted").and_then(Value::as_object) {
            for (site, list) in o {
                let set: BTreeSet<String> = list
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter(|t| TYPES.contains(t))
                    .map(str::to_owned)
                    .collect();
                if !set.is_empty() {
                    muted.insert(site.clone(), set);
                }
            }
        }
        let min = |k: &str, def: u16| {
            v.get(k)
                .and_then(Value::as_u64)
                .filter(|m| *m < 1440)
                .map_or(def, |m| m as u16)
        };
        let sound = v
            .get("sound")
            .and_then(Value::as_str)
            .filter(|s| SOUNDS.contains(s))
            .unwrap_or(&d.sound)
            .to_owned();
        Self {
            muted,
            quiet: v.get("quiet").and_then(Value::as_bool).unwrap_or(false),
            quiet_from: min("quiet_from", d.quiet_from),
            quiet_to: min("quiet_to", d.quiet_to),
            sound,
            enabled: v.get("enabled").and_then(Value::as_bool).unwrap_or(false),
        }
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        json!({
            "muted": self.muted, "quiet": self.quiet,
            "quiet_from": self.quiet_from, "quiet_to": self.quiet_to, "sound": self.sound,
            "enabled": self.enabled,
        })
        .to_string()
    }

    /// Is `kind` allowed to notify for `site`?
    #[must_use]
    pub fn allows(&self, site: &str, kind: &str) -> bool {
        TYPES.contains(&kind) && !self.muted.get(site).is_some_and(|s| s.contains(kind))
    }

    pub fn set_type(&mut self, site: &str, kind: &str, on: bool) {
        if !TYPES.contains(&kind) {
            return;
        }
        let set = self.muted.entry(site.to_owned()).or_default();
        if on {
            set.remove(kind);
        } else {
            set.insert(kind.to_owned());
        }
        if set.is_empty() {
            self.muted.remove(site);
        }
    }

    /// Is `minute` (minutes after midnight) inside the quiet window?
    #[must_use]
    pub fn in_quiet(&self, minute: u16) -> bool {
        if !self.quiet || self.quiet_from == self.quiet_to {
            return false;
        }
        let m = minute % 1440;
        if self.quiet_from < self.quiet_to {
            (self.quiet_from..self.quiet_to).contains(&m)
        } else {
            m >= self.quiet_from || m < self.quiet_to
        }
    }

    /// Should a push of `kind` from `site` make a sound/banner at `minute`?
    #[must_use]
    pub fn alerts(&self, site: &str, kind: &str, minute: u16) -> bool {
        self.allows(site, kind) && !self.in_quiet(minute) && self.sound != "silent"
    }

    /// Drop settings of sites that were removed from the app.
    pub fn forget_site(&mut self, site: &str) {
        self.muted.remove(site);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_roundtrip_and_allow_everything() {
        let d = NotifyPrefs::default();
        assert_eq!(NotifyPrefs::from_json(&d.to_json()), d);
        for t in TYPES {
            assert!(d.allows("https://a.test", t));
        }
        assert!(!d.allows("https://a.test", "bogus"));
    }

    #[test]
    fn mute_is_per_site_and_roundtrips() {
        let mut p = NotifyPrefs::default();
        p.set_type("https://a.test", "order", false);
        assert!(!p.allows("https://a.test", "order"));
        assert!(p.allows("https://b.test", "order"));
        assert!(p.allows("https://a.test", "form"));
        assert_eq!(NotifyPrefs::from_json(&p.to_json()), p);
        p.set_type("https://a.test", "order", true);
        assert_eq!(p, NotifyPrefs::default());
        p.set_type("https://a.test", "bogus", false);
        assert_eq!(p, NotifyPrefs::default());
    }

    #[test]
    fn quiet_hours_cross_midnight() {
        let mut p = NotifyPrefs::default();
        assert!(!p.in_quiet(23 * 60));
        p.quiet = true;
        assert!(p.in_quiet(23 * 60));
        assert!(p.in_quiet(3 * 60));
        assert!(!p.in_quiet(7 * 60));
        assert!(!p.in_quiet(12 * 60));
        p.quiet_from = 13 * 60;
        p.quiet_to = 14 * 60;
        assert!(p.in_quiet(13 * 60 + 30));
        assert!(!p.in_quiet(14 * 60));
        p.quiet_to = p.quiet_from;
        assert!(!p.in_quiet(13 * 60));
    }

    #[test]
    fn alerts_combine_type_quiet_and_sound() {
        let mut p = NotifyPrefs::default();
        assert!(p.alerts("s", "order", 600));
        p.set_type("s", "order", false);
        assert!(!p.alerts("s", "order", 600));
        p.set_type("s", "order", true);
        p.sound = "silent".into();
        assert!(!p.alerts("s", "order", 600));
    }

    #[test]
    fn corrupt_input_falls_back() {
        assert_eq!(NotifyPrefs::from_json("nope"), NotifyPrefs::default());
        let p = NotifyPrefs::from_json(
            r#"{"muted":{"s":["order","evil"],"t":[]},"quiet_from":5000,"sound":"boom","quiet":"x"}"#,
        );
        assert!(!p.allows("s", "order") && p.allows("s", "form"));
        assert_eq!(p.quiet_from, 22 * 60);
        assert_eq!(p.sound, "default");
        assert!(!p.quiet);
    }

    #[test]
    fn time_text() {
        assert_eq!(parse_hhmm("07:30"), Some(450));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("x"), None);
        assert_eq!(hhmm(450), "07:30");
        assert_eq!(hhmm(1440 + 5), "00:05");
    }

    #[test]
    fn master_switch_is_off_by_default_and_roundtrips() {
        assert!(!NotifyPrefs::default().enabled);
        assert!(!NotifyPrefs::from_json("{}").enabled);
        let p = NotifyPrefs {
            enabled: true,
            ..Default::default()
        };
        assert!(NotifyPrefs::from_json(&p.to_json()).enabled);
        assert!(!NotifyPrefs::from_json(r#"{"enabled":"yes"}"#).enabled);
        assert!(p.allows("s", "expiry") && p.allows("s", "reminder"));
    }

    #[test]
    fn forget_site_clears_mutes() {
        let mut p = NotifyPrefs::default();
        p.set_type("s", "form", false);
        p.forget_site("s");
        assert!(p.allows("s", "form"));
    }
}
