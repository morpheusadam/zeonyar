//! ZeonYar core logic. Host-testable, no UI and no Tauri dependency.

#![forbid(unsafe_code)]
pub mod app_config;
pub mod brand;
pub mod chart;
pub mod chat;
pub mod connect;
pub mod dashboard;
pub mod diag;
pub mod error;
pub mod format;
pub mod http;
pub mod i18n;
pub mod inbox;
pub mod jalali;
pub mod locale;
pub mod logo;
pub mod media;
pub mod notify;
pub mod notify_settings;
pub mod pairing;
pub mod pending;
pub mod plugin_dl;
pub mod posts;
pub mod queue;
pub mod settings;
pub mod shop;
pub mod shopdepth;
pub mod sites;
pub mod store;
pub mod work;

/// Reverse-DNS app identifier shared by Tauri config and the Android package.
pub const APP_ID: &str = "app.wpyar";

/// Greeting shown on the hello screen.
#[must_use]
pub fn greeting() -> &'static str {
    "ZeonYar"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_id_is_stable() {
        assert_eq!(APP_ID, "app.wpyar");
    }

    #[test]
    fn greeting_is_not_empty() {
        assert!(!greeting().is_empty());
    }
}
