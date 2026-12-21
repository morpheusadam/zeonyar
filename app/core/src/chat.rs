//! Site chat: the freelancer writes from the WordPress dashboard, the client answers in the app.
//! Pure, host-tested logic: REST parsing, request paths, local-time shifting, day grouping and the
//! optimistic send queue. The shell only moves bytes.
use serde_json::Value;

/// REST namespace path of the chat routes.
pub const BASE: &str = "/wpyar/v1/chat";
/// Page size used by the app (the server caps it at 100).
pub const PAGE: u32 = 50;
/// Largest upload the server accepts.
pub const MAX_UPLOAD: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sender {
    /// Written by the freelancer in the WordPress dashboard.
    Site,
    /// Written by the client in this app.
    App,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Image,
    File,
    /// A "what changed" card: bold title + body.
    Update,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgFile {
    pub name: String,
    pub mime: String,
    pub size: u64,
    /// Server URL; fetched through the native bridge with auth, never by the webview.
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: i64,
    pub sender: Sender,
    pub author: String,
    pub kind: Kind,
    pub title: Option<String>,
    pub body: String,
    pub file: Option<MsgFile>,
    /// ISO-8601 UTC.
    pub created_at: String,
    pub deleted: bool,
    pub read: bool,
}

impl Message {
    #[must_use]
    pub fn is_own(&self) -> bool {
        self.sender == Sender::App
    }
}

/// One `GET chat/messages` answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    pub messages: Vec<Message>,
    pub unread: u32,
    pub site_name: String,
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn opt_text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Booleans arrive as `true`/`false`, but PHP can also send `1`/`0`.
fn flag(v: &Value, key: &str) -> bool {
    match v.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => matches!(s.as_str(), "1" | "true"),
        _ => false,
    }
}

fn int(v: &Value, key: &str) -> Option<i64> {
    match v.get(key)? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn parse_file(v: &Value) -> Option<MsgFile> {
    let f = v.get("file")?;
    if !f.is_object() {
        return None;
    }
    let name = text(f, "name");
    let url = text(f, "url");
    if name.is_empty() && url.is_empty() {
        return None;
    }
    Some(MsgFile {
        name,
        mime: text(f, "mime"),
        size: int(f, "size").map_or(0, |n| u64::try_from(n).unwrap_or(0)),
        url,
    })
}

/// Tolerant: a message without a numeric id is dropped, every other field falls back.
#[must_use]
pub fn parse_message(v: &Value) -> Option<Message> {
    let id = int(v, "id").filter(|n| *n > 0)?;
    let file = parse_file(v);
    let kind = match v.get("type").and_then(Value::as_str) {
        Some("image") => Kind::Image,
        Some("file") => Kind::File,
        Some("update") => Kind::Update,
        Some("text") => Kind::Text,
        // unknown type from a newer plugin: show what we can
        _ if file.is_some() => Kind::File,
        _ => Kind::Text,
    };
    Some(Message {
        id,
        sender: if v.get("sender").and_then(Value::as_str) == Some("app") {
            Sender::App
        } else {
            Sender::Site
        },
        author: text(v, "author"),
        kind,
        title: opt_text(v, "title"),
        body: text(v, "body"),
        file,
        created_at: text(v, "created_at"),
        deleted: flag(v, "deleted"),
        read: flag(v, "read"),
    })
}

/// Parse a `GET chat/messages` answer. Messages come back ascending; we sort + dedupe anyway.
#[must_use]
pub fn parse_page(v: &Value) -> Page {
    let mut messages: Vec<Message> = v
        .get("messages")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(parse_message).collect())
        .unwrap_or_default();
    messages.sort_by_key(|m| m.id);
    messages.dedup_by_key(|m| m.id);
    Page {
        messages,
        unread: int(v, "unread").map_or(0, |n| u32::try_from(n).unwrap_or(0)),
        site_name: text(v, "site_name"),
    }
}

