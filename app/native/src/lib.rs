//! Native implementations of the core traits. Used by the Tauri shell (commands) and tested on the host.

pub mod bridge;
pub mod download;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use wpyar_core::error::AppError;
use wpyar_core::http::{Method, Request, Response, Transport};
use wpyar_core::store::{Cache, SecretStore};

/// A binary answer (`HttpTransport::get_bytes`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawResponse {
    pub status: u16,
    pub mime: String,
    pub body: Vec<u8>,
}

/// Real HTTP transport (blocking, 20 s timeout, max 3 redirects).
pub struct HttpTransport {
    agent: ureq::Agent,
}

impl Default for HttpTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpTransport {
    #[must_use]
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(20))
            .timeout_connect(Duration::from_secs(8))
            .redirects(3)
            .build();
        Self { agent }
    }
}

impl HttpTransport {
    /// POST raw bytes (used for multipart uploads). Longer timeout than normal calls.
    ///
    /// # Errors
    /// `Offline`/`Timeout` when no answer arrives.
    pub fn post_bytes(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<Response, AppError> {
        let mut r = self.agent.post(url).timeout(Duration::from_secs(120));
        for (k, v) in headers {
            r = r.set(k, v);
        }
        Self::finish(r.send_bytes(body))
    }
    /// GET raw bytes (chat attachments). Status, `Content-Type` and the body, at most `max` bytes
    /// (more = `Unknown`, so a hostile or broken server cannot fill the phone's memory).
    ///
    /// # Errors
    /// `Offline`/`Timeout` when no answer arrives.
    pub fn get_bytes(
        &self,
        url: &str,
        headers: &[(String, String)],
        max: usize,
    ) -> Result<RawResponse, AppError> {
        use std::io::Read;
        let mut r = self.agent.get(url).timeout(Duration::from_secs(60));
        for (k, v) in headers {
            r = r.set(k, v);
        }
        let resp = match r.call() {
            Ok(resp) | Err(ureq::Error::Status(_, resp)) => resp,
            Err(ureq::Error::Transport(t)) => {
                netlog(&t.to_string());
                let msg = t.to_string().to_lowercase();
                return Err(if msg.contains("timed out") || msg.contains("timeout") {
                    AppError::Timeout
                } else {
                    AppError::Offline
                });
            }
        };
        let status = resp.status();
        let mime = resp.content_type().to_owned();
        let mut body = Vec::new();
        resp.into_reader()
            .take(max as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|_| AppError::Offline)?;
        if body.len() > max {
            return Err(AppError::Unknown);
        }
        Ok(RawResponse { status, mime, body })
    }
    fn finish(result: Result<ureq::Response, ureq::Error>) -> Result<Response, AppError> {
        let resp = match result {
            Ok(resp) | Err(ureq::Error::Status(_, resp)) => resp,
            Err(ureq::Error::Transport(t)) => {
                netlog(&t.to_string());
                let msg = t.to_string().to_lowercase();
                return Err(if msg.contains("timed out") || msg.contains("timeout") {
                    AppError::Timeout
                } else {
                    AppError::Offline
                });
            }
        };
        let status = resp.status();
        let headers = resp
            .headers_names()
            .into_iter()
            .filter_map(|n| resp.header(&n).map(|v| (n.clone(), v.to_owned())))
            .collect();
        let body = resp.into_string().map_err(|_| AppError::Offline)?;
        Ok(Response {
            status,
            headers,
            body,
        })
    }
}
static SLOTS: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
static SLOT_CV: std::sync::Condvar = std::sync::Condvar::new();
const MAX_SLOTS: usize = 2;

struct Slot;
impl Slot {
    fn take() -> Self {
        let mut n = SLOTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *n >= MAX_SLOTS {
            n = SLOT_CV
                .wait(n)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        *n += 1;
        Slot
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        let mut n = SLOTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *n -= 1;
        SLOT_CV.notify_one();
    }
}

impl Transport for HttpTransport {
    fn send(&self, req: &Request) -> Result<Response, AppError> {
        let method = match req.method {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Delete => "DELETE",
        };
        // Through a VPN/proxy a fresh TLS handshake sometimes stalls or is reset (os error 11 / 103) while the
        // next attempt works. GETs are idempotent, so retry them on transport errors before giving up.
        let attempts: u64 = if matches!(req.method, Method::Get) {
            4
        } else {
            1
        };
        // Cap parallel handshakes: six simultaneous TLS handshakes over a slow VPN tunnel stall each other.
        let _slot = Slot::take();
        let mut result = None;
        for n in 0..attempts {
            let mut r = self.agent.request(method, &req.url);
            if matches!(req.method, Method::Get) {
                r = r.timeout(Duration::from_secs(14));
            }
            for (k, v) in &req.headers {
                r = r.set(k, v);
            }
            let out = match &req.body {
                Some(b) => r.send_string(b),
                None => r.call(),
            };
            let failed = matches!(out, Err(ureq::Error::Transport(_)));
            if failed && n + 1 < attempts {
                if let Err(ureq::Error::Transport(t)) = &out {
                    netlog(&format!("retry {}: {t}", n + 1));
                }
                std::thread::sleep(Duration::from_millis(500 * (n + 1)));
                continue;
            }
            result = Some(out);
            break;
        }
        let Some(result) = result else {
            return Err(AppError::Offline);
        };
        let resp = match result {
            Ok(resp) | Err(ureq::Error::Status(_, resp)) => resp,
            Err(ureq::Error::Transport(t)) => {
                netlog(&t.to_string());
                let msg = t.to_string().to_lowercase();
                return Err(if msg.contains("timed out") || msg.contains("timeout") {
                    AppError::Timeout
                } else {
                    AppError::Offline
                });
            }
        };
        let status = resp.status();
        let headers = resp
            .headers_names()
            .into_iter()
            .filter_map(|n| resp.header(&n).map(|v| (n.clone(), v.to_owned())))
            .collect();
        let body = resp.into_string().map_err(|_| AppError::Offline)?;
        Ok(Response {
            status,
            headers,
            body,
        })
    }
}

/// Secrets kept in one file inside the app's private data dir (0600 on unix).
/// On Android/iOS the dir is app-private sandbox storage; hardware keystore wrapping is a later hardening step.
pub struct FileSecrets {
    path: PathBuf,
    map: BTreeMap<String, String>,
    key: [u8; 32],
}

/// Wraps the per-install key with a hardware-backed key (Android Keystore / iOS Keychain) so the key file
/// alone is useless. The Tauri shell supplies the platform implementation; hosts use [`NoWrap`].
pub trait KeyWrap {
    fn wrap(&self, key: &[u8; 32]) -> Option<Vec<u8>>;
    fn unwrap(&self, blob: &[u8]) -> Option<[u8; 32]>;
}

/// Identity wrapper: key file holds the raw key (0600). Default on desktop/tests.
pub struct NoWrap;

impl KeyWrap for NoWrap {
    fn wrap(&self, _key: &[u8; 32]) -> Option<Vec<u8>> {
        None
    }
    fn unwrap(&self, _blob: &[u8]) -> Option<[u8; 32]> {
        None
    }
}

impl FileSecrets {
    #[must_use]
    pub fn open(path: PathBuf) -> Self {
        Self::open_with(path, &NoWrap)
    }

