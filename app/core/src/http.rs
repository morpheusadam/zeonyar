//! Transport-agnostic HTTP layer. The Tauri shell implements `Transport`; tests use a mock.

use crate::error::AppError;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Response {
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
    #[must_use]
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    /// Parsed JSON body, if it is JSON.
    #[must_use]
    pub fn json(&self) -> Option<Value> {
        serde_json::from_str(&self.body).ok()
    }
    /// Human-readable `message` of a JSON error body (WordPress `WP_Error`), when there is one.
    #[must_use]
    pub fn error_message(&self) -> Option<String> {
        let v = self.json()?;
        let m = v.get("message")?.as_str()?.trim();
        (!m.is_empty()).then(|| m.chars().take(300).collect())
    }
    /// Plugin/WordPress error code from a JSON error body.
    #[must_use]
    pub fn error_code(&self) -> Option<String> {
        self.json()?.get("code")?.as_str().map(str::to_owned)
    }
}

/// Network failure (no HTTP answer) is `Err(Offline | Timeout)`.
pub trait Transport {
    /// # Errors
    /// `AppError::Offline` or `AppError::Timeout` when no answer arrives.
    fn send(&self, req: &Request) -> Result<Response, AppError>;
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[must_use]
pub fn base64(data: &[u8]) -> String {
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Decode standard base64 (padding optional, whitespace ignored). `None` on any other byte.
#[must_use]
pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for ch in s.bytes() {
        let v = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xff).unwrap_or(0));
        }
    }
    Some(out)
}

/// Build a `multipart/form-data` body with one file field. Returns (content-type header, body).
/// The filename is reduced to safe characters so it can never break out of the header.
#[must_use]
pub fn multipart_file(field: &str, filename: &str, mime: &str, data: &[u8]) -> (String, Vec<u8>) {
    multipart_form(field, filename, mime, data, &[])
}

