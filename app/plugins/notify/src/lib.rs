//! Background notifications (Kotlin side in `android/`): a WorkManager poller reads
//! `wpyar/v1/events` for every plugin-paired site and posts system notifications, even when the
//! app is closed. The app pushes its sites, tokens and preferences with [`Notify::configure`].
//! On non-Android targets every call answers "unsupported", so the UI simply hides the controls.
use serde_json::{json, Value};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

#[cfg(target_os = "android")]
const IDENTIFIER: &str = "app.wpyar.notify";

/// Handle to the Kotlin plugin, kept in app state.
pub struct Notify<R: Runtime> {
    #[cfg(target_os = "android")]
    handle: tauri::plugin::PluginHandle<R>,
    #[cfg(not(target_os = "android"))]
    _r: std::marker::PhantomData<R>,
}

impl<R: Runtime> Notify<R> {
    /// Blocking call into Kotlin; `Err` carries a short reason (never user data).
    #[cfg(target_os = "android")]
    pub fn call(&self, cmd: &str, args: Value) -> Result<Value, String> {
        self.handle
            .run_mobile_plugin::<Value>(cmd, args)
            .map_err(|e| e.to_string())
    }

    #[cfg(not(target_os = "android"))]
    #[allow(clippy::unused_self, clippy::needless_pass_by_value)]
    pub fn call(&self, _cmd: &str, _args: Value) -> Result<Value, String> {
        let _ = &self._r;
        Err("unsupported".into())
    }

    /// Hand sites, tokens and preferences to the worker store (and (re)schedule or cancel it).
    pub fn configure(&self, payload: &Value, lang: &str) -> Result<Value, String> {
        self.call(
            "configure",
            json!({"json": payload.to_string(), "lang": lang}),
        )
    }

    /// `{permission: granted|denied|prompt, xiaomi, lastRun, needsLogin:[..]}`.
    pub fn status(&self) -> Result<Value, String> {
        self.call("status", json!({}))
    }

    /// Show the system permission dialog (Android 13+); answers like [`Self::status`].
    pub fn ask(&self) -> Result<Value, String> {
        self.call("ask", json!({}))
    }

    /// Open a phone settings page: `app`, `autostart` or `battery`.
    pub fn settings(&self, kind: &str) -> Result<Value, String> {
        self.call("settings", json!({"kind": kind}))
    }

    /// Check every site now and notify (used while the app is open).
    pub fn poll(&self) -> Result<Value, String> {
        self.call("poll", json!({}))
    }

    /// The notification tap that opened the app, once: `{site, type, object_id, target}` or `{}`.
    pub fn launch(&self) -> Result<Value, String> {
        self.call("launch", json!({}))
    }
}

/// Registers the plugin and manages a [`Notify`] in app state.
#[must_use]
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("wpyar-notify")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let n = Notify::<R> {
                handle: api.register_android_plugin(IDENTIFIER, "NotifyPlugin")?,
            };
            #[cfg(not(target_os = "android"))]
            let n = {
                let _ = api;
                Notify::<R> {
                    _r: std::marker::PhantomData,
                }
            };
            app.manage(n);
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    #[cfg(not(target_os = "android"))]
    #[test]
    fn host_build_answers_unsupported() {
        use super::*;
        let n = Notify::<tauri::Wry> {
            _r: std::marker::PhantomData,
        };
        assert_eq!(n.status(), Err("unsupported".to_owned()));
    }
}