/// `chat/messages?...` path (leading slash, relative to the REST root).
#[must_use]
pub fn messages_path(after_id: i64, before_id: Option<i64>, limit: u32) -> String {
    let limit = limit.clamp(1, 100);
    let mut p = format!("{BASE}/messages?after_id={}&limit={limit}", after_id.max(0));
    if let Some(b) = before_id.filter(|b| *b > 0) {
        p.push_str(&format!("&before_id={b}"));
    }
    p
}

#[must_use]
pub fn send_path() -> String {
    format!("{BASE}/messages")
}

#[must_use]
pub fn upload_path() -> String {
    format!("{BASE}/upload")
}

#[must_use]
pub fn read_path() -> String {
    format!("{BASE}/read")
}

#[must_use]
pub fn delete_path(id: i64) -> String {
    format!("{BASE}/messages/{id}")
}

#[must_use]
pub fn file_path(id: i64) -> String {
    format!("{BASE}/file/{id}")
}

/// JSON body of a text message.
#[must_use]
pub fn send_body(text: &str) -> Value {
    serde_json::json!({"type": "text", "body": text})
}

/// The server answers 404 `rest_no_route` when the site's plugin is older than 0.3.
#[must_use]
pub fn plugin_too_old(key: &str) -> bool {
    key == "err.no_plugin" || key == "err.not_found"
}

/// Message shown for a failed chat call: the server's own text when it sent one.
#[must_use]
pub fn error_text<'a>(server_message: Option<&'a str>, fallback: &'a str) -> &'a str {
    match server_message {
        Some(m) if !m.trim().is_empty() => m,
        _ => fallback,
    }
}

/// Reject a pick before uploading: empty or over the server limit.
#[must_use]
pub fn upload_problem(size: u64) -> Option<&'static str> {
    if size == 0 {
        Some("chat.err.empty_file")
    } else if size > MAX_UPLOAD {
        Some("chat.err.too_big")
    } else {
        None
    }
}

#[must_use]
pub fn is_image_mime(mime: &str) -> bool {
    mime.starts_with("image/")
}

/// "1.5 MB" / "۱٫۵ مگابایت" style size (digits are converted by the caller).
#[must_use]
pub fn human_size(bytes: u64, fa: bool) -> String {
    let units: [&str; 3] = if fa {
        ["کیلوبایت", "مگابایت", "گیگابایت"]
    } else {
        ["KB", "MB", "GB"]
    };
    if bytes < 1024 {
        return format!("{bytes} {}", if fa { "بایت" } else { "B" });
    }
    let mut v = bytes as f64 / 1024.0;
    let mut i = 0;
    while v >= 1024.0 && i < 2 {
        v /= 1024.0;
        i += 1;
    }
    let n = if v >= 10.0 {
        format!("{v:.0}")
    } else {
        let s = format!("{v:.1}");
        s.strip_suffix(".0").map_or(s.clone(), str::to_owned)
    };
    format!("{n} {}", units[i])
}

// ---- local time -------------------------------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Parse `YYYY-MM-DD[T ]HH:MM[:SS][Z]` to (days since epoch, minute of day).
fn parse_utc(iso: &str) -> Option<(i64, i64)> {
    let b = iso.as_bytes();
    if b.len() < 16 || !matches!(b[10], b'T' | b' ') || b[13] != b':' {
        return None;
    }
    let y: i64 = iso.get(0..4)?.parse().ok()?;
    let m: i64 = iso.get(5..7)?.parse().ok()?;
    let d: i64 = iso.get(8..10)?.parse().ok()?;
    let hh: i64 = iso.get(11..13)?.parse().ok()?;
    let mm: i64 = iso.get(14..16)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || y < 1000 {
        return None;
    }
    Some((days_from_civil(y, m, d), hh * 60 + mm))
}

/// Shift a UTC ISO timestamp by `offset_min` (minutes east of UTC) and return
/// `YYYY-MM-DDTHH:MM` in that zone. Unparsable input is returned unchanged.
#[must_use]
pub fn shift_local(iso: &str, offset_min: i32) -> String {
    let Some((days, minute)) = parse_utc(iso) else {
        return iso.to_owned();
    };
    let total = days * 1440 + minute + i64::from(offset_min);
    let (d, mod_min) = (total.div_euclid(1440), total.rem_euclid(1440));
    let (y, m, day) = civil_from_days(d);
    format!(
        "{y:04}-{m:02}-{day:02}T{:02}:{:02}",
        mod_min / 60,
        mod_min % 60
    )
}

