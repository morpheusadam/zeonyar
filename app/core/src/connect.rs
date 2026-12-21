//! Direct login without the plugin: WordPress login once, then a core Application Password
//! for this device. The user password is never stored.

use crate::error::AppError;
use crate::http::{rest_url, url_decode, url_encode, Method, Request, Response, Transport};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectLogin {
    pub site: String,
    /// Optional custom login page (hidden-login plugins), default `/wp-login.php`.
    pub login_path: String,
    pub username: String,
    pub password: String,
    pub device_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    pub site: String,
    pub username: String,
    pub app_password: String,
    pub has_plugin: bool,
    /// Site needs `/?rest_route=` URLs (no pretty permalinks).
    pub plain_permalinks: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done(Credentials),
    /// 2FA/captcha/blocked login: open this core page in an in-app browser.
    NeedsBrowser(String),
}

/// Site address typed by a user: adds `https://`, rejects plain http (except local testing).
///
/// # Errors
/// `AppError::NotHttps` for http sites, `AppError::NotWordPress` for an empty address.
pub fn normalise_site(input: &str) -> Result<String, AppError> {
    let s = input.trim().trim_end_matches('/');
    if s.is_empty() || s.contains(' ') {
        return Err(AppError::NotWordPress);
    }
    let lower = s.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("http://") {
        let host = rest.split(['/', ':']).next().unwrap_or("");
        let local = host == "localhost" || host == "127.0.0.1" || host.ends_with(".test");
        return if local {
            Ok(s.to_owned())
        } else {
            Err(AppError::NotHttps)
        };
    }
    if lower.starts_with("https://") {
        Ok(s.to_owned())
    } else {
        Ok(format!("https://{s}"))
    }
}

fn req(method: Method, url: String, headers: &[(&str, &str)], body: Option<String>) -> Request {
    Request {
        method,
        url,
        headers: headers
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect(),
        body,
    }
}

/// Check the address is a WordPress site with the REST API on.
///
/// # Errors
/// `NotWordPress`, `RestOff` or a network error.
pub fn probe<T: Transport>(t: &T, site: &str) -> Result<(), AppError> {
    probe_style(t, site).map(|_| ())
}

/// Like `probe`, and says whether the site needs the `/?rest_route=` form (no pretty permalinks).
///
/// # Errors
/// Same as `probe`.
pub fn probe_style<T: Transport>(t: &T, site: &str) -> Result<bool, AppError> {
    match probe_at(t, &rest_url(site, false, "/")) {
        Err(AppError::NotWordPress) => probe_at(t, &rest_url(site, true, "/")).map(|()| true),
        other => other.map(|()| false),
    }
}

fn probe_at<T: Transport>(t: &T, url: &str) -> Result<(), AppError> {
    let r = t.send(&req(Method::Get, url.to_owned(), &[], None))?;
    match r.status {
        200 => match r.json() {
            Some(v) if v.get("namespaces").is_some() => Ok(()),
            _ => Err(AppError::NotWordPress),
        },
        401 | 403 => Err(AppError::RestOff),
        404 if r.error_code().as_deref() == Some("rest_no_route") => Err(AppError::RestOff),
        s if s >= 500 => Err(AppError::ServerBroken),
        _ => Err(AppError::NotWordPress),
    }
}

fn logged_in(r: &Response) -> bool {
    r.headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("set-cookie") && v.contains("wordpress_logged_in"))
}

fn blocked_by_challenge(r: &Response) -> bool {
    let b = r.body.to_ascii_lowercase();
    ["captcha", "two-factor", "authcode", "otp", "recaptcha"]
        .iter()
        .any(|w| b.contains(w))
}

/// URL of core's own consent page; the app catches the result with `callback_parse`.
#[must_use]
pub fn authorize_url(site: &str, device_name: &str, app_id: &str) -> String {
    format!(
        "{site}/wp-admin/authorize-application.php?app_name={}&app_id={}&success_url={}",
        url_encode(&format!("ZeonYar ({device_name})")),
        url_encode(app_id),
        url_encode("wpyar://connected"),
    )
}

