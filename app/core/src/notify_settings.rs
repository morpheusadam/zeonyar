//! Site-side notification settings (`wpyar/v1/notifications/settings`, plugin 0.2.0+): parse the
//! GET answer and build the PUT bodies for the expiry dates and the custom reminders. Pure logic,
//! host-testable. An old plugin has no endpoint, so the caller hides the section on any error.
use serde_json::{json, Value};

pub const PATH: &str = "/wpyar/v1/notifications/settings";
pub const DETECT_PATH: &str = "/wpyar/v1/notifications/detect";
/// Reminder offsets the editor offers (days before the date; `0` = on the day).
pub const OFFSET_CHOICES: [u32; 7] = [60, 30, 14, 7, 3, 1, 0];
pub const REPEATS: [&str; 3] = ["none", "monthly", "yearly"];
const MAX_OFFSETS: usize = 8;
const MAX_RULES: usize = 50;
const MAX_TITLE: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    pub title: String,
    pub date: String,
    pub repeat: String,
}

/// One of the domain / hosting / SSL lines under `status`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub date: String,
    pub days_left: Option<i64>,
    /// `manual`, `auto` or `none`.
    pub source: String,
    /// Optional provider name (registrar, host, CA, support company).
    pub provider: String,
    /// Optional renewal link (`http`/`https`).
    pub link: String,
}

/// The four dated items, in display order. Keys match the plugin's `expiry:<key>` targets.
pub const ITEMS: [&str; 4] = ["domain", "hosting", "ssl", "support"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Remote {
    pub enabled: bool,
    pub offsets: Vec<u32>,
    pub domain_name: String,
    pub domain_date: String,
    pub hosting_date: String,
    pub rules: Vec<Rule>,
    pub domain: Line,
    pub hosting: Line,
    pub ssl: Line,
    pub support: Line,
}

fn line(v: &Value) -> Line {
    Line {
        date: v["date"].as_str().unwrap_or_default().to_owned(),
        days_left: v["days_left"].as_i64(),
        source: v["source"].as_str().unwrap_or("none").to_owned(),
        provider: v["provider"].as_str().unwrap_or_default().to_owned(),
        link: v["link"].as_str().unwrap_or_default().to_owned(),
    }
}

/// Parse the GET / PUT answer. `None` when it is not the expected shape (old plugin, odd proxy).
#[must_use]
pub fn parse(v: &Value) -> Option<Remote> {
    let e = v.get("settings")?.get("expiry")?;
    let st = v.get("status").unwrap_or(&Value::Null);
    let mut offsets: Vec<u32> = e["offsets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .filter_map(|n| u32::try_from(n).ok())
        .filter(|n| *n <= 365)
        .collect();
    offsets.sort_unstable_by(|a, b| b.cmp(a));
    offsets.dedup();
    let rules = v["settings"]["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let title = r["title"].as_str().filter(|t| !t.is_empty())?;
            Some(Rule {
                id: r["id"].as_str().unwrap_or_default().to_owned(),
                title: title.to_owned(),
                date: r["date"].as_str().unwrap_or_default().to_owned(),
                repeat: r["repeat"]
                    .as_str()
                    .filter(|x| REPEATS.contains(x))
                    .unwrap_or("none")
                    .to_owned(),
            })
        })
        .collect();
    let s = |k: &str| e[k].as_str().unwrap_or_default().to_owned();
    Some(Remote {
        enabled: e["enabled"].as_bool().unwrap_or(false),
        offsets,
        domain_name: s("domain_name"),
        domain_date: s("domain_date"),
        hosting_date: s("hosting_date"),
        rules,
        domain: line(&st["domain"]),
        hosting: line(&st["hosting"]),
        ssl: line(&st["ssl"]),
        support: line(&st["support"]),
    })
}

/// `YYYY-MM-DD` with a real calendar day (leap years included).
#[must_use]
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        s[0..4].parse::<u32>(),
        s[5..7].parse::<u32>(),
        s[8..10].parse::<u32>(),
    ) else {
        return false;
    };
    if !(2000..=2100).contains(&y) || !(1..=12).contains(&m) || d == 0 {
        return false;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    d <= days
}