/// Like `multipart_file`, plus plain text fields (e.g. a caption) sent before the file.
/// Field names are reduced to safe characters; values are sent as given (UTF-8).
#[must_use]
pub fn multipart_form(
    field: &str,
    filename: &str,
    mime: &str,
    data: &[u8],
    texts: &[(&str, &str)],
) -> (String, Vec<u8>) {
    let boundary = format!(
        "wpyar{:016x}",
        data.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        })
    );
    let safe: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mime: String = mime
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '+' | '-'))
        .collect();
    let mut body = Vec::new();
    for (name, value) in texts {
        let name: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            .collect();
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{safe}\"\r\nContent-Type: {mime}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

#[must_use]
pub fn basic_auth(user: &str, password: &str) -> String {
    format!("Basic {}", base64(format!("{user}:{password}").as_bytes()))
}

/// Percent-encode for form bodies and query strings.
#[must_use]
pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[must_use]
pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Map a non-2xx answer to a plain-language error.
#[must_use]
pub fn error_of(resp: &Response) -> AppError {
    AppError::from_http(resp.status, resp.error_code().as_deref())
}

/// Like `error_of`, knowing the requested URL: a 404 on `wpyar/v1` = plugin missing.
#[must_use]
pub fn error_at(resp: &Response, url: &str) -> AppError {
    AppError::from_http_at(resp.status, resp.error_code().as_deref(), url)
}

/// Full REST URL. `plain` = site without pretty permalinks: `/?rest_route=/wp/v2/x&a=b`.
#[must_use]
pub fn rest_url(site: &str, plain: bool, path: &str) -> String {
    let site = site.trim_end_matches('/');
    if plain {
        let (route, query) = path.split_once('?').map_or((path, ""), |(a, b)| (a, b));
        let amp = if query.is_empty() { "" } else { "&" };
        format!("{site}/?rest_route={route}{amp}{query}")
    } else {
        format!("{site}/wp-json{path}")
    }
}

/// Authenticated client for one site (core REST and `wpyar/v1`).
pub struct ApiClient<T: Transport> {
    transport: T,
    site: String,
    user: String,
    app_password: String,
    plain: bool,
}

impl<T: Transport> ApiClient<T> {
    pub fn new(transport: T, site: &str, user: &str, app_password: &str) -> Self {
        Self {
            transport,
            site: site.trim_end_matches('/').to_owned(),
            user: user.to_owned(),
            app_password: app_password.to_owned(),
            plain: false,
        }
    }

    /// Site without pretty permalinks (`/?rest_route=` style).
    #[must_use]
    pub fn with_plain_permalinks(mut self, plain: bool) -> Self {
        self.plain = plain;
        self
    }

    fn request(&self, method: Method, path: &str, body: Option<String>) -> Request {
        let mut headers = vec![
            (
                "Authorization".to_owned(),
                basic_auth(&self.user, &self.app_password),
            ),
            ("Accept".to_owned(), "application/json".to_owned()),
        ];
        if body.is_some() {
            headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
        }
        Request {
            method,
            url: rest_url(&self.site, self.plain, path),
            headers,
            body,
        }
    }

    /// GET a REST path such as `/wp/v2/posts?per_page=10`.
    ///
    /// # Errors
    /// Plain-language `AppError` for network failures and non-2xx answers.
    pub fn get(&self, path: &str) -> Result<Value, AppError> {
        self.call(&self.request(Method::Get, path, None))
    }

    /// POST a JSON body to a REST path.
    ///
    /// # Errors
    /// Plain-language `AppError` for network failures and non-2xx answers.
    pub fn post(&self, path: &str, body: &Value) -> Result<Value, AppError> {
        self.call(&self.request(Method::Post, path, Some(body.to_string())))
    }

    /// PUT a JSON body to a REST path.
    ///
    /// # Errors
    /// Plain-language `AppError` for network failures and non-2xx answers.
    pub fn put(&self, path: &str, body: &Value) -> Result<Value, AppError> {
        self.call(&self.request(Method::Put, path, Some(body.to_string())))
    }

    fn call(&self, req: &Request) -> Result<Value, AppError> {
        let resp = self.transport.send(req)?;
        if !resp.ok() {
            return Err(error_at(&resp, &req.url));
        }
        resp.json().ok_or(AppError::Unknown)
    }
}

#[cfg(test)]
pub(crate) mod mock {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    /// Replays queued answers and records requests.
    pub struct Mock {
        pub answers: RefCell<VecDeque<Result<Response, AppError>>>,
        pub seen: RefCell<Vec<Request>>,
    }
    impl Mock {
        pub fn new(a: Vec<Result<Response, AppError>>) -> Self {
            Self {
                answers: RefCell::new(a.into()),
                seen: RefCell::new(vec![]),
            }
        }
    }
    impl Transport for &Mock {
        fn send(&self, req: &Request) -> Result<Response, AppError> {
            self.seen.borrow_mut().push(req.clone());
            self.answers
                .borrow_mut()
                .pop_front()
                .unwrap_or(Err(AppError::Offline))
        }
    }
    pub fn resp(status: u16, headers: &[(&str, &str)], body: &str) -> Result<Response, AppError> {
        Ok(Response {
            status,
            headers: headers
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect(),
            body: body.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::mock::{resp, Mock};
    use super::*;

    #[test]
    fn rest_url_forms() {
        assert_eq!(
            rest_url("https://s/", false, "/wp/v2/x?a=1"),
            "https://s/wp-json/wp/v2/x?a=1"
        );
        assert_eq!(
            rest_url("https://s", true, "/wp/v2/x?a=1"),
            "https://s/?rest_route=/wp/v2/x&a=1"
        );
        assert_eq!(rest_url("https://s", true, "/"), "https://s/?rest_route=/");
    }
    #[test]
    fn base64_known_values() {
        assert_eq!(base64(b"a"), "YQ==");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"abc"), "YWJj");
        assert_eq!(basic_auth("u", "p"), "Basic dTpw");
    }
    #[test]
    fn base64_roundtrip_and_multipart() {
        let raw: Vec<u8> = (0..=255u8).collect();
        assert_eq!(base64_decode(&base64(&raw)).unwrap(), raw);
        assert_eq!(base64_decode("YQ").unwrap(), b"a");
        assert!(base64_decode("a$b").is_none());
        let (ct, body) = multipart_file("file", "my pic\".jpg", "image/jpeg", b"XYZ");
        assert!(ct.starts_with("multipart/form-data; boundary=wpyar"));
        let b = String::from_utf8(body).unwrap();
        assert!(b.contains("name=\"file\"; filename=\"my_pic_.jpg\""));
        assert!(b.contains("Content-Type: image/jpeg\r\n\r\nXYZ\r\n--"));
        assert!(b.ends_with("--\r\n"));
    }
    #[test]
    fn error_message_from_wp_error() {
        let r = |b: &str| Response {
            status: 400,
            headers: vec![],
            body: b.to_owned(),
        };
        assert_eq!(
            r(r#"{"code":"x","message":"  File type not allowed "}"#)
                .error_message()
                .as_deref(),
            Some("File type not allowed")
        );
        assert_eq!(r(r#"{"message":""}"#).error_message(), None);
        assert_eq!(r("<html>oops</html>").error_message(), None);
        assert_eq!(r(r#"{"message":5}"#).error_message(), None);
        let long = format!(r#"{{"message":"{}"}}"#, "a".repeat(500));
        assert_eq!(r(&long).error_message().unwrap().len(), 300);
    }
    #[test]
    fn multipart_form_adds_text_fields_before_the_file() {
        let (ct, body) = multipart_form(
            "file",
            "a.pdf",
            "application/pdf",
            b"PDF",
            &[("bo\"dy", "سلام")],
        );
        let b = String::from_utf8(body).unwrap();
        let bound = ct.split("boundary=").nth(1).unwrap();
        assert!(b.starts_with(&format!(
            "--{bound}\r\nContent-Disposition: form-data; name=\"body\"\r\n\r\nسلام\r\n--{bound}"
        )));
        assert!(b.contains("name=\"file\"; filename=\"a.pdf\""));
        assert!(b.contains("PDF\r\n--"));
        // no text fields: identical to multipart_file
        assert_eq!(
            multipart_form("file", "a.pdf", "application/pdf", b"PDF", &[]),
            multipart_file("file", "a.pdf", "application/pdf", b"PDF")
        );
    }
    #[test]
    fn url_roundtrip() {
        let s = "a b&c=d/é%";
        assert_eq!(url_decode(&url_encode(s)), s);
        assert_eq!(url_encode("a b"), "a%20b");
        assert_eq!(url_decode("a+b%2"), "a b%2");
    }
    #[test]
    fn get_ok_sends_auth_and_parses() {
        let m = Mock::new(vec![resp(200, &[], r#"{"x":1}"#)]);
        let c = ApiClient::new(&m, "https://s.test/", "bob", "pw");
        assert_eq!(c.get("/wp/v2/posts").unwrap()["x"], 1);
        let seen = m.seen.borrow();
        assert_eq!(seen[0].url, "https://s.test/wp-json/wp/v2/posts");
        assert!(seen[0]
            .headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v.starts_with("Basic ")));
    }
    #[test]
    fn errors_are_plain_language() {
        let m = Mock::new(vec![
            resp(401, &[], "{}"),
            resp(404, &[], "<html>"),
            resp(404, &[], "<html>"),
            resp(400, &[], r#"{"code":"wpyar_code_expired"}"#),
            resp(200, &[], "not json"),
            Err(AppError::Offline),
        ]);
        let c = ApiClient::new(&m, "https://s.test", "u", "p");
        assert_eq!(c.get("/a").unwrap_err(), AppError::Revoked);
        assert_eq!(c.get("/a").unwrap_err(), AppError::NotFound);
        assert_eq!(
            c.get("/wpyar/v1/dashboard").unwrap_err(),
            AppError::NoPlugin
        );
        assert_eq!(
            c.post("/a", &serde_json::json!({})).unwrap_err(),
            AppError::CodeExpired
        );
        assert_eq!(c.get("/a").unwrap_err(), AppError::Unknown);
        assert_eq!(c.get("/a").unwrap_err(), AppError::Offline);
    }
}
