//! App settings One flat model, JSON in the secret store under
//! `KEY`; every value is clamped on load so a corrupt or old file can never break the UI.
use serde_json::{json, Value};

/// Secret-store key holding the settings JSON.
pub const KEY: &str = "app.settings";
/// Secret-store key holding the PIN record (`salt$hash`), never inside the settings JSON.
pub const PIN_KEY: &str = "app.pin";
/// Secret-store key of the persisted PIN lockout state (`fails:until_ms`).
pub const LOCK_STATE_KEY: &str = "app.pin_state";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    Auto,
    Light,
    Dark,
}

impl ThemeMode {
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
    #[must_use]
    pub fn from_key(s: &str) -> Self {
        match s {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::Auto,
        }
    }
    /// Value of `<html data-theme>`; `None` = follow the system.
    #[must_use]
    pub fn attr(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Light => Some("light"),
            Self::Dark => Some("dark"),
        }
    }
    /// The theme to paint: an explicit choice wins, "system" follows the device (dark if unknown).
    #[must_use]
    pub fn resolve(self, system_light: bool) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Auto if system_light => "light",
            Self::Auto => "dark",
        }
    }
}

/// Accent presets `(key, hex)`: brand orange is the default, the rest are tasteful alternatives.
/// Glow, tints, gradient and the text on the accent are all derived from the hex by
/// [`accent_vars`], so a preset recolours the whole app through tokens.
pub const ACCENTS: [(&str, &str); 6] = [
    ("orange", "#f87b16"),
    ("blue", "#3b82f6"),
    ("teal", "#14b8a6"),
    ("graphite", "#475569"),
    ("rose", "#f43f5e"),
    ("green", "#22c55e"),
];
/// Key of the default accent (the CSS already is this colour, so it needs no inline override).
pub const DEFAULT_ACCENT: &str = "orange";
/// Tab-bar order the app can open on (index = tab index).
pub const START_TABS: [&str; 5] = ["home", "posts", "products", "orders", "more"];
/// Row/card density.
pub const DENSITIES: [&str; 2] = ["comfortable", "compact"];

/// `#rrggbb` to bytes.
#[must_use]
pub fn hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

/// Readable text colour on a filled accent: dark ink on light accents, white on dark ones.
#[must_use]
pub fn on_color(hex: &str) -> &'static str {
    let Some((r, g, b)) = hex_rgb(hex) else {
        return "#363636";
    };
    let lin = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
    // contrast vs white compared with contrast vs the dark ink (luminance ~0.004)
    if 1.05 / (l + 0.05) >= (l + 0.05) / 0.054 {
        "#ffffff"
    } else {
        "#363636"
    }
}

/// Inline custom properties that recolour the app with `hex` (a preset or a site's brand colour);
/// empty for an invalid colour.
#[must_use]
pub fn accent_vars(hex: &str) -> String {
    let Some((r, g, b)) = hex_rgb(hex) else {
        return String::new();
    };
    format!(
        "--wy-teal:{hex};--wy-primary-rgb:{r} {g} {b};--wy-on-primary:{};\
         --wy-grad-primary:linear-gradient(135deg,{hex},color-mix(in srgb,{hex} 62%,#fff));",
        on_color(hex)
    )
}

/// File marker of an exported settings bundle.
pub const BUNDLE_APP: &str = "wpyar-settings";

/// What an import carries.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bundle {
    pub settings: Settings,
    /// Raw Home-layout / notification-rules JSON when present (their own parsers clamp them).
    pub layout: Option<String>,
    pub notify: Option<String>,
}

/// Export text: settings plus the Home layout and notification rules, which are stored apart.
#[must_use]
pub fn export_bundle(s: &Settings, layout: Option<&str>, notify: Option<&str>) -> String {
    let parse = |t: Option<&str>| t.and_then(|x| serde_json::from_str::<Value>(x).ok());
    serde_json::to_string_pretty(&json!({
        "app": BUNDLE_APP, "version": 1,
        "settings": s.export_value(),
        "layout": parse(layout), "notify": parse(notify),
    }))
    .unwrap_or_default()
}