/// Add `n` to the list when missing, remove it when present; sorted newest-first, at most 8.
#[must_use]
pub fn toggle_offset(list: &[u32], n: u32) -> Vec<u32> {
    let mut out: Vec<u32> = list.to_vec();
    if let Some(i) = out.iter().position(|x| *x == n) {
        out.remove(i);
    } else if n <= 365 && out.len() < MAX_OFFSETS {
        out.push(n);
    }
    out.sort_unstable_by(|a, b| b.cmp(a));
    out
}

/// Offsets to show as chips: the standard choices plus any custom one already saved.
#[must_use]
pub fn offset_chips(current: &[u32]) -> Vec<u32> {
    let mut all: Vec<u32> = OFFSET_CHOICES.to_vec();
    for n in current {
        if !all.contains(n) {
            all.push(*n);
        }
    }
    all.sort_unstable_by(|a, b| b.cmp(a));
    all
}

/// PUT body for the expiry block. An empty date clears it. Error value is an i18n key.
pub fn expiry_body(
    enabled: bool,
    offsets: &[u32],
    domain_name: &str,
    domain_date: &str,
    hosting_date: &str,
) -> Result<Value, &'static str> {
    let (dd, hd) = (domain_date.trim(), hosting_date.trim());
    if (!dd.is_empty() && !valid_date(dd)) || (!hd.is_empty() && !valid_date(hd)) {
        return Err("nx.err.date");
    }
    let name = domain_name.trim().to_lowercase();
    if name.len() > 253 || name.contains(char::is_whitespace) || name.contains('/') {
        return Err("nx.err.domain");
    }
    Ok(json!({"expiry": {
        "enabled": enabled, "offsets": offsets,
        "domain_name": name, "domain_date": dd, "hosting_date": hd,
    }}))
}

/// `http(s)://host...` without whitespace, at most 300 characters.
#[must_use]
pub fn valid_link(s: &str) -> bool {
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"));
    s.len() <= 300
        && !s.contains(char::is_whitespace)
        && rest.is_some_and(|r| !r.is_empty() && !r.starts_with('/'))
}

/// Shift a `YYYY-MM-DD` date by `months` (clamped to the month end). `None` when `base` is invalid.
#[must_use]
pub fn add_months(base: &str, months: u32) -> Option<String> {
    if !valid_date(base) {
        return None;
    }
    let y: u32 = base[0..4].parse().ok()?;
    let m: u32 = base[5..7].parse().ok()?;
    let d: u32 = base[8..10].parse().ok()?;
    let total = y * 12 + (m - 1) + months;
    let (ny, nm) = (total / 12, total % 12 + 1);
    let leap = ny % 4 == 0 && (ny % 100 != 0 || ny % 400 == 0);
    let last = match nm {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    Some(format!("{ny:04}-{nm:02}-{:02}", d.min(last)))
}

/// Days from `today` to `date` (negative when past). `None` when either is not a valid date.
#[must_use]
pub fn days_until(today: &str, date: &str) -> Option<i64> {
    fn civil(s: &str) -> Option<i64> {
        if !valid_date(s) {
            return None;
        }
        let (y, m, d): (i64, i64, i64) = (
            s[0..4].parse().ok()?,
            s[5..7].parse().ok()?,
            s[8..10].parse().ok()?,
        );
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(era * 146_097 + doe)
    }
    Some(civil(date)? - civil(today)?)
}

/// PUT body for ONE dated item (`domain|hosting|ssl|support`). An empty date clears it.
/// Error value is an i18n key.
pub fn item_body(key: &str, date: &str, provider: &str, link: &str) -> Result<Value, &'static str> {
    if !ITEMS.contains(&key) {
        return Err("nx.err.date");
    }
    let (d, l) = (date.trim(), link.trim());
    if !d.is_empty() && !valid_date(d) {
        return Err("nx.err.date");
    }
    if !l.is_empty() && !valid_link(l) {
        return Err("nx.err.link");
    }
    let p: String = provider.trim().chars().take(80).collect();
    let mut e = serde_json::Map::new();
    e.insert(format!("{key}_date"), json!(d));
    e.insert(format!("{key}_provider"), json!(p));
    e.insert(format!("{key}_link"), json!(l));
    Ok(json!({ "expiry": e }))
}