/// `YYYY-MM-DD` part of a local timestamp (the grouping key).
#[must_use]
pub fn day_of(local: &str) -> &str {
    local.get(..10).unwrap_or(local)
}

/// `HH:MM` part of a local timestamp.
#[must_use]
pub fn clock_of(local: &str) -> &str {
    local.get(11..16).unwrap_or("")
}

/// Whole days from `a` to `b` (both `YYYY-MM-DD`...), `None` when unparsable.
#[must_use]
pub fn days_between(a: &str, b: &str) -> Option<i64> {
    let f = |s: &str| -> Option<i64> {
        let y: i64 = s.get(0..4)?.parse().ok()?;
        let m: i64 = s.get(5..7)?.parse().ok()?;
        let d: i64 = s.get(8..10)?.parse().ok()?;
        Some(days_from_civil(y, m, d))
    };
    Some(f(b)? - f(a)?)
}

// ---- thread (server messages + optimistic ones) ----------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivery {
    Sending,
    Failed(String),
}

/// A text the user sent that the server has not confirmed yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub local: u64,
    pub text: String,
    /// ISO-8601 UTC, taken from the device clock.
    pub created_at: String,
    pub state: Delivery,
}

/// One line of the rendered thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// Day separator, `YYYY-MM-DD` in local time.
    Day(String),
    Msg(Message),
    Pending(Pending),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Thread {
    server: Vec<Message>,
    pending: Vec<Pending>,
    next_local: u64,
}

impl Thread {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace by id (a poll re-delivers messages whose `read`/`deleted` changed).
    pub fn merge(&mut self, msgs: Vec<Message>) {
        for m in msgs {
            match self.server.binary_search_by_key(&m.id, |x| x.id) {
                Ok(i) => self.server[i] = m,
                Err(i) => self.server.insert(i, m),
            }
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.server.is_empty() && self.pending.is_empty()
    }

    #[must_use]
    pub fn messages(&self) -> &[Message] {
        &self.server
    }

    #[must_use]
    pub fn newest_id(&self) -> i64 {
        self.server.last().map_or(0, |m| m.id)
    }

    #[must_use]
    pub fn oldest_id(&self) -> Option<i64> {
        self.server.first().map(|m| m.id)
    }

    /// Newest message from the site: what `chat/read` acknowledges.
    #[must_use]
    pub fn last_site_id(&self) -> i64 {
        self.server
            .iter()
            .rev()
            .find(|m| m.sender == Sender::Site)
            .map_or(0, |m| m.id)
    }

    #[must_use]
    pub fn find(&self, id: i64) -> Option<&Message> {
        self.server
            .binary_search_by_key(&id, |x| x.id)
            .ok()
            .map(|i| &self.server[i])
    }

    /// Queue an optimistic text. Returns its local id, or `None` for blank input.
    pub fn add_pending(&mut self, text: &str, now_iso: &str) -> Option<u64> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        self.next_local += 1;
        self.pending.push(Pending {
            local: self.next_local,
            text: t.to_owned(),
            created_at: now_iso.to_owned(),
            state: Delivery::Sending,
        });
        Some(self.next_local)
    }

    /// The server accepted it: drop the optimistic copy, keep the real message.
    pub fn confirm(&mut self, local: u64, msg: Message) {
        self.pending.retain(|p| p.local != local);
        self.merge(vec![msg]);
    }

    pub fn fail(&mut self, local: u64, error: &str) {
        if let Some(p) = self.pending.iter_mut().find(|p| p.local == local) {
            p.state = Delivery::Failed(error.to_owned());
        }
    }

    /// Put a failed text back to "sending" and return it for another attempt.
    pub fn retry(&mut self, local: u64) -> Option<String> {
        let p = self
            .pending
            .iter_mut()
            .find(|p| p.local == local && matches!(p.state, Delivery::Failed(_)))?;
        p.state = Delivery::Sending;
        Some(p.text.clone())
    }