/// Read an export back. `current` supplies the lock fields, which an import never changes.
/// The error is the i18n key of a plain message.
pub fn import_bundle(text: &str, current: &Settings) -> Result<Bundle, &'static str> {
    let v: Value = serde_json::from_str(text.trim()).map_err(|_| "set.import_bad")?;
    if v.get("app").and_then(Value::as_str) != Some(BUNDLE_APP) || !v["settings"].is_object() {
        return Err("set.import_bad");
    }
    let mut settings = Settings::from_json(&v["settings"].to_string());
    settings.lock_enabled = current.lock_enabled;
    settings.lock_delay = current.lock_delay;
    settings.biometric = current.biometric;
    let sub = |k: &str| v[k].is_object().then(|| v[k].to_string());
    Ok(Bundle {
        settings,
        layout: sub("layout"),
        notify: sub("notify"),
    })
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Settings {
    pub theme: ThemeMode,
    pub accent: String,
    /// Extra glass blur 0..=100 (0 = design default, tinted fills without real blur).
    pub glass: u8,
    pub reduce_transparency: bool,
    pub reduce_motion: bool,
    pub haptics: bool,
    /// Text size in percent, 100..=200.
    pub text_scale: u16,
    /// Simple mode hides advanced controls (default for non-technical users).
    pub pro_mode: bool,
    pub lang: String,
    pub jalali: bool,
    pub persian_digits: bool,
    /// New posts start as `draft` or `publish`.
    pub default_status: String,
    /// Upload JPEG quality 40..=100.
    pub image_quality: u8,
    pub autosave: bool,
    pub data_saver: bool,
    pub lock_enabled: bool,
    /// Seconds in background before the lock returns.
    pub lock_delay: u32,
    /// Fingerprint / face unlock as a shortcut for the PIN (needs `lock_enabled`).
    pub biometric: bool,
    pub hide_in_switcher: bool,
    /// Tab the app opens on (index into the tab bar, 0..=4).
    pub start_tab: u8,
    /// `comfortable` or `compact` (tighter rows and cards).
    pub density: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Auto,
            accent: DEFAULT_ACCENT.into(),
            glass: 0,
            reduce_transparency: false,
            reduce_motion: false,
            haptics: true,
            text_scale: 100,
            pro_mode: false,
            lang: "fa".into(),
            jalali: true,
            persian_digits: true,
            default_status: "draft".into(),
            image_quality: 85,
            autosave: true,
            data_saver: false,
            lock_enabled: false,
            lock_delay: 30,
            biometric: false,
            hide_in_switcher: true,
            start_tab: 0,
            density: "comfortable".into(),
        }
    }
}

fn b(v: &Value, k: &str, d: bool) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(d)
}
fn n(v: &Value, k: &str, d: u64, lo: u64, hi: u64) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(d).clamp(lo, hi)
}
fn s(v: &Value, k: &str, d: &str, allowed: &[&str]) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|x| allowed.contains(x))
        .unwrap_or(d)
        .to_owned()
}