/// Read `user_login` and `password` from the `wpyar://connected?...` callback.
///
/// # Errors
/// `BadQr`-style `Unknown` when the callback is incomplete or was rejected.
pub fn callback_parse(url: &str) -> Result<(String, String), AppError> {
    let q = url.split_once('?').map_or("", |x| x.1);
    let (mut user, mut pass) = (None, None);
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "user_login" => user = Some(url_decode(v)),
                "password" => pass = Some(url_decode(v)),
                _ => {}
            }
        }
    }
    match (user, pass) {
        (Some(u), Some(p)) if !u.is_empty() && !p.is_empty() => Ok((u, p)),
        _ => Err(AppError::NoPermission),
    }
}

/// Full direct-login flow (steps 1-6 of the plan).
///
/// # Errors
/// Plain-language `AppError` for every failure.
pub fn direct_login<T: Transport>(t: &T, d: &DirectLogin) -> Result<Outcome, AppError> {
    let site = normalise_site(&d.site)?;
    let plain = probe_style(t, &site)?;
    let path = if d.login_path.trim().is_empty() {
        "/wp-login.php"
    } else {
        d.login_path.trim()
    };
    let path = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    };
    let form = format!(
        "log={}&pwd={}&rememberme=forever&wp-submit=Log+In",
        url_encode(&d.username),
        url_encode(&d.password)
    );
    let login = t.send(&req(
        Method::Post,
        format!("{site}{path}"),
        &[("Content-Type", "application/x-www-form-urlencoded")],
        Some(form),
    ))?;
    if !logged_in(&login) {
        if blocked_by_challenge(&login) || login.status == 403 {
            return Ok(Outcome::NeedsBrowser(authorize_url(
                &site,
                &d.device_name,
                "9c6d3a52-5d1e-4c8a-9d0b-7f3a1b2c4d5e",
            )));
        }
        return Err(if login.status >= 500 {
            AppError::ServerBroken
        } else {
            AppError::BadLogin
        });
    }
    let nonce = t.send(&req(
        Method::Get,
        format!("{site}/wp-admin/admin-ajax.php?action=rest-nonce"),
        &[],
        None,
    ))?;
    if !nonce.ok() {
        return Err(crate::http::error_of(&nonce));
    }
    let created = t.send(&req(
        Method::Post,
        rest_url(&site, plain, "/wp/v2/users/me/application-passwords"),
        &[
            ("X-WP-Nonce", nonce.body.trim()),
            ("Content-Type", "application/json"),
        ],
        Some(json!({"name": format!("ZeonYar ({})", d.device_name)}).to_string()),
    ))?;
    if !created.ok() {
        return Err(match created.error_code().as_deref() {
            Some("application_passwords_disabled" | "application_passwords_disabled_for_user") => {
                AppError::RestOff
            }
            _ => crate::http::error_of(&created),
        });
    }
    let app_password = created
        .json()
        .as_ref()
        .and_then(|v: &Value| v.get("password"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or(AppError::Unknown)?;
    let auth = crate::http::basic_auth(&d.username, &app_password);
    let health = t.send(&req(
        Method::Get,
        rest_url(&site, plain, "/wpyar/v1/health"),
        &[("Authorization", &auth)],
        None,
    ));
    let has_plugin = matches!(health, Ok(ref r) if r.ok());
    Ok(Outcome::Done(Credentials {
        site,
        username: d.username.clone(),
        app_password,
        has_plugin,
        plain_permalinks: plain,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::mock::{resp, Mock};

    fn login() -> DirectLogin {
        DirectLogin {
            site: "shop.test".into(),
            login_path: String::new(),
            username: "bob".into(),
            password: "p&w d".into(),
            device_name: "Pixel".into(),
        }
    }
    const COOKIE: &[(&str, &str)] = &[("Set-Cookie", "wordpress_logged_in_x=1; path=/")];

    #[test]
    fn site_normalising() {
        assert_eq!(normalise_site(" shop.test/ ").unwrap(), "https://shop.test");
        assert_eq!(normalise_site("HTTPS://a.b").unwrap(), "HTTPS://a.b");
        assert_eq!(
            normalise_site("http://a.com").unwrap_err(),
            AppError::NotHttps
        );
        assert!(normalise_site("http://localhost:8089").is_ok());
        assert_eq!(normalise_site("  ").unwrap_err(), AppError::NotWordPress);
    }
    #[test]
    fn probe_cases() {
        let ok = r#"{"namespaces":["wp/v2"]}"#;
        let m = Mock::new(vec![
            resp(200, &[], ok),
            // pretty URL gives HTML, plain form works
            resp(200, &[], "<html>"),
            resp(200, &[], ok),
            // both HTML
            resp(200, &[], "<html>"),
            resp(200, &[], "<html>"),
            resp(403, &[], "{}"),
            // 404 without rest_no_route: tries plain, still not WordPress
            resp(404, &[], "<html>"),
            resp(404, &[], "<html>"),
            resp(502, &[], ""),
        ]);
        assert_eq!(probe_style(&&m, "https://s"), Ok(false));
        assert_eq!(probe_style(&&m, "https://s"), Ok(true));
        assert_eq!(probe(&&m, "https://s").unwrap_err(), AppError::NotWordPress);
        assert_eq!(probe(&&m, "https://s").unwrap_err(), AppError::RestOff);
        assert_eq!(probe(&&m, "https://s").unwrap_err(), AppError::NotWordPress);
        assert_eq!(probe(&&m, "https://s").unwrap_err(), AppError::ServerBroken);
    }
    #[test]
    fn happy_path_with_plugin() {
        let m = Mock::new(vec![
            resp(200, &[], r#"{"namespaces":["wp/v2"]}"#),
            resp(302, COOKIE, ""),
            resp(200, &[], "abc123\n"),
            resp(201, &[], r#"{"password":"AAAA BBBB"}"#),
            resp(200, &[], "{}"),
        ]);
        let Outcome::Done(c) = direct_login(&&m, &login()).unwrap() else {
            panic!("expected Done");
        };
        assert_eq!(c.site, "https://shop.test");
        assert_eq!(c.app_password, "AAAA BBBB");
        assert!(c.has_plugin);
        let seen = m.seen.borrow();
        assert_eq!(seen[1].url, "https://shop.test/wp-login.php");
        assert!(seen[1].body.as_ref().unwrap().contains("pwd=p%26w%20d"));
        assert!(seen[3]
            .headers
            .iter()
            .any(|(k, v)| k == "X-WP-Nonce" && v == "abc123"));
    }
    #[test]
    fn custom_login_path_and_no_plugin() {
        let m = Mock::new(vec![
            resp(200, &[], r#"{"namespaces":[]}"#),
            resp(302, COOKIE, ""),
            resp(200, &[], "n"),
            resp(201, &[], r#"{"password":"x"}"#),
            resp(404, &[], "{}"),
        ]);
        let mut d = login();
        d.login_path = "secret-door".into();
        let Outcome::Done(c) = direct_login(&&m, &d).unwrap() else {
            panic!("expected Done");
        };
        assert!(!c.has_plugin);
        assert_eq!(m.seen.borrow()[1].url, "https://shop.test/secret-door");
    }
    #[test]
    fn failures_are_plain() {
        let ok = || resp(200, &[], r#"{"namespaces":[]}"#);
        let m = Mock::new(vec![ok(), resp(200, &[], "<form>wrong password</form>")]);
        assert_eq!(direct_login(&&m, &login()).unwrap_err(), AppError::BadLogin);
        let m = Mock::new(vec![
            ok(),
            resp(302, COOKIE, ""),
            resp(200, &[], "n"),
            resp(501, &[], r#"{"code":"application_passwords_disabled"}"#),
        ]);
        assert_eq!(direct_login(&&m, &login()).unwrap_err(), AppError::RestOff);
        let m = Mock::new(vec![ok(), Err(AppError::Offline)]);
        assert_eq!(direct_login(&&m, &login()).unwrap_err(), AppError::Offline);
    }
    #[test]
    fn captcha_falls_back_to_browser() {
        let m = Mock::new(vec![
            resp(200, &[], r#"{"namespaces":[]}"#),
            resp(200, &[], "<div class=g-recaptcha>"),
        ]);
        match direct_login(&&m, &login()).unwrap() {
            Outcome::NeedsBrowser(u) => {
                assert!(u.starts_with(
                    "https://shop.test/wp-admin/authorize-application.php?app_name=ZeonYar"
                ));
                assert!(u.contains("success_url=wpyar%3A%2F%2Fconnected"));
            }
            Outcome::Done(_) => panic!("expected NeedsBrowser"),
        }
    }
    #[test]
    fn callback() {
        assert_eq!(
            callback_parse("wpyar://connected?site_url=x&user_login=bob%40a.com&password=ab+cd")
                .unwrap(),
            ("bob@a.com".to_owned(), "ab cd".to_owned())
        );
        assert!(callback_parse("wpyar://connected?success=false").is_err());
    }
}