/// PUT body replacing the whole reminder list.
#[must_use]
pub fn rules_body(rules: &[Rule]) -> Value {
    let list: Vec<Value> = rules
        .iter()
        .map(|r| {
            let mut o = json!({"title": r.title, "date": r.date, "repeat": r.repeat});
            if !r.id.is_empty() {
                o["id"] = json!(r.id);
            }
            o
        })
        .collect();
    json!({ "rules": list })
}

/// The list with one more reminder at the end. Error value is an i18n key.
pub fn add_rule(
    rules: &[Rule],
    title: &str,
    date: &str,
    repeat: &str,
) -> Result<Vec<Rule>, &'static str> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE {
        return Err("nx.err.title");
    }
    if !valid_date(date.trim()) {
        return Err("nx.err.date");
    }
    if rules.len() >= MAX_RULES {
        return Err("nx.err.rules_max");
    }
    let repeat = if REPEATS.contains(&repeat) {
        repeat
    } else {
        "none"
    };
    let mut out = rules.to_vec();
    out.push(Rule {
        id: String::new(),
        title: title.to_owned(),
        date: date.trim().to_owned(),
        repeat: repeat.to_owned(),
    });
    Ok(out)
}

/// The list without reminder number `index` (unchanged when out of range).
#[must_use]
pub fn remove_rule(rules: &[Rule], index: usize) -> Vec<Rule> {
    let mut out = rules.to_vec();
    if index < out.len() {
        out.remove(index);
    }
    out
}

