//! Plugin download: where the ZeonYar zip comes from (hosted link or the copy bundled in the app)
//! and what it is called on the phone.

/// Where the installable plugin comes from.
#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    /// Config `plugin_download_url` holds a hosted https link: open it.
    Hosted(String),
    /// No hosted link: use the zip bundled in the app.
    Bundled,
}

/// Pick the source from the (possibly empty) config value. Only https links count.
pub fn source(configured: &str) -> Source {
    let u = configured.trim();
    if u.len() > 8 && u.starts_with("https://") && !u.contains(char::is_whitespace) {
        Source::Hosted(u.to_owned())
    } else {
        Source::Bundled
    }
}

/// File name of the bundled zip, stamped with the plugin version (only `[0-9A-Za-z.-]` kept).
pub fn file_name(version: &str) -> String {
    let v: String = version
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    if v.is_empty() {
        "wpyar.zip".to_owned()
    } else {
        format!("wpyar-{v}.zip")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hosted_only_for_https() {
        assert_eq!(source(""), Source::Bundled);
        assert_eq!(source("http://x.example/a.zip"), Source::Bundled);
        assert_eq!(source("https://"), Source::Bundled);
        assert_eq!(source("https://a b"), Source::Bundled);
        assert_eq!(
            source(" https://x.example/a.zip "),
            Source::Hosted("https://x.example/a.zip".into())
        );
    }
    #[test]
    fn name_is_version_stamped_and_safe() {
        assert_eq!(file_name("0.1.0"), "wpyar-0.1.0.zip");
        assert_eq!(file_name("1.0/../x"), "wpyar-1.0..x.zip");
        assert_eq!(file_name(""), "wpyar.zip");
    }
}
