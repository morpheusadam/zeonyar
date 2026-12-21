//! Secret storage (Tauri keystore implements `SecretStore`) and an offline response cache.

use crate::error::AppError;
use crate::http::{ApiClient, Transport};
use serde_json::Value;
use std::collections::HashMap;

pub trait SecretStore {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&mut self, key: &str, value: &str);
    fn remove(&mut self, key: &str);
}

#[derive(Debug, Default)]
pub struct MemSecrets(HashMap<String, String>);

impl SecretStore for MemSecrets {
    fn get(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: &str) {
        self.0.insert(key.to_owned(), value.to_owned());
    }
    fn remove(&mut self, key: &str) {
        self.0.remove(key);
    }
}

/// Key under which a site's app password is stored.
#[must_use]
pub fn secret_key(site_id: u32) -> String {
    format!("site.{site_id}.app_password")
}

/// Response cache with a timestamp per entry; serialises to JSON for the SQLite/file layer.
#[derive(Debug, Default)]
pub struct Cache {
    entries: HashMap<String, (u64, Value)>,
}

impl Cache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
    pub fn put(&mut self, key: &str, now: u64, value: Value) {
        self.entries.insert(key.to_owned(), (now, value));
    }
    /// Entry no older than `max_age` seconds.
    #[must_use]
    pub fn fresh(&self, key: &str, now: u64, max_age: u64) -> Option<&Value> {
        self.entries
            .get(key)
            .filter(|(t, _)| now.saturating_sub(*t) <= max_age)
            .map(|(_, v)| v)
    }
    /// Entry of any age (shown when offline).
    #[must_use]
    pub fn stale(&self, key: &str) -> Option<&Value> {
        self.entries.get(key).map(|(_, v)| v)
    }
    #[must_use]
    pub fn to_json(&self) -> String {
        let m: serde_json::Map<String, Value> = self
            .entries
            .iter()
            .map(|(k, (t, v))| (k.clone(), serde_json::json!({"t": t, "v": v})))
            .collect();
        Value::Object(m).to_string()
    }
    #[must_use]
    pub fn from_json(s: &str) -> Self {
        let mut c = Self::new();
        if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(s) {
            for (k, e) in m {
                if let (Some(t), Some(v)) = (e.get("t").and_then(Value::as_u64), e.get("v")) {
                    c.entries.insert(k, (t, v.clone()));
                }
            }
        }
        c
    }
}

/// Result of a cached read: fresh data, or old data shown because the phone is offline.
#[derive(Debug, Clone, PartialEq)]
pub struct Cached {
    pub data: Value,
    pub from_cache: bool,
}

/// GET with offline fallback: network answer is cached; `Offline`/`Timeout` serves the last copy.
///
/// # Errors
/// The network error when there is no cached copy, or any non-network error.
pub fn get_cached<T: Transport>(
    api: &ApiClient<T>,
    cache: &mut Cache,
    path: &str,
    now: u64,
) -> Result<Cached, AppError> {
    match api.get(path) {
        Ok(v) => {
            cache.put(path, now, v.clone());
            Ok(Cached {
                data: v,
                from_cache: false,
            })
        }
        Err(e @ (AppError::Offline | AppError::Timeout)) => cache
            .stale(path)
            .map(|v| Cached {
                data: v.clone(),
                from_cache: true,
            })
            .ok_or(e),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::mock::{resp, Mock};
    use serde_json::json;

    #[test]
    fn secrets_roundtrip() {
        let mut s = MemSecrets::default();
        s.set(&secret_key(1), "pw");
        assert_eq!(s.get("site.1.app_password").as_deref(), Some("pw"));
        s.remove(&secret_key(1));
        assert!(s.get(&secret_key(1)).is_none());
    }
    #[test]
    fn cache_freshness_and_json() {
        let mut c = Cache::new();
        c.put("a", 100, json!([1]));
        assert!(c.fresh("a", 150, 60).is_some());
        assert!(c.fresh("a", 200, 60).is_none());
        assert!(c.stale("a").is_some());
        let back = Cache::from_json(&c.to_json());
        assert_eq!(back.stale("a"), Some(&json!([1])));
        assert!(Cache::from_json("garbage").stale("a").is_none());
    }
    #[test]
    fn offline_serves_last_copy() {
        let m = Mock::new(vec![
            resp(200, &[], r#"{"n":1}"#),
            Err(AppError::Offline),
            resp(401, &[], "{}"),
        ]);
        let api = ApiClient::new(&m, "https://s", "u", "p");
        let mut cache = Cache::new();
        let a = get_cached(&api, &mut cache, "/x", 1).unwrap();
        assert!(!a.from_cache);
        let b = get_cached(&api, &mut cache, "/x", 2).unwrap();
        assert!(b.from_cache);
        assert_eq!(b.data["n"], 1);
        assert_eq!(
            get_cached(&api, &mut cache, "/x", 3).unwrap_err(),
            AppError::Revoked
        );
        let m2 = Mock::new(vec![Err(AppError::Timeout)]);
        let api2 = ApiClient::new(&m2, "https://s", "u", "p");
        assert_eq!(
            get_cached(&api2, &mut Cache::new(), "/y", 1).unwrap_err(),
            AppError::Timeout
        );
    }
}
