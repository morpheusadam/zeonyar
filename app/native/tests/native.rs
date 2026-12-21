use serde_json::json;
use wpyar_core::connect::probe_style;
use wpyar_core::error::AppError;
use wpyar_core::http::{rest_url, ApiClient};
use wpyar_core::http::{Method, Request, Transport};
use wpyar_core::store::{Cache, SecretStore};
use wpyar_native::{load_cache, save_cache, FileSecrets, HttpTransport};

fn tmpdir(n: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("wpyar-native-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn secrets_persist_and_remove() {
    let p = tmpdir("sec").join("s.json");
    let mut s = FileSecrets::open(p.clone());
    s.set("a", "1");
    s.set("b", "2");
    s.remove("a");
    let s2 = FileSecrets::open(p);
    assert_eq!(s2.get("a"), None);
    assert_eq!(s2.get("b").as_deref(), Some("2"));
}

#[test]
fn cache_roundtrip_and_damaged_file() {
    let p = tmpdir("cache").join("c.json");
    let mut c = Cache::new();
    c.put("k", 10, json!({"x": 1}));
    save_cache(&p, &c).unwrap();
    assert_eq!(load_cache(&p).stale("k"), Some(&json!({"x": 1})));
    std::fs::write(&p, "not json").unwrap();
    assert!(load_cache(&p).stale("k").is_none());
}

#[test]
fn closed_port_is_offline() {
    let t = HttpTransport::new();
    let r = t.send(&Request {
        method: Method::Get,
        url: "http://127.0.0.1:9/wp-json/".into(),
        headers: vec![],
        body: None,
    });
    assert_eq!(r.unwrap_err(), AppError::Offline);
}

/// Needs the podman dev site (cd dev && podman compose up -d); skipped when it is down.
#[test]
fn dev_site_probe_and_auth_error() {
    let t = HttpTransport::new();
    let url = "http://localhost:8089";
    let up = t.send(&Request {
        method: Method::Get,
        url: format!("{url}/wp-json/"),
        headers: vec![],
        body: None,
    });
    if up.is_err() {
        eprintln!("SKIP dev site down");
        return;
    }
    let plain = probe_style(&t, url).unwrap();
    let bad = t
        .send(&Request {
            method: Method::Get,
            url: rest_url(url, plain, "/wp/v2/users/me"),
            headers: vec![("Authorization".into(), "Basic eDp5".into())],
            body: None,
        })
        .unwrap();
    assert_eq!(bad.status, 401);
}

#[test]
fn api_client_plain_permalinks_gets_auth_error() {
    let t = HttpTransport::new();
    let url = "http://localhost:8089";
    if t.send(&Request {
        method: Method::Get,
        url: url.into(),
        headers: vec![],
        body: None,
    })
    .is_err()
    {
        return;
    }
    let plain = probe_style(&t, url).unwrap();
    let c = ApiClient::new(t, url, "admin", "wrong").with_plain_permalinks(plain);
    assert_eq!(
        c.get("/wp/v2/users/me?context=edit").unwrap_err(),
        AppError::Revoked
    );
}

#[test]
fn secrets_encrypted_at_rest_and_legacy_migrates() {
    let d = std::env::temp_dir().join(format!("wpyar-enc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("secrets.json");
    let mut s = FileSecrets::open(p.clone());
    s.set("tok", "supersecretvalue");
    let raw = std::fs::read(&p).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains("supersecretvalue"));
    assert_eq!(
        FileSecrets::open(p.clone()).get("tok").as_deref(),
        Some("supersecretvalue")
    );
    let p2 = d.join("old.json");
    std::fs::write(&p2, r#"{"a":"plainold"}"#).unwrap();
    assert_eq!(
        FileSecrets::open(p2.clone()).get("a").as_deref(),
        Some("plainold")
    );
    assert!(!String::from_utf8_lossy(&std::fs::read(&p2).unwrap()).contains("plainold"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn cache_is_encrypted_at_rest_and_legacy_plaintext_still_loads() {
    let d = tmpdir("enc");
    let p = d.join("cache.json");
    let mut c = Cache::new();
    c.put("k", 1, json!({"secret": "needle"}));
    save_cache(&p, &c).unwrap();
    let raw = std::fs::read(&p).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains("needle"));
    assert_eq!(
        load_cache(&p).stale("k"),
        Some(&json!({"secret": "needle"}))
    );
    std::fs::write(&p, c.to_json()).unwrap();
    assert_eq!(
        load_cache(&p).stale("k"),
        Some(&json!({"secret": "needle"}))
    );
}
