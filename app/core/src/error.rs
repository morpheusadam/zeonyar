//! Plain-language errors: every failure maps to a message key a non-technical user understands.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppError {
    BadQr,
    Offline,
    Timeout,
    CodeExpired,
    Revoked,
    NoPlugin,
    NotFound,
    NoPermission,
    TooManyTries,
    ServerBroken,
    NotHttps,
    NotWordPress,
    RestOff,
    BadLogin,
    Unknown,
}

impl AppError {
    /// i18n key of the headline.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::BadQr => "err.bad_qr",
            Self::Offline => "err.offline",
            Self::Timeout => "err.timeout",
            Self::CodeExpired => "err.code_expired",
            Self::Revoked => "err.revoked",
            Self::NoPlugin => "err.no_plugin",
            Self::NotFound => "err.not_found",
            Self::NoPermission => "err.no_permission",
            Self::TooManyTries => "err.too_many",
            Self::ServerBroken => "err.server",
            Self::NotHttps => "err.not_https",
            Self::NotWordPress => "err.not_wp",
            Self::RestOff => "err.rest_off",
            Self::BadLogin => "err.bad_login",
            Self::Unknown => "err.unknown",
        }
    }
    /// Whether retrying the same action later can work.
    #[must_use]
    pub fn retryable(self) -> bool {
        matches!(
            self,
            Self::Offline | Self::Timeout | Self::ServerBroken | Self::TooManyTries
        )
    }
    /// Like `from_http`, but a 404 on the `wpyar/v1` namespace means the plugin is missing.
    #[must_use]
    pub fn from_http_at(status: u16, code: Option<&str>, path: &str) -> Self {
        if status == 404 && path.contains("wpyar/v1") {
            Self::NoPlugin
        } else {
            Self::from_http(status, code)
        }
    }
    /// Map an HTTP status (+ optional plugin error code) to an error.
    #[must_use]
    pub fn from_http(status: u16, code: Option<&str>) -> Self {
        match (status, code) {
            (_, Some("wpyar_code_expired" | "wpyar_bad_code")) => Self::CodeExpired,
            (401, _) => Self::Revoked,
            (403, _) => Self::NoPermission,
            (404, _) => Self::NotFound,
            (429, _) => Self::TooManyTries,
            (408 | 504, _) => Self::Timeout,
            (500..=599, _) => Self::ServerBroken,
            _ => Self::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_status() {
        assert_eq!(AppError::from_http(401, None), AppError::Revoked);
        assert_eq!(AppError::from_http(404, None), AppError::NotFound);
        assert_eq!(
            AppError::from_http_at(404, None, "/wp-json/wpyar/v1/dashboard"),
            AppError::NoPlugin
        );
        assert_eq!(
            AppError::from_http_at(404, None, "/wp-json/wp/v2/posts/9"),
            AppError::NotFound
        );
        assert!(AppError::Offline.retryable() && AppError::Timeout.retryable());
        assert!(!AppError::NoPlugin.retryable());
        assert_eq!(
            AppError::from_http(400, Some("wpyar_code_expired")),
            AppError::CodeExpired
        );
        assert_eq!(AppError::from_http(502, None), AppError::ServerBroken);
        assert!(AppError::Offline.retryable());
        assert!(!AppError::Revoked.retryable());
    }
    #[test]
    fn keys_unique() {
        let all = [
            AppError::BadQr,
            AppError::Offline,
            AppError::Timeout,
            AppError::CodeExpired,
            AppError::Revoked,
            AppError::NoPlugin,
            AppError::NotFound,
            AppError::NoPermission,
            AppError::TooManyTries,
            AppError::ServerBroken,
            AppError::NotHttps,
            AppError::NotWordPress,
            AppError::RestOff,
            AppError::BadLogin,
            AppError::Unknown,
        ];
        let mut k: Vec<_> = all.iter().map(|e| e.key()).collect();
        k.sort_unstable();
        k.dedup();
        assert_eq!(k.len(), all.len());
    }
}