    pub fn discard(&mut self, local: u64) {
        self.pending.retain(|p| p.local != local);
    }

    #[must_use]
    pub fn pending(&self) -> &[Pending] {
        &self.pending
    }

    /// Mark a message deleted in place (the server keeps a tombstone).
    pub fn mark_deleted(&mut self, id: i64) {
        if let Ok(i) = self.server.binary_search_by_key(&id, |x| x.id) {
            let m = &mut self.server[i];
            m.deleted = true;
            m.body.clear();
            m.file = None;
        }
    }

    /// Everything to draw, oldest first, with a day separator before each new local day.
    #[must_use]
    pub fn rows(&self, offset_min: i32) -> Vec<Row> {
        let mut out = Vec::with_capacity(self.server.len() + self.pending.len() + 4);
        let mut last_day = String::new();
        let mut push_day = |out: &mut Vec<Row>, iso: &str| {
            let day = day_of(&shift_local(iso, offset_min)).to_owned();
            if day != last_day {
                out.push(Row::Day(day.clone()));
                last_day = day;
            }
        };
        for m in &self.server {
            push_day(&mut out, &m.created_at);
            out.push(Row::Msg(m.clone()));
        }
        for p in &self.pending {
            push_day(&mut out, &p.created_at);
            out.push(Row::Pending(p.clone()));
        }
        out
    }
}