impl Settings {
    /// Parse stored JSON; anything missing, wrong-typed or out of range falls back to the default.
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let d = Self::default();
        let accents: Vec<&str> = ACCENTS.iter().map(|a| a.0).collect();
        Self {
            theme: ThemeMode::from_key(v.get("theme").and_then(Value::as_str).unwrap_or("")),
            accent: s(&v, "accent", &d.accent, &accents),
            glass: n(&v, "glass", 0, 0, 100) as u8,
            reduce_transparency: b(&v, "reduce_transparency", d.reduce_transparency),
            reduce_motion: b(&v, "reduce_motion", d.reduce_motion),
            haptics: b(&v, "haptics", d.haptics),
            text_scale: n(&v, "text_scale", 100, 100, 200) as u16,
            pro_mode: b(&v, "pro_mode", d.pro_mode),
            lang: s(&v, "lang", &d.lang, &["fa", "en"]),
            jalali: b(&v, "jalali", d.jalali),
            persian_digits: b(&v, "persian_digits", d.persian_digits),
            default_status: s(
                &v,
                "default_status",
                &d.default_status,
                &["draft", "publish"],
            ),
            image_quality: n(&v, "image_quality", 85, 40, 100) as u8,
            autosave: b(&v, "autosave", d.autosave),
            data_saver: b(&v, "data_saver", d.data_saver),
            lock_enabled: b(&v, "lock_enabled", d.lock_enabled),
            lock_delay: n(&v, "lock_delay", 30, 0, 3600) as u32,
            biometric: b(&v, "biometric", d.biometric),
            hide_in_switcher: b(&v, "hide_in_switcher", d.hide_in_switcher),
            start_tab: n(&v, "start_tab", 0, 0, 4) as u8,
            density: s(&v, "density", &d.density, &DENSITIES),
        }
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        json!({
            "theme": self.theme.key(), "accent": self.accent, "glass": self.glass,
            "reduce_transparency": self.reduce_transparency, "reduce_motion": self.reduce_motion,
            "haptics": self.haptics, "text_scale": self.text_scale, "pro_mode": self.pro_mode,
            "lang": self.lang, "jalali": self.jalali, "persian_digits": self.persian_digits,
            "default_status": self.default_status, "image_quality": self.image_quality,
            "autosave": self.autosave, "data_saver": self.data_saver,
            "lock_enabled": self.lock_enabled, "lock_delay": self.lock_delay, "biometric": self.biometric,
            "hide_in_switcher": self.hide_in_switcher,
            "start_tab": self.start_tab, "density": self.density,
        })
        .to_string()
    }

    /// Settings as a portable JSON object: everything but the lock fields (a PIN is never exported,
    /// and a lock imported without its PIN would lock the user out).
    #[must_use]
    pub fn export_value(&self) -> Value {
        let mut v: Value = serde_json::from_str(&self.to_json()).unwrap_or(Value::Null);
        if let Some(o) = v.as_object_mut() {
            for k in ["lock_enabled", "lock_delay", "biometric"] {
                o.remove(k);
            }
        }
        v
    }

    /// Hex colour of a non-default preset; `None` for the default (so a site's brand colour can
    /// still show while the user keeps the default accent).
    #[must_use]
    pub fn accent_hex(&self) -> Option<&'static str> {
        ACCENTS
            .iter()
            .find(|a| a.0 == self.accent && a.0 != DEFAULT_ACCENT)
            .map(|a| a.1)
    }

    /// `<html>` font-size so every rem-based size scales (text up to 200%).
    #[must_use]
    pub fn root_font_size(&self) -> String {
        format!("{}%", self.text_scale)
    }

    /// Blur radius in px for the glass slider (0 = none, 24px at 100).
    #[must_use]
    pub fn blur_px(&self) -> u32 {
        u32::from(self.glass) * 24 / 100
    }

    /// Whether the app must ask for the unlock when returning after `away_secs` in the background.
    #[must_use]
    pub fn needs_unlock(&self, away_secs: u32) -> bool {
        self.lock_enabled && away_secs >= self.lock_delay
    }

    /// Whether the lock screen should offer biometric unlock: only on top of a PIN and only when
    /// the device can do it. The PIN always stays available as the fallback.
    #[must_use]
    pub fn biometric_offered(&self, device_available: bool) -> bool {
        self.lock_enabled && self.biometric && device_available
    }
}

// ---- PIN (4..=8 digits). Salted, iterated SHA-256; the record is `salt_hex$hash_hex`. ----

const K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// SHA-256 (small, dependency-free; only used for the PIN record).
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0_u32; 64];
        for (i, c) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0_u8; 32];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|x| format!("{x:02x}")).collect()
}

fn stretch(salt: &str, pin: &str) -> String {
    let mut d = sha256(format!("{salt}:{pin}").as_bytes());
    for _ in 0..20_000 {
        let mut buf = d.to_vec();
        buf.extend_from_slice(pin.as_bytes());
        d = sha256(&buf);
    }
    hex(&d)
}

/// A PIN is 4 to 8 ASCII digits.
#[must_use]
pub fn pin_valid(pin: &str) -> bool {
    (4..=8).contains(&pin.len()) && pin.bytes().all(|c| c.is_ascii_digit())
}

/// Build the stored record for `pin` with a caller-supplied random `salt` (hex, from the OS RNG).
#[must_use]
pub fn pin_record(pin: &str, salt: &str) -> Option<String> {
    pin_valid(pin).then(|| format!("{salt}${}", stretch(salt, pin)))
}

/// Seconds to wait before the next PIN try after `fails` wrong tries in a row
/// (free for the first 4, then 30 s doubling, capped at 15 minutes).
#[must_use]
pub fn lockout_secs(fails: u32) -> u32 {
    if fails < 5 {
        return 0;
    }
    30u32.saturating_mul(1u32 << (fails - 5).min(5)).min(900)
}