    #[must_use]
    pub fn open_with(path: PathBuf, wrap: &dyn KeyWrap) -> Self {
        let key = load_key(&path.with_extension("key"), wrap);
        let map = fs::read(&path)
            .ok()
            .and_then(|b| decrypt(&key, &b))
            .and_then(|b| serde_json::from_slice(&b).ok())
            .or_else(|| {
                // legacy plaintext file (pre 7i): read once, re-encrypted on next save
                fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
            })
            .unwrap_or_default();
        let me = Self { path, map, key };
        if !me.map.is_empty() {
            me.save();
        }
        me
    }

    fn save(&self) {
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let tmp = self.path.with_extension("tmp");
        let key = self.key;
        let plain = serde_json::to_vec(&self.map).unwrap_or_default();
        if fs::write(&tmp, encrypt(&key, &plain)).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
            }
            let _ = fs::rename(&tmp, &self.path);
        }
    }
}

const MAGIC: &[u8; 4] = b"WPS1";

/// Per-install 256-bit key in its own 0600 file. With a [`KeyWrap`] the file holds the wrapped blob; a legacy raw
/// 32-byte key is re-written wrapped on first open. If unwrapping fails (Keystore reset) a fresh key is made and the old secrets are lost, so the app asks the user to log in again.
fn load_key(path: &std::path::Path, wrap: &dyn KeyWrap) -> [u8; 32] {
    if let Ok(b) = fs::read(path) {
        if let Ok(k) = <[u8; 32]>::try_from(b.as_slice()) {
            if let Some(w) = wrap.wrap(&k) {
                write_private(path, &w);
            }
            return k;
        }
        if let Some(k) = wrap.unwrap(&b) {
            return k;
        }
    }
    let mut k = [0u8; 32];
    getrandom::getrandom(&mut k).expect("system RNG unavailable");
    let blob = wrap.wrap(&k).unwrap_or_else(|| k.to_vec());
    write_private(path, &blob);
    k
}

