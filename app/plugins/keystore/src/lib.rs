//! Android Keystore wrapping for the per-install secrets key (Kotlin side in `android/`).
//! On non-Android targets `Keystore::available()` is false and the shell uses `NoWrap`.
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};
use wpyar_native::KeyWrap;

#[cfg(target_os = "android")]
const IDENTIFIER: &str = "app.wpyar.keystore";

#[derive(serde::Serialize)]
struct Data {
    data: String,
}
#[derive(serde::Deserialize)]
struct Reply {
    data: String,
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write;
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}
fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok())
        .collect()
}

/// `KeyWrap` backed by the Kotlin plugin; wrap/unwrap are blocking calls.
pub struct Keystore<R: Runtime> {
    #[cfg(target_os = "android")]
    handle: tauri::plugin::PluginHandle<R>,
    #[cfg(not(target_os = "android"))]
    _r: std::marker::PhantomData<R>,
}

impl<R: Runtime> Keystore<R> {
    #[cfg(target_os = "android")]
    fn call(&self, cmd: &str, bytes: &[u8]) -> Option<Vec<u8>> {
        let r: Reply = self
            .handle
            .run_mobile_plugin(cmd, Data { data: hex(bytes) })
            .ok()?;
        unhex(&r.data)
    }
    #[cfg(not(target_os = "android"))]
    #[allow(clippy::unused_self)]
    fn call(&self, _cmd: &str, bytes: &[u8]) -> Option<Vec<u8>> {
        let _ = (
            Data { data: hex(bytes) },
            Reply {
                data: String::new(),
            }
            .data,
        );
        None
    }
}

impl<R: Runtime> KeyWrap for Keystore<R> {
    fn wrap(&self, key: &[u8; 32]) -> Option<Vec<u8>> {
        self.call("wrap", key)
    }
    fn unwrap(&self, blob: &[u8]) -> Option<[u8; 32]> {
        self.call("unwrap", blob)?.try_into().ok()
    }
}

/// Registers the plugin and manages a [`Keystore`] in app state.
#[must_use]
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("wpyar-keystore")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let ks = Keystore::<R> {
                handle: api.register_android_plugin(IDENTIFIER, "KeystorePlugin")?,
            };
            #[cfg(not(target_os = "android"))]
            let ks = {
                let _ = api;
                Keystore::<R> {
                    _r: std::marker::PhantomData,
                }
            };
            app.manage(ks);
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_roundtrip() {
        let b = [0u8, 1, 0xab, 0xff];
        assert_eq!(unhex(&hex(&b)).unwrap(), b);
        assert!(unhex("abc").is_none());
        assert!(unhex("zz").is_none());
    }
}