/// Body for `POST /notifications/detect` (`what` is `domain` or `ssl`).
#[must_use]
pub fn detect_body(what: &str, domain: &str) -> Value {
    let mut o = json!({ "what": if what == "ssl" { "ssl" } else { "domain" } });
    if !domain.trim().is_empty() {
        o["domain"] = json!(domain.trim().to_lowercase());
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({
            "settings": {
                "expiry": {"enabled": true, "offsets": [7, 30, 30, 999, 1],
                    "domain_name": "a.test", "domain_date": "2027-03-01", "hosting_date": ""},
                "rules": [
                    {"id": "r1", "title": "Pay tax", "date": "2027-01-31", "repeat": "yearly"},
                    {"id": "r2", "title": "", "date": "2027-01-31", "repeat": "none"},
                    {"id": "r3", "title": "Odd", "date": "2027-02-01", "repeat": "weekly"}
                ]
            },
            "status": {"domain": {"date": "2027-03-01", "days_left": 70, "source": "manual"},
                "ssl": {"date": "2027-02-01", "days_left": 42, "source": "auto"}}
        })
    }

    #[test]
    fn parses_settings_status_and_rules() {
        let r = parse(&sample()).unwrap();
        assert!(r.enabled);
        assert_eq!(r.offsets, vec![30, 7, 1]);
        assert_eq!(r.domain_name, "a.test");
        assert_eq!(r.rules.len(), 2);
        assert_eq!(r.rules[1].repeat, "none");
        assert_eq!(r.domain.days_left, Some(70));
        assert_eq!(r.ssl.source, "auto");
        assert_eq!(r.hosting.source, "none");
    }

    #[test]
    fn old_or_odd_answers_do_not_parse() {
        assert!(parse(&json!({})).is_none());
        assert!(parse(&json!({"settings": {}})).is_none());
        assert!(parse(&Value::Null).is_none());
    }

    #[test]
    fn dates_are_calendar_checked() {
        assert!(valid_date("2028-02-29"));
        assert!(!valid_date("2027-02-29"));
        assert!(!valid_date("2027-13-01"));
        assert!(!valid_date("2027-1-01"));
        assert!(!valid_date("27-01-01"));
        assert!(!valid_date(""));
        assert!(!valid_date("2027-04-31"));
    }

    #[test]
    fn offsets_toggle_sorted_and_capped() {
        assert_eq!(toggle_offset(&[30, 7], 14), vec![30, 14, 7]);
        assert_eq!(toggle_offset(&[30, 14, 7], 14), vec![30, 7]);
        assert_eq!(toggle_offset(&[], 400), Vec::<u32>::new());
        let full: Vec<u32> = (1..=8).collect();
        assert_eq!(toggle_offset(&full, 20).len(), 8);
        assert_eq!(offset_chips(&[45, 7]), vec![60, 45, 30, 14, 7, 3, 1, 0]);
    }

    #[test]
    fn expiry_body_validates() {
        let b = expiry_body(true, &[30, 7], " A.Test ", "2027-03-01", "").unwrap();
        assert_eq!(b["expiry"]["domain_name"], "a.test");
        assert_eq!(b["expiry"]["hosting_date"], "");
        assert_eq!(b["expiry"]["offsets"], json!([30, 7]));
        assert_eq!(
            expiry_body(true, &[], "", "2027-02-30", ""),
            Err("nx.err.date")
        );
        assert_eq!(expiry_body(true, &[], "a b", "", ""), Err("nx.err.domain"));
        assert_eq!(
            expiry_body(true, &[], "http://a/b", "", ""),
            Err("nx.err.domain")
        );
    }

    #[test]
    fn rules_add_remove_and_body() {
        let base = parse(&sample()).unwrap().rules;
        assert_eq!(
            add_rule(&base, " ", "2027-01-01", "none"),
            Err("nx.err.title")
        );
        assert_eq!(
            add_rule(&base, "x", "2027-01-32", "none"),
            Err("nx.err.date")
        );
        let more = add_rule(&base, "Renew", "2027-05-05", "weird").unwrap();
        assert_eq!(more.len(), 3);
        assert_eq!(more[2].repeat, "none");
        let body = rules_body(&more);
        assert_eq!(body["rules"][0]["id"], "r1");
        assert!(body["rules"][2].get("id").is_none());
        assert_eq!(remove_rule(&more, 0).len(), 2);
        assert_eq!(remove_rule(&more, 9).len(), 3);
        let many: Vec<Rule> = (0..50)
            .map(|i| Rule {
                id: i.to_string(),
                title: "t".into(),
                date: "2027-01-01".into(),
                repeat: "none".into(),
            })
            .collect();
        assert_eq!(
            add_rule(&many, "x", "2027-01-01", "none"),
            Err("nx.err.rules_max")
        );
    }

    #[test]
    fn detect_body_shapes() {
        assert_eq!(detect_body("ssl", ""), json!({"what": "ssl"}));
        assert_eq!(
            detect_body("other", " A.TEST "),
            json!({"what": "domain", "domain": "a.test"})
        );
    }

    #[test]
    fn item_body_and_helpers() {
        let b = item_body("support", "2027-05-01", " Acme ", "https://x.test/renew").unwrap();
        assert_eq!(b["expiry"]["support_date"], "2027-05-01");
        assert_eq!(b["expiry"]["support_provider"], "Acme");
        assert_eq!(b["expiry"]["support_link"], "https://x.test/renew");
        assert_eq!(
            item_body("support", "", "", "").unwrap()["expiry"]["support_date"],
            ""
        );
        assert_eq!(item_body("nope", "", "", ""), Err("nx.err.date"));
        assert_eq!(item_body("ssl", "2027-02-30", "", ""), Err("nx.err.date"));
        assert_eq!(item_body("ssl", "", "", "ftp://a"), Err("nx.err.link"));
        assert_eq!(item_body("ssl", "", "", "https://"), Err("nx.err.link"));
        assert_eq!(add_months("2027-01-31", 1).as_deref(), Some("2027-02-28"));
        assert_eq!(add_months("2027-11-15", 6).as_deref(), Some("2028-05-15"));
        assert_eq!(add_months("2027-03-01", 12).as_deref(), Some("2028-03-01"));
        assert_eq!(add_months("bad", 1), None);
        assert_eq!(days_until("2027-02-28", "2027-03-01"), Some(1));
        assert_eq!(days_until("2027-03-01", "2027-02-01"), Some(-28));
        assert_eq!(days_until("2027-01-01", "2028-01-01"), Some(365));
        assert_eq!(days_until("x", "2028-01-01"), None);
    }

    #[test]
    fn parse_reads_support_and_links() {
        let v = json!({"settings": {"expiry": {"enabled": true, "offsets": [30]}, "rules": []},
            "status": {"support": {"date": "2027-01-01", "days_left": 10, "source": "manual",
                "provider": "Acme", "link": "https://a.test"}}});
        let r = parse(&v).unwrap();
        assert_eq!(r.support.provider, "Acme");
        assert_eq!(r.support.link, "https://a.test");
        assert_eq!(r.support.days_left, Some(10));
    }
}