fn write_private(path: &std::path::Path, data: &[u8]) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if fs::write(path, data).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }
    }
}

fn encrypt(key: &[u8; 32], plain: &[u8]) -> Vec<u8> {
    use chacha20poly1305::aead::{Aead, KeyInit};
    use chacha20poly1305::{ChaCha20Poly1305, Nonce};
    let mut nonce = [0u8; 12];
    getrandom::getrandom(&mut nonce).expect("system RNG unavailable");
    let ct = ChaCha20Poly1305::new(key.into())
        .encrypt(Nonce::from_slice(&nonce), plain)
        .unwrap_or_default();
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    out
}

fn decrypt(key: &[u8; 32], data: &[u8]) -> Option<Vec<u8>> {
    use chacha20poly1305::aead::{Aead, KeyInit};
    use chacha20poly1305::{ChaCha20Poly1305, Nonce};
    if data.len() < 16 || &data[..4] != MAGIC {
        return None;
    }
    ChaCha20Poly1305::new(key.into())
        .decrypt(Nonce::from_slice(&data[4..16]), &data[16..])
        .ok()
}

impl SecretStore for FileSecrets {
    fn get(&self, key: &str) -> Option<String> {
        self.map.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: &str) {
        self.map.insert(key.to_owned(), value.to_owned());
        self.save();
    }
    fn remove(&mut self, key: &str) {
        self.map.remove(key);
        self.save();
    }
}

fn cache_key(path: &std::path::Path) -> [u8; 32] {
    load_key(&path.with_extension("key"), &NoWrap)
}
/// Load the offline cache from disk (empty cache if missing or damaged). The file is encrypted with a
/// per-install key; a legacy plaintext cache is still read and is re-encrypted on the next save.
#[must_use]
pub fn load_cache(path: &std::path::Path) -> Cache {
    let Ok(raw) = fs::read(path) else {
        return Cache::new();
    };
    if raw.starts_with(MAGIC) {
        return decrypt(&cache_key(path), &raw)
            .and_then(|p| String::from_utf8(p).ok())
            .map_or_else(Cache::new, |s| Cache::from_json(&s));
    }
    String::from_utf8(raw).map_or_else(|_| Cache::new(), |s| Cache::from_json(&s))
}
/// Save the offline cache atomically, encrypted.
///
/// # Errors
/// `AppError::Unknown` when the file cannot be written.
pub fn save_cache(path: &std::path::Path, cache: &Cache) -> Result<(), AppError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|_| AppError::Unknown)?;
    }
    let tmp = path.with_extension("tmp");
    let blob = encrypt(&cache_key(path), cache.to_json().as_bytes());
    fs::write(&tmp, blob).map_err(|_| AppError::Unknown)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path).map_err(|_| AppError::Unknown)
}
/// Write one line to logcat (tag "wpyar", priority error).
#[cfg(target_os = "android")]
fn logcat(line: &str) {
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(
            prio: i32,
            tag: *const std::ffi::c_char,
            text: *const std::ffi::c_char,
        ) -> i32;
    }
    if let Ok(m) = std::ffi::CString::new(line.replace('\0', " ")) {
        // SAFETY: both pointers are valid NUL-terminated strings for the call.
        unsafe { __android_log_write(6, c"wpyar".as_ptr(), m.as_ptr()) };
    }
}
#[cfg(not(target_os = "android"))]
fn logcat(_line: &str) {}

/// Write a network failure to logcat (tag "wpyar") so field problems can be diagnosed.
fn netlog(msg: &str) {
    logcat(&format!("net: {msg}"));
}