/// How the chat poll should run next: every 5 s, with a full refresh of the latest page every
/// 4th tick so `read` ticks and deletions on older messages show up too.
#[must_use]
pub fn poll_is_refresh(tick: u32) -> bool {
    tick > 0 && tick.is_multiple_of(4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn m(id: i64, sender: &str, at: &str) -> Value {
        json!({"id": id, "sender": sender, "author": "Sam", "type": "text", "title": null,
               "body": format!("m{id}"), "file": null, "created_at": at, "deleted": false, "read": false})
    }

    #[test]
    fn parses_text_update_file_and_deleted() {
        let page = parse_page(&json!({
        "unread": 2, "site_name": "Acme",
        "messages": [
            m(3, "app", "2026-12-20T10:00:00Z"),
            {"id": 1, "sender": "site", "author": "Sam", "type": "update", "title": "New menu",
             "body": "Done", "file": null, "created_at": "2026-12-19T09:00:00Z", "deleted": false, "read": true},
            {"id": 2, "sender": "site", "author": "Sam", "type": "file", "title": null, "body": "",
             "file": {"name": "a.pdf", "mime": "application/pdf", "size": 2048, "url": "https://x/chat/file/2"},
             "created_at": "2026-12-19T09:05:00Z", "deleted": false, "read": true},
            {"id": 4, "sender": "app", "author": "Me", "type": "text", "title": null, "body": "",
             "file": null, "created_at": "2026-12-20T10:05:00Z", "deleted": true, "read": false}
        ]}));
        assert_eq!(page.unread, 2);
        assert_eq!(page.site_name, "Acme");
        let ids: Vec<i64> = page.messages.iter().map(|x| x.id).collect();
        assert_eq!(ids, [1, 2, 3, 4], "sorted ascending");
        assert_eq!(page.messages[0].kind, Kind::Update);
        assert_eq!(page.messages[0].title.as_deref(), Some("New menu"));
        assert!(page.messages[0].read);
        let f = page.messages[1].file.as_ref().unwrap();
        assert_eq!((f.name.as_str(), f.size), ("a.pdf", 2048));
        assert_eq!(page.messages[1].kind, Kind::File);
        assert!(page.messages[2].is_own() && page.messages[2].file.is_none());
        assert!(page.messages[3].deleted);
    }

    #[test]
    fn tolerates_missing_fields_and_php_flavours() {
        let v = json!({"id": "7", "sender": "weird", "deleted": 1, "read": "1", "file": [],
                       "type": "sticker"});
        let msg = parse_message(&v).unwrap();
        assert_eq!(msg.id, 7);
        assert_eq!(msg.sender, Sender::Site);
        assert_eq!(msg.kind, Kind::Text);
        assert!(msg.deleted && msg.read);
        assert!(msg.file.is_none() && msg.title.is_none());
        assert!(parse_message(&json!({"body": "x"})).is_none());
        assert!(parse_message(&json!({"id": 0})).is_none());
        // unknown type with a file shows as a file
        let f = json!({"id": 1, "type": "video", "file": {"name": "v.mp4", "url": "u"}});
        assert_eq!(parse_message(&f).unwrap().kind, Kind::File);
        assert_eq!(parse_page(&json!({})), Page::default());
        assert_eq!(
            parse_page(&json!({"messages": "x", "unread": -3})).unread,
            0
        );
    }

    #[test]
    fn paths() {
        assert_eq!(
            messages_path(0, None, 50),
            "/wpyar/v1/chat/messages?after_id=0&limit=50"
        );
        assert_eq!(
            messages_path(-4, Some(12), 500),
            "/wpyar/v1/chat/messages?after_id=0&limit=100&before_id=12"
        );
        assert_eq!(
            messages_path(9, Some(0), 0),
            "/wpyar/v1/chat/messages?after_id=9&limit=1"
        );
        assert_eq!(delete_path(5), "/wpyar/v1/chat/messages/5");
        assert_eq!(file_path(8), "/wpyar/v1/chat/file/8");
        assert_eq!(send_body("hi")["type"], "text");
        assert_eq!(read_path(), "/wpyar/v1/chat/read");
        assert_eq!(upload_path(), "/wpyar/v1/chat/upload");
    }

    #[test]
    fn errors_and_limits() {
        assert!(plugin_too_old("err.no_plugin"));
        assert!(!plugin_too_old("err.offline"));
        assert_eq!(
            error_text(Some("File type not allowed"), "x"),
            "File type not allowed"
        );
        assert_eq!(error_text(Some("  "), "x"), "x");
        assert_eq!(error_text(None, "x"), "x");
        assert_eq!(upload_problem(0), Some("chat.err.empty_file"));
        assert_eq!(upload_problem(MAX_UPLOAD + 1), Some("chat.err.too_big"));
        assert_eq!(upload_problem(MAX_UPLOAD), None);
        assert!(is_image_mime("image/png") && !is_image_mime("application/pdf"));
    }

    #[test]
    fn sizes() {
        assert_eq!(human_size(500, false), "500 B");
        assert_eq!(human_size(1024, false), "1 KB");
        assert_eq!(human_size(1536, false), "1.5 KB");
        assert_eq!(human_size(5 * 1024 * 1024, false), "5 MB");
        assert_eq!(human_size(12 * 1024 * 1024, true), "12 مگابایت");
        assert_eq!(human_size(0, true), "0 بایت");
    }

    #[test]
    fn local_time_shift_crosses_days_and_years() {
        // Tehran = UTC+3:30
        assert_eq!(shift_local("2026-12-20T10:00:00Z", 210), "2026-12-20T13:30");
        assert_eq!(shift_local("2026-12-20T21:00:00Z", 210), "2026-12-21T00:30");
        assert_eq!(shift_local("2026-12-31T23:00:00Z", 120), "2027-01-01T01:00");
        assert_eq!(shift_local("2026-03-01T00:10:00Z", -60), "2026-02-28T23:10");
        assert_eq!(shift_local("2028-03-01 00:10:00", -60), "2028-02-29T23:10");
        assert_eq!(shift_local("garbage", 60), "garbage");
        assert_eq!(day_of("2026-12-20T13:30"), "2026-12-20");
        assert_eq!(clock_of("2026-12-20T13:30"), "13:30");
        assert_eq!(days_between("2026-12-19", "2026-12-21"), Some(2));
        assert_eq!(days_between("2026-12-31", "2027-01-01"), Some(1));
        assert_eq!(days_between("x", "2027-01-01"), None);
    }

    fn msg(id: i64, sender: Sender, at: &str) -> Message {
        parse_message(&m(
            id,
            if sender == Sender::App { "app" } else { "site" },
            at,
        ))
        .unwrap()
    }

    #[test]
    fn rows_group_by_local_day_with_pending_last() {
        let mut t = Thread::new();
        t.merge(vec![
            msg(2, Sender::App, "2026-12-20T21:30:00Z"),
            msg(1, Sender::Site, "2026-12-20T08:00:00Z"),
        ]);
        t.add_pending("hello", "2026-12-20T22:00:00Z").unwrap();
        // UTC: all one day. UTC+3:30: message 2 and the pending text fall on the next day.
        let utc = t.rows(0);
        let days_utc = utc.iter().filter(|r| matches!(r, Row::Day(_))).count();
        assert_eq!(days_utc, 1);
        let local = t.rows(210);
        assert!(matches!(&local[0], Row::Day(d) if d == "2026-12-20"));
        assert!(matches!(&local[1], Row::Msg(x) if x.id == 1));
        assert!(matches!(&local[2], Row::Day(d) if d == "2026-12-21"));
        assert!(matches!(&local[3], Row::Msg(x) if x.id == 2));
        assert!(matches!(&local[4], Row::Pending(p) if p.text == "hello"));
        assert_eq!(
            local.len(),
            5,
            "the pending text shares the day of message 2"
        );
        assert!(Thread::new().rows(0).is_empty());
    }

    #[test]
    fn merge_upserts_and_keeps_order() {
        let mut t = Thread::new();
        t.merge(vec![msg(5, Sender::Site, "2026-12-20T10:00:00Z")]);
        t.merge(vec![msg(3, Sender::Site, "2026-12-20T09:00:00Z")]);
        let mut changed = msg(5, Sender::Site, "2026-12-20T10:00:00Z");
        changed.read = true;
        t.merge(vec![changed, msg(6, Sender::App, "2026-12-20T11:00:00Z")]);
        let ids: Vec<i64> = t.messages().iter().map(|x| x.id).collect();
        assert_eq!(ids, [3, 5, 6]);
        assert!(t.find(5).unwrap().read);
        assert_eq!((t.newest_id(), t.oldest_id()), (6, Some(3)));
        assert_eq!(t.last_site_id(), 5);
        assert_eq!(Thread::new().last_site_id(), 0);
    }

    #[test]
    fn optimistic_send_confirm_fail_retry() {
        let mut t = Thread::new();
        assert!(t.add_pending("   ", "2026-12-20T10:00:00Z").is_none());
        let a = t.add_pending(" one ", "2026-12-20T10:00:00Z").unwrap();
        let b = t.add_pending("two", "2026-12-20T10:00:01Z").unwrap();
        assert_ne!(a, b);
        assert_eq!(t.pending()[0].text, "one", "trimmed");
        // a retry on something still sending does nothing
        assert!(t.retry(a).is_none());
        t.fail(a, "offline");
        assert_eq!(t.pending()[0].state, Delivery::Failed("offline".into()));
        assert_eq!(t.retry(a).as_deref(), Some("one"));
        assert_eq!(t.pending()[0].state, Delivery::Sending);
        // the poll delivers the real message before the POST answer: confirm must not duplicate
        t.merge(vec![msg(9, Sender::App, "2026-12-20T10:00:02Z")]);
        t.confirm(a, msg(9, Sender::App, "2026-12-20T10:00:02Z"));
        assert_eq!(t.messages().len(), 1);
        assert_eq!(t.pending().len(), 1);
        assert_eq!(t.pending()[0].local, b);
        t.discard(b);
        assert!(t.pending().is_empty() && !t.is_empty());
        t.discard(12345);
    }

    #[test]
    fn delete_keeps_a_tombstone() {
        let mut t = Thread::new();
        let mut x = msg(4, Sender::App, "2026-12-20T10:00:00Z");
        x.file = Some(MsgFile {
            name: "a".into(),
            mime: "image/png".into(),
            size: 1,
            url: "u".into(),
        });
        t.merge(vec![x]);
        t.mark_deleted(4);
        t.mark_deleted(99);
        let d = t.find(4).unwrap();
        assert!(d.deleted && d.body.is_empty() && d.file.is_none());
    }

    #[test]
    fn refresh_cadence() {
        assert!(!poll_is_refresh(0));
        assert!(!poll_is_refresh(3));
        assert!(poll_is_refresh(4));
        assert!(poll_is_refresh(8));
    }
}
