//! Support helpers: a secret-free diagnostics report (the "export logs" file) and the
//! contact-developer mail link. Pure logic, host-testable.

/// Developer contact (the issue tracker) used when the config `contact_email` is empty.
pub const DEFAULT_CONTACT: &str = "https://github.com/morpheusadam/zeonyar/issues";

/// Host part of a site address only: no scheme, no user info, no path, no query.
pub fn host_only(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, h)| h);
    rest.split(['/', '?', '#']).next().unwrap_or("").to_owned()
}

/// Plain-text report: app version, language, platform and the connected hosts. Never tokens.
pub fn report(version: &str, lang: &str, os: &str, sites: &[String]) -> String {
    let mut out =
        format!("ZeonYar diagnostics\nversion: {version}\nlanguage: {lang}\nplatform: {os}\n");
    out.push_str(&format!("sites: {}\n", sites.len()));
    for s in sites {
        out.push_str(&format!("- {}\n", host_only(s)));
    }
    out
}

/// Safe file name for the exported report.
pub fn file_name(version: &str) -> String {
    let v: String = version
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    if v.is_empty() {
        "wpyar-diagnostics.txt".to_owned()
    } else {
        format!("wpyar-diagnostics-{v}.txt")
    }
}

/// `mailto:` link with a subject carrying the app version; an invalid configured address
/// falls back to a new-issue link on the default contact (the project issue tracker).
pub fn mailto(configured: &str, version: &str) -> String {
    let c = configured.trim();
    let ok = c.len() > 3
        && c.matches('@').count() == 1
        && !c.starts_with('@')
        && !c.ends_with('@')
        && c.chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "@.-_+".contains(ch));
    let v: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.')
        .collect();
    if ok {
        format!("mailto:{c}?subject=ZeonYar%20{v}")
    } else {
        format!("{DEFAULT_CONTACT}/new?title=ZeonYar%20{v}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_strips_secrets() {
        assert_eq!(
            host_only("https://user:pw@shop.example/wp-json?token=abc"),
            "shop.example"
        );
        assert_eq!(host_only("shop.example/x"), "shop.example");
        assert_eq!(host_only(""), "");
    }
    #[test]
    fn report_has_hosts_only() {
        let r = report(
            "0.1.0",
            "fa",
            "android",
            &["https://a:b@x.example/p?k=1".into()],
        );
        assert!(r.contains("- x.example\n") && r.contains("sites: 1"));
        assert!(!r.contains("k=1") && !r.contains(":b@"));
    }
    #[test]
    fn names_and_mailto() {
        assert_eq!(file_name("0.1.0"), "wpyar-diagnostics-0.1.0.txt");
        assert_eq!(file_name("../"), "wpyar-diagnostics-...txt");
        assert_eq!(file_name(""), "wpyar-diagnostics.txt");
        assert_eq!(
            mailto("a@b.co", "0.1.0"),
            "mailto:a@b.co?subject=ZeonYar%200.1.0"
        );
        assert_eq!(
            mailto("bad address", "1"),
            format!("{DEFAULT_CONTACT}/new?title=ZeonYar%201")
        );
        assert_eq!(
            mailto("", "1"),
            format!("{DEFAULT_CONTACT}/new?title=ZeonYar%201")
        );
    }
}
