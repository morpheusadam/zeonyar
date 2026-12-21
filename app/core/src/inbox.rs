//! Inbox model (More tab): comment moderation + form messages. Pure logic, host-testable.
use serde_json::{json, Value};

/// Comment filter chips: (id, plugin `status` query value).
pub const COMMENT_FILTERS: [(&str, &str); 4] = [
    ("hold", "hold"),
    ("approved", "approve"),
    ("spam", "spam"),
    ("trash", "trash"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct CommentItem {
    pub id: u64,
    pub post_title: String,
    pub author: String,
    pub email: String,
    pub content: String,
    pub date: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MessageItem {
    pub id: String,
    pub source: String,
    pub form: String,
    pub subject: String,
    pub name: String,
    pub email: String,
    pub excerpt: String,
    pub date: String,
    pub read: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: u32,
}

fn s(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(x) => x.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn total(v: &Value) -> u32 {
    u32::try_from(v["total"].as_u64().unwrap_or(0)).unwrap_or(0)
}

/// Parse `GET wpyar/v1/comments`; rows without id are dropped.
#[must_use]
pub fn parse_comments(v: &Value) -> Page<CommentItem> {
    let items = v["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| {
                    let id = c["id"].as_u64().filter(|i| *i > 0)?;
                    Some(CommentItem {
                        id,
                        post_title: s(c, "post_title"),
                        author: s(c, "author"),
                        email: s(c, "email"),
                        content: s(c, "content"),
                        date: s(c, "date"),
                        status: s(c, "status"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Page {
        items,
        total: total(v),
    }
}

/// Parse `GET wpyar/v1/forms/messages`; rows without id are dropped.
#[must_use]
pub fn parse_messages(v: &Value) -> Page<MessageItem> {
    let items = v["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    let id = s(m, "id");
                    if id.is_empty() {
                        return None;
                    }
                    Some(MessageItem {
                        id,
                        source: s(m, "source"),
                        form: s(m, "form"),
                        subject: s(m, "subject"),
                        name: s(m, "name"),
                        email: s(m, "email"),
                        excerpt: s(m, "excerpt"),
                        date: s(m, "date"),
                        read: m["read"].as_bool().unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Page {
        items,
        total: total(v),
    }
}

/// Path for the comments list; unknown filter ids fall back to `hold`.
#[must_use]
pub fn comments_path(filter: &str, page: u32) -> String {
    let status = COMMENT_FILTERS
        .iter()
        .find(|(id, _)| *id == filter)
        .map_or("hold", |(_, q)| q);
    format!("wpyar/v1/comments?status={status}&page={}", page.max(1))
}

/// Path for the form messages list.
#[must_use]
pub fn messages_path(page: u32) -> String {
    format!("wpyar/v1/forms/messages?page={}", page.max(1))
}

/// Moderation actions the plugin accepts.
pub const ACTIONS: [&str; 5] = ["approve", "unapprove", "spam", "trash", "restore"];

/// Path + body for a moderation action, `None` for an unknown action or zero id.
#[must_use]
pub fn comment_action(id: u64, action: &str) -> Option<(String, Value)> {
    (id > 0 && ACTIONS.contains(&action)).then(|| {
        (
            format!("wpyar/v1/comments/{id}/status"),
            json!({"status": action}),
        )
    })
}

/// Reply request; blank text is refused.
#[must_use]
pub fn reply_request(id: u64, text: &str) -> Option<(String, Value)> {
    let t = text.trim();
    (id > 0 && !t.is_empty()).then(|| {
        (
            format!("wpyar/v1/comments/{id}/reply"),
            json!({"content": t}),
        )
    })
}

/// Mark-read path; the id must look like `source:number`.
#[must_use]
pub fn message_read_path(id: &str) -> Option<String> {
    let (src, n) = id.split_once(':')?;
    let ok = !src.is_empty()
        && src.bytes().all(|b| b.is_ascii_lowercase())
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| format!("wpyar/v1/forms/messages/{id}/read"))
}

/// Pill tone for a comment status.
#[must_use]
pub fn comment_tone(status: &str) -> &'static str {
    match status {
        "approved" => "ok",
        "hold" => "warn",
        "spam" | "trash" => "bad",
        _ => "neutral",
    }
}

/// Actions offered for a comment in a given status (button order).
#[must_use]
pub fn actions_for(status: &str) -> &'static [&'static str] {
    match status {
        "approved" => &["unapprove", "spam", "trash"],
        "spam" | "trash" => &["restore"],
        _ => &["approve", "spam", "trash"],
    }
}

/// Unread count among loaded messages.
#[must_use]
pub fn unread(items: &[MessageItem]) -> usize {
    items.iter().filter(|m| !m.read).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_parse_and_drop_bad_rows() {
        let p = parse_comments(&json!({"items":[
            {"id":5,"post_title":"Post","author":"Ann","email":"a@x.com","content":"Hi","date":"2026-12-16 09:00:00","status":"hold"},
            {"author":"no id"}],"total":7}));
        assert_eq!(p.items.len(), 1);
        assert_eq!(p.total, 7);
        assert_eq!(p.items[0].author, "Ann");
    }

    #[test]
    fn messages_parse_read_flag() {
        let p = parse_messages(&json!({"items":[
            {"id":"flamingo:9","source":"flamingo","name":"Bob","read":true},
            {"id":"wpforms:2","source":"wpforms"},{"id":""}],"total":2}));
        assert_eq!(p.items.len(), 2);
        assert!(p.items[0].read);
        assert_eq!(unread(&p.items), 1);
    }

    #[test]
    fn paths_and_bodies() {
        assert_eq!(
            comments_path("approved", 0),
            "wpyar/v1/comments?status=approve&page=1"
        );
        assert_eq!(
            comments_path("zzz", 2),
            "wpyar/v1/comments?status=hold&page=2"
        );
        assert_eq!(messages_path(3), "wpyar/v1/forms/messages?page=3");
        assert!(comment_action(3, "nuke").is_none());
        assert!(comment_action(0, "spam").is_none());
        let (p, b) = comment_action(3, "spam").unwrap();
        assert_eq!(p, "wpyar/v1/comments/3/status");
        assert_eq!(b["status"], "spam");
        assert!(reply_request(3, "  ").is_none());
        assert_eq!(reply_request(3, " Thanks ").unwrap().1["content"], "Thanks");
    }

    #[test]
    fn message_id_validation_and_tones() {
        assert_eq!(
            message_read_path("flamingo:12").as_deref(),
            Some("wpyar/v1/forms/messages/flamingo:12/read")
        );
        for bad in ["", "x", "x:", ":1", "X:1", "a:b", "a/b:1"] {
            assert!(message_read_path(bad).is_none(), "{bad}");
        }
        assert_eq!(comment_tone("hold"), "warn");
        assert_eq!(comment_tone("spam"), "bad");
        assert_eq!(actions_for("spam"), &["restore"]);
        assert_eq!(actions_for("hold")[0], "approve");
    }
}