/// Encode the lockout state (`fails` in a row, `until_ms` = epoch ms when tries resume).
#[must_use]
pub fn lock_state_encode(fails: u32, until_ms: f64) -> String {
    format!("{fails}:{}", until_ms.max(0.0) as u64)
}

/// Decode the lockout state; garbage gives (0, 0.0). A restart cannot reset the counter.
#[must_use]
pub fn lock_state_decode(s: &str) -> (u32, f64) {
    let Some((f, u)) = s.split_once(':') else {
        return (0, 0.0);
    };
    match (f.parse::<u32>(), u.parse::<u64>()) {
        (Ok(f), Ok(u)) => (f.min(1000), u as f64),
        _ => (0, 0.0),
    }
}

/// Constant-time compare of `pin` against a stored record.
#[must_use]
pub fn pin_check(record: &str, pin: &str) -> bool {
    let Some((salt, hash)) = record.split_once('$') else {
        return false;
    };
    if !pin_valid(pin) {
        return false;
    }
    let got = stretch(salt, pin);
    got.len() == hash.len()
        && got
            .bytes()
            .zip(hash.bytes())
            .fold(0_u8, |a, (x, y)| a | (x ^ y))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_roundtrip() {
        let d = Settings::default();
        assert_eq!(Settings::from_json(&d.to_json()), d);
    }

    #[test]
    fn corrupt_or_out_of_range_values_fall_back() {
        assert_eq!(Settings::from_json("not json"), Settings::default());
        let s = Settings::from_json(
            r#"{"text_scale":900,"glass":"x","accent":"pink","lang":"de","image_quality":5,"lock_delay":99999,"default_status":"x"}"#,
        );
        assert_eq!(s.text_scale, 200);
        assert_eq!(s.glass, 0);
        assert_eq!(s.accent, DEFAULT_ACCENT);
        assert_eq!(s.lang, "fa");
        assert_eq!(s.image_quality, 40);
        assert_eq!(s.lock_delay, 3600);
        assert_eq!(s.default_status, "draft");
        let low = Settings::from_json(r#"{"text_scale":10}"#);
        assert_eq!(low.text_scale, 100);
    }

    #[test]
    fn accent_presets_are_valid_and_readable() {
        assert_eq!(ACCENTS[0].0, DEFAULT_ACCENT);
        for (_, hex) in ACCENTS {
            assert!(hex_rgb(hex).is_some(), "{hex}");
            let v = accent_vars(hex);
            assert!(v.contains("--wy-primary-rgb:") && v.contains("--wy-on-primary:"));
        }
        assert_eq!(hex_rgb("#f87b16"), Some((248, 123, 22)));
        assert_eq!(hex_rgb("f87b16"), None);
        assert_eq!(hex_rgb("#12345"), None);
        assert_eq!(hex_rgb("#+f0000"), None);
        assert_eq!(hex_rgb("#gg0000"), None);
        assert_eq!(hex_rgb("#-1-1-1"), None);
        assert_eq!(accent_vars("nope"), "");
        assert_eq!(on_color("#f87b16"), "#363636");
        assert_eq!(on_color("#22c55e"), "#363636");
        assert_eq!(on_color("#1e3a8a"), "#ffffff");
    }

    #[test]
    fn theme_follows_system_only_in_auto() {
        assert_eq!(ThemeMode::Auto.resolve(true), "light");
        assert_eq!(ThemeMode::Auto.resolve(false), "dark");
        assert_eq!(ThemeMode::Dark.resolve(true), "dark");
        assert_eq!(ThemeMode::Light.resolve(false), "light");
    }

    #[test]
    fn start_tab_and_density_are_clamped() {
        let s = Settings::from_json(r#"{"start_tab":3,"density":"compact"}"#);
        assert_eq!((s.start_tab, s.density.as_str()), (3, "compact"));
        let bad = Settings::from_json(r#"{"start_tab":99,"density":"huge"}"#);
        assert_eq!((bad.start_tab, bad.density.as_str()), (4, "comfortable"));
        assert_eq!(Settings::default().start_tab, 0);
        assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    #[test]
    fn export_import_roundtrip_keeps_lock_untouched() {
        let a = Settings {
            accent: "rose".into(),
            start_tab: 2,
            density: "compact".into(),
            theme: ThemeMode::Light,
            lock_enabled: true,
            lock_delay: 99,
            ..Settings::default()
        };
        let text = export_bundle(&a, Some(r#"{"order":["sales"]}"#), Some("not json"));
        assert!(!text.contains("lock_enabled") && !text.contains("lock_delay"));
        let cur = Settings {
            lock_delay: 5,
            ..Settings::default()
        };
        let b = import_bundle(&text, &cur).unwrap();
        assert_eq!(b.settings.accent, "rose");
        assert_eq!(b.settings.start_tab, 2);
        assert_eq!(b.settings.theme, ThemeMode::Light);
        assert!(!b.settings.lock_enabled && b.settings.lock_delay == 5);
        assert!(b.layout.is_some());
        assert!(b.notify.is_none());
    }

    #[test]
    fn import_rejects_foreign_or_broken_text() {
        let d = Settings::default();
        assert!(import_bundle("{{", &d).is_err());
        assert!(import_bundle("[]", &d).is_err());
        assert!(import_bundle(r#"{"app":"other","settings":{}}"#, &d).is_err());
        assert!(import_bundle(r#"{"app":"wpyar-settings"}"#, &d).is_err());
        let b = import_bundle(
            r#"{"app":"wpyar-settings","settings":{"text_scale":9000,"accent":"x","start_tab":50}}"#,
            &d,
        )
        .unwrap();
        assert_eq!(b.settings.text_scale, 200);
        assert_eq!(b.settings.accent, DEFAULT_ACCENT);
        assert_eq!(b.settings.start_tab, 4);
    }

    #[test]
    fn derived_values() {
        let mut s = Settings::default();
        assert_eq!(s.accent_hex(), None);
        s.accent = "blue".into();
        assert_eq!(s.accent_hex(), Some("#3b82f6"));
        s.text_scale = 150;
        assert_eq!(s.root_font_size(), "150%");
        s.glass = 50;
        assert_eq!(s.blur_px(), 12);
        assert_eq!(ThemeMode::Dark.attr(), Some("dark"));
        assert_eq!(ThemeMode::from_key("weird"), ThemeMode::Auto);
    }

    #[test]
    fn biometric_needs_pin_and_device() {
        let mut s = Settings::default();
        assert!(!s.biometric);
        s.biometric = true;
        assert!(!s.biometric_offered(true), "no PIN, no biometric");
        s.lock_enabled = true;
        assert!(s.biometric_offered(true));
        assert!(!s.biometric_offered(false));
        let back = Settings::from_json(&s.to_json());
        assert!(back.biometric && back.lock_enabled);
        assert!(!Settings::from_json("{}").biometric);
    }

    #[test]
    fn lock_delay_logic() {
        let mut s = Settings::default();
        assert!(!s.needs_unlock(9999));
        s.lock_enabled = true;
        s.lock_delay = 30;
        assert!(!s.needs_unlock(10));
        assert!(s.needs_unlock(30));
        s.lock_delay = 0;
        assert!(s.needs_unlock(0));
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn pin_record_and_check() {
        assert!(!pin_valid("123"));
        assert!(!pin_valid("12a4"));
        assert!(pin_valid("1234"));
        assert!(pin_record("12", "ab").is_none());
        let r = pin_record("2468", "0a1b2c").unwrap();
        assert!(r.starts_with("0a1b2c$"));
        assert!(pin_check(&r, "2468"));
        assert!(!pin_check(&r, "2469"));
        assert!(!pin_check("garbage", "2468"));
        assert_ne!(r, pin_record("2468", "ffff").unwrap());
    }

    #[test]
    fn lock_state_round_trips_and_rejects_garbage() {
        let s = lock_state_encode(7, 1_800_000_123_456.0);
        assert_eq!(lock_state_decode(&s), (7, 1_800_000_123_456.0));
        assert_eq!(lock_state_decode(""), (0, 0.0));
        assert_eq!(lock_state_decode("x:y"), (0, 0.0));
        assert_eq!(lock_state_decode("99999:5").0, 1000);
    }
    #[test]
    fn lockout_grows_and_caps() {
        assert_eq!(lockout_secs(0), 0);
        assert_eq!(lockout_secs(4), 0);
        assert_eq!(lockout_secs(5), 30);
        assert_eq!(lockout_secs(6), 60);
        assert_eq!(lockout_secs(40), 900);
    }
}