/// A UI panic or uncaught JS error, sent by the WebView, to logcat as `panic: ...` (the WebView
/// console is not forwarded in release builds). Capped so one bad loop cannot flood the log.
pub fn panic_log(msg: &str) {
    let m: String = msg.chars().take(3500).collect();
    logcat(&format!("panic: {m}"));
}

#[cfg(test)]
mod bytes_tests {
    use super::*;
    use std::io::{Read, Write};

    /// One-shot local server: answers the first request with `status`, a type and `body`.
    fn serve(status: &str, mime: &str, body: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/f", l.local_addr().unwrap());
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0_u8; 2048];
            let n = s.read(&mut buf).unwrap();
            s.write_all(head.as_bytes()).unwrap();
            s.write_all(&body).unwrap();
            String::from_utf8_lossy(&buf[..n]).to_string()
        });
        (url, h)
    }

    #[test]
    fn get_bytes_returns_binary_with_type_and_sends_auth() {
        let data: Vec<u8> = (0..=255u8).cycle().take(5000).collect();
        let (url, h) = serve("200 OK", "image/png", data.clone());
        let hdr = vec![("Authorization".to_owned(), "Bearer t".to_owned())];
        let r = HttpTransport::new().get_bytes(&url, &hdr, 1 << 20).unwrap();
        assert_eq!((r.status, r.mime.as_str()), (200, "image/png"));
        assert_eq!(r.body, data);
        assert!(h
            .join()
            .unwrap()
            .to_lowercase()
            .contains("authorization: bearer t"));
    }

    #[test]
    fn get_bytes_error_status_and_size_cap() {
        let (url, h) = serve(
            "403 Forbidden",
            "application/json",
            br#"{"message":"no"}"#.to_vec(),
        );
        let r = HttpTransport::new().get_bytes(&url, &[], 1 << 20).unwrap();
        assert_eq!(r.status, 403);
        assert_eq!(r.body, br#"{"message":"no"}"#);
        let _ = h.join();
        let (url, h) = serve("200 OK", "application/zip", vec![7; 3000]);
        assert_eq!(
            HttpTransport::new().get_bytes(&url, &[], 1000),
            Err(AppError::Unknown)
        );
        let _ = h.join();
    }
}
#[cfg(test)]
mod keywrap_tests {
    use super::*;

    struct Xor;
    impl KeyWrap for Xor {
        fn wrap(&self, k: &[u8; 32]) -> Option<Vec<u8>> {
            let mut v: Vec<u8> = k.iter().map(|b| b ^ 0x5a).collect();
            v.extend_from_slice(b"KS");
            Some(v)
        }
        fn unwrap(&self, b: &[u8]) -> Option<[u8; 32]> {
            let body = b.strip_suffix(b"KS")?;
            let v: Vec<u8> = body.iter().map(|x| x ^ 0x5a).collect();
            <[u8; 32]>::try_from(v.as_slice()).ok()
        }
    }

    #[test]
    fn wrapped_key_roundtrip_and_legacy_upgrade() {
        let dir = std::env::temp_dir().join(format!("wpyar-kw-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let p = dir.join("secrets.bin");
        // legacy: open without wrap -> raw key file
        let mut s = FileSecrets::open(p.clone());
        s.set("a", "1");
        let raw = fs::read(p.with_extension("key")).unwrap();
        assert_eq!(raw.len(), 32);
        // open with wrap: key file upgraded to wrapped blob, secrets still readable
        let s2 = FileSecrets::open_with(p.clone(), &Xor);
        assert_eq!(s2.get("a").as_deref(), Some("1"));
        let blob = fs::read(p.with_extension("key")).unwrap();
        assert_ne!(blob, raw);
        assert!(blob.ends_with(b"KS"));
        // reopen with wrap reads the wrapped key
        let s3 = FileSecrets::open_with(p.clone(), &Xor);
        assert_eq!(s3.get("a").as_deref(), Some("1"));
        // a broken wrapped blob (Keystore reset) -> fresh key, old secrets gone, no panic
        fs::write(p.with_extension("key"), b"garbage").unwrap();
        let s4 = FileSecrets::open_with(p, &Xor);
        assert_eq!(s4.get("a"), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
