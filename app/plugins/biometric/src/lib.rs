//! Biometric unlock: Android `BiometricPrompt` (Kotlin in `android/`) and iOS `LocalAuthentication`
//! (Swift in `ios/`). It only answers "did the owner confirm?"; the PIN stays the fallback and the
//! app never stores biometric data. On other targets nothing is available.
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

#[cfg(target_os = "android")]
const IDENTIFIER: &str = "app.wpyar.biometric";

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_wpyar_biometric);

#[derive(serde::Serialize)]
struct Prompt<'a> {
    title: &'a str,
    cancel: &'a str,
}

#[derive(serde::Deserialize)]
struct Status {
    available: bool,
}

#[derive(serde::Deserialize)]
struct Outcome {
    ok: bool,
}

/// Handle to the native biometric plugin (managed in app state).
pub struct Biometric<R: Runtime> {
    #[cfg(mobile)]
    handle: tauri::plugin::PluginHandle<R>,
    #[cfg(not(mobile))]
    _r: std::marker::PhantomData<R>,
}

impl<R: Runtime> Biometric<R> {
    /// True when the device has an enrolled fingerprint / face that apps may use.
    #[cfg(mobile)]
    pub fn available(&self) -> bool {
        self.handle
            .run_mobile_plugin::<Status>("status", ())
            .is_ok_and(|s| s.available)
    }
    #[cfg(not(mobile))]
    #[allow(clippy::unused_self)]
    pub fn available(&self) -> bool {
        parse_status(r#"{"available":false}"#)
    }

    /// Shows the system prompt; `true` only when the owner confirmed. Blocks until it closes.
    #[cfg(mobile)]
    pub fn authenticate(&self, title: &str, cancel: &str) -> bool {
        self.handle
            .run_mobile_plugin::<Outcome>("authenticate", Prompt { title, cancel })
            .is_ok_and(|o| o.ok)
    }
    #[cfg(not(mobile))]
    #[allow(clippy::unused_self)]
    pub fn authenticate(&self, title: &str, cancel: &str) -> bool {
        let _ = Prompt { title, cancel };
        parse_outcome(r#"{"ok":false}"#)
    }
}

#[cfg(not(mobile))]
fn parse_status(json: &str) -> bool {
    serde_json::from_str::<Status>(json).is_ok_and(|s| s.available)
}
#[cfg(not(mobile))]
fn parse_outcome(json: &str) -> bool {
    serde_json::from_str::<Outcome>(json).is_ok_and(|o| o.ok)
}

/// Registers the plugin and manages a [`Biometric`] in app state.
#[must_use]
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("wpyar-biometric")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let handle = api.register_android_plugin(IDENTIFIER, "BiometricPlugin")?;
            #[cfg(target_os = "ios")]
            let handle = api.register_ios_plugin(init_plugin_wpyar_biometric)?;
            #[cfg(mobile)]
            app.manage(Biometric::<R> { handle });
            #[cfg(not(mobile))]
            {
                let _ = api;
                app.manage(Biometric::<R> {
                    _r: std::marker::PhantomData,
                });
            }
            Ok(())
        })
        .build()
}

#[cfg(all(test, not(mobile)))]
mod tests {
    use super::*;
    #[test]
    fn replies_parse() {
        assert!(parse_status(r#"{"available":true}"#));
        assert!(!parse_status(r#"{"available":false}"#));
        assert!(!parse_status("garbage"));
        assert!(parse_outcome(r#"{"ok":true}"#));
        assert!(!parse_outcome(r#"{}"#));
    }
}
