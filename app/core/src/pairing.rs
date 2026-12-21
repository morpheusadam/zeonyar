//! Parse the QR payload `{"v":1,"site":"..","api":"..","code":".."}` and manual codes.
use crate::error::AppError;
use crate::http::{rest_url, Method, Request, Transport};

/// Result of scanning a pairing QR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    pub site: String,
    pub api: String,
    pub code: String,
}

fn field(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let rest = &json[json.find(&pat)? + pat.len()..];
    let rest = rest
        .trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
    None
}

/// Parse a scanned QR text.
///
/// # Errors
/// `AppError::BadQr` when the text is not a ZeonYar pairing payload.
pub fn parse_qr(text: &str) -> Result<Pairing, AppError> {
    let t = text.trim();
    if !t.starts_with('{') || !t.contains("\"v\"") {
        return Err(AppError::BadQr);
    }
    let (site, api, code) = (field(t, "site"), field(t, "api"), field(t, "code"));
    match (site, api, code) {
        (Some(site), Some(api), Some(code))
            if valid_url(&site) && valid_url(&api) && valid_code(&code) =>
        {
            Ok(Pairing { site, api, code })
        }
        _ => Err(AppError::BadQr),
    }
}

fn valid_url(u: &str) -> bool {
    u.starts_with("https://") || u.starts_with("http://")
}

/// A pairing code is 6-32 ASCII letters/digits (dashes and spaces ignored when typing).
#[must_use]
pub fn valid_code(c: &str) -> bool {
    (6..=32).contains(&c.len()) && c.chars().all(|x| x.is_ascii_alphanumeric())
}

/// Normalise a manually typed code (strip spaces/dashes, Persian digits to ASCII).
#[must_use]
pub fn normalise_code(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c {
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            c => c,
        })
        .collect()
}

/// Result of a successful pairing-code exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    pub site: String,
    pub token: String,
    pub site_name: String,
    pub plain_permalinks: bool,
}

/// Exchange a one-time pairing code for a device token (`POST wpyar/v1/pair`).
///
/// # Errors
/// `CodeExpired` (wrong/old code), `TooManyTries`, `NoPlugin`, or a network/site error.
pub fn exchange<T: Transport>(
    t: &T,
    site: &str,
    code: &str,
    device_name: &str,
) -> Result<Paired, AppError> {
    let site = crate::connect::normalise_site(site)?;
    let code = normalise_code(code);
    if !valid_code(&code) {
        return Err(AppError::BadQr);
    }
    let plain = crate::connect::probe_style(t, &site)?;
    let r = t.send(&Request {
        method: Method::Post,
        url: rest_url(&site, plain, "/wpyar/v1/pair"),
        headers: vec![("Content-Type".into(), "application/json".into())],
        body: Some(
            serde_json::json!({"code": code, "device_name": device_name, "platform": if cfg!(target_os = "ios") { "ios" } else { "android" }})
                .to_string(),
        ),
    })?;
    match r.status {
        200 => {
            let v = r.json().ok_or(AppError::Unknown)?;
            let token = v
                .get("token")
                .and_then(serde_json::Value::as_str)
                .ok_or(AppError::Unknown)?;
            let site_name = v
                .pointer("/site/name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            Ok(Paired {
                site,
                token: token.to_owned(),
                site_name: site_name.to_owned(),
                plain_permalinks: plain,
            })
        }
        403 => Err(AppError::CodeExpired),
        429 => Err(AppError::TooManyTries),
        404 => Err(AppError::NoPlugin),
        _ => Err(crate::http::error_of(&r)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OK: &str = r#"{"v":1,"site":"https://a.com/","api":"https://a.com/wp-json/wpyar/v1","code":"ABCD1234"}"#;
    #[test]
    fn parses_qr() {
        let p = parse_qr(OK).unwrap();
        assert_eq!(p.code, "ABCD1234");
        assert_eq!(p.api, "https://a.com/wp-json/wpyar/v1");
    }
    #[test]
    fn rejects_foreign_qr() {
        assert_eq!(parse_qr("https://example.com"), Err(AppError::BadQr));
        assert_eq!(
            parse_qr(r#"{"v":1,"site":"ftp://x","api":"https://x","code":"ABCD1234"}"#),
            Err(AppError::BadQr)
        );
    }
    #[test]
    fn normalises_manual_code() {
        assert_eq!(normalise_code(" ab-cd ۱۲۳۴ "), "abcd1234");
        assert!(valid_code("abcd1234"));
        assert!(!valid_code("ab"));
    }

    #[test]
    fn exchange_ok_and_errors() {
        use crate::http::mock::{resp, Mock};
        let probe = r#"{"namespaces":["wp/v2"]}"#;
        let ok = Mock::new(vec![
            resp(200, &[], probe),
            resp(200, &[], r#"{"token":"wpy_abc","site":{"name":"Shop"}}"#),
        ]);
        let p = exchange(&&ok, "shop.test", "ab-cd 1234", "Phone").unwrap();
        assert_eq!(
            (p.token.as_str(), p.site_name.as_str()),
            ("wpy_abc", "Shop")
        );
        assert!(ok.seen.borrow()[1]
            .body
            .as_ref()
            .unwrap()
            .contains("abcd1234"));
        let bad = Mock::new(vec![resp(200, &[], probe), resp(403, &[], "{}")]);
        assert_eq!(
            exchange(&&bad, "shop.test", "abcd1234", "P"),
            Err(AppError::CodeExpired)
        );
        let rate = Mock::new(vec![resp(200, &[], probe), resp(429, &[], "{}")]);
        assert_eq!(
            exchange(&&rate, "shop.test", "abcd1234", "P"),
            Err(AppError::TooManyTries)
        );
        assert_eq!(
            exchange(&&Mock::new(vec![]), "shop.test", "xx", "P"),
            Err(AppError::BadQr)
        );
    }
}
