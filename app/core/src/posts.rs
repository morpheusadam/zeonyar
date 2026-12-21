//! Posts model: parses `GET wpyar/v1/posts`, status filters, list paths, local drafts and the
//! save body for the editor. Pure logic, host-testable.
use serde_json::{json, Value};

/// Filter chips of the posts list: (id, WordPress status sent to the plugin).
pub const FILTERS: [(&str, &str); 4] = [
    ("all", "any"),
    ("publish", "publish"),
    ("draft", "draft"),
    ("future", "future"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostItem {
    pub id: u64,
    pub title: String,
    /// WordPress status: `publish`, `draft`, `pending`, `future`, `private`, `trash`.
    pub status: String,
    /// GMT `YYYY-MM-DD HH:MM:SS`.
    pub date: String,
    pub excerpt: String,
    pub thumbnail: String,
    pub comments: u32,
    pub can_edit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostPage {
    pub items: Vec<PostItem>,
    pub total: u32,
    pub pages: u32,
}

/// Parse a list answer; rows without an id are dropped, a missing title becomes empty.
#[must_use]
pub fn parse_list(v: &Value) -> PostPage {
    let items = v["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let id = p["id"].as_u64().filter(|i| *i > 0)?;
                    let s = |k: &str| p[k].as_str().unwrap_or_default().to_owned();
                    Some(PostItem {
                        id,
                        title: s("title"),
                        status: s("status"),
                        date: s("date"),
                        excerpt: s("excerpt"),
                        thumbnail: s("thumbnail"),
                        comments: u32::try_from(p["comment_count"].as_u64().unwrap_or(0))
                            .unwrap_or(0),
                        can_edit: p["can_edit"].as_bool().unwrap_or(true),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let n = |k: &str| u32::try_from(v[k].as_u64().unwrap_or(0)).unwrap_or(0);
    PostPage {
        items,
        total: n("total"),
        pages: n("pages"),
    }
}

/// Percent-encode a query value (RFC 3986 unreserved kept).
#[must_use]
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Request path for one list page. Unknown filter ids fall back to "all"; blank search is omitted.
#[must_use]
pub fn list_path(filter: &str, search: &str, page: u32) -> String {
    let status = FILTERS
        .iter()
        .find(|(id, _)| *id == filter)
        .map_or("any", |(_, s)| *s);
    let mut p = format!(
        "/wpyar/v1/posts?status={status}&page={}&per_page=20",
        page.max(1)
    );
    let q = search.trim();
    if !q.is_empty() {
        p.push_str("&search=");
        p.push_str(&encode(q));
    }
    p
}

/// i18n key of a status pill.
#[must_use]
pub fn status_key(status: &str) -> &'static str {
    match status {
        "publish" => "posts.st.publish",
        "pending" => "posts.st.pending",
        "future" => "posts.st.future",
        "private" => "posts.st.private",
        "trash" => "posts.st.trash",
        _ => "posts.st.draft",
    }
}

/// Locally saved editor state (autosave). `id` 0 = new post.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Draft {
    pub id: u64,
    pub title: String,
    pub text: String,
    pub category: u64,
    /// Featured image attachment id, 0 = none.
    pub featured: u64,
    /// `draft`, `publish` or `future`.
    pub status: String,
    /// GMT schedule time, only for `future`.
    pub schedule: String,
    /// The post has blocks the plain editor cannot show (image, html...): the body is left
    /// untouched on save.
    pub body_locked: bool,
}

impl Draft {
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.title.trim().is_empty() && self.text.trim().is_empty()
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        json!({"id": self.id, "title": self.title, "text": self.text, "category": self.category, "featured": self.featured,
               "status": self.status, "schedule": self.schedule, "locked": self.body_locked})
        .to_string()
    }

    /// Lenient: broken JSON gives an empty draft.
    #[must_use]
    pub fn from_json(s: &str) -> Self {
        let v: Value = serde_json::from_str(s).unwrap_or(Value::Null);
        let st = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
        Self {
            id: v["id"].as_u64().unwrap_or(0),
            title: st("title"),
            text: st("text"),
            category: v["category"].as_u64().unwrap_or(0),
            featured: v["featured"].as_u64().unwrap_or(0),
            status: if st("status").is_empty() {
                "draft".to_owned()
            } else {
                st("status")
            },
            schedule: st("schedule"),
            body_locked: v["locked"].as_bool().unwrap_or(false),
        }
    }

    /// Secret-store key for this draft (one per post id, `new` for a new post).
    #[must_use]
    pub fn key(&self) -> String {
        if self.id == 0 {
            "draft.post.new".to_owned()
        } else {
            format!("draft.post.{}", self.id)
        }
    }

    /// Method + path for saving: new = POST /posts, existing = PUT /posts/{id}.
    #[must_use]
    pub fn save_target(&self) -> (&'static str, String) {
        if self.id == 0 {
            ("POST", "/wpyar/v1/posts".to_owned())
        } else {
            ("PUT", format!("/wpyar/v1/posts/{}", self.id))
        }
    }

    /// JSON body for the plugin (`blocks` format of `WPyar_Blocks`); a schedule date is sent
    /// only with status `future`.
    #[must_use]
    pub fn save_body(&self) -> Value {
        let mut b = json!({"title": self.title.trim(), "status": self.status});
        if !self.body_locked {
            b["blocks"] = Value::Array(blocks(&self.text));
        }
        if self.category > 0 {
            b["categories"] = json!([self.category]);
        }
        // An existing post always sends the value (0 removes the image); a new one only when set.
        if self.featured > 0 || self.id > 0 {
            b["featured_media"] = json!(self.featured);
        }
        if self.status == "future" && !self.schedule.is_empty() {
            b["date"] = json!(self.schedule);
        }
        b
    }
}

/// An image of the media library (picker grid).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaItem {
    pub id: u64,
    pub title: String,
    pub thumb: String,
}
/// Parse `GET wpyar/v1/media` (`{"items":[...]}`); rows without id or any image URL are dropped.
#[must_use]
pub fn parse_media(v: &Value) -> Vec<MediaItem> {
    v["items"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|m| {
            let id = m["id"].as_u64().filter(|i| *i > 0)?;
            let s = |k: &str| m[k].as_str().unwrap_or_default().to_owned();
            let thumb = if s("thumb").is_empty() {
                s("url")
            } else {
                s("thumb")
            };
            (!thumb.is_empty()).then(|| MediaItem {
                id,
                title: s("title"),
                thumb,
            })
        })
        .collect()
}
/// Size an image is scaled down to before upload: the longest side becomes at most `max_side`;
/// smaller images are never enlarged. Returns (width, height), both at least 1.
#[must_use]
pub fn fit_dimensions(w: u32, h: u32, max_side: u32) -> (u32, u32) {
    let long = w.max(h);
    if w == 0 || h == 0 || max_side == 0 || long <= max_side {
        return (w.max(1), h.max(1));
    }
    let sc = |x: u32| {
        let v = (u64::from(x) * u64::from(max_side) + u64::from(long) / 2) / u64::from(long);
        u32::try_from(v.max(1)).unwrap_or(1)
    };
    (sc(w), sc(h))
}
/// Longest side used for post photos (keeps text sharp, a phone photo stays under ~400 KB).
pub const PHOTO_MAX_SIDE: u32 = 1600;
/// JPEG quality used for post photos.
pub const PHOTO_JPEG_QUALITY: f32 = 0.82;
/// A category (or tag) for the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub id: u64,
    pub name: String,
    pub parent: u64,
}

/// Parse `GET wpyar/v1/categories` (`{"items":[...]}`); rows without an id are dropped, children
/// follow their parent, names get a dash prefix per level.
#[must_use]
pub fn parse_terms(v: &Value) -> Vec<Term> {
    let rows: Vec<Term> = v["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|r| {
                    Some(Term {
                        id: r["id"].as_u64().filter(|i| *i > 0)?,
                        name: r["name"].as_str().unwrap_or_default().to_owned(),
                        parent: r["parent"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    fn walk(rows: &[Term], parent: u64, depth: usize, out: &mut Vec<Term>) {
        for r in rows.iter().filter(|r| r.parent == parent) {
            if out.iter().any(|o| o.id == r.id) || depth > 6 {
                continue;
            }
            out.push(Term {
                name: format!("{}{}", "– ".repeat(depth), r.name),
                ..r.clone()
            });
            walk(rows, r.id, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(&rows, 0, 0, &mut out);
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `**bold**` and `[text](https://url)` -> HTML (input already escaped).
fn inline_html(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("**") {
        let after = &rest[i + 2..];
        if let Some(j) = after.find("**").filter(|j| *j > 0) {
            out.push_str(&rest[..i]);
            out.push_str("<strong>");
            out.push_str(&after[..j]);
            out.push_str("</strong>");
            rest = &after[j + 2..];
        } else {
            break;
        }
    }
    out.push_str(rest);
    let mut res = String::new();
    let mut rest = out.as_str();
    while let Some(i) = rest.find('[') {
        let after = &rest[i + 1..];
        let link = after.find("](").and_then(|j| {
            let url_part = &after[j + 2..];
            let k = url_part.find(')')?;
            let url = &url_part[..k];
            let ok = (url.starts_with("https://") || url.starts_with("http://"))
                && url.len() > 8
                && !url.contains(['"', ' ', '\'', '\\']);
            ok.then(|| (j, k, url.to_owned()))
        });
        if let Some((j, k, url)) = link {
            res.push_str(&rest[..i]);
            res.push_str(&format!("<a href=\"{url}\">{}</a>", &after[..j]));
            rest = &after[j + 2 + k + 1..];
        } else {
            res.push_str(&rest[..=i]);
            rest = after;
        }
    }
    res.push_str(rest);
    res
}

/// HTML `<strong>`/`<b>`/`<a href>` -> the editor markup (before tags are stripped).
fn html_inline(s: &str) -> String {
    let mut t = s
        .replace("<strong>", "**")
        .replace("</strong>", "**")
        .replace("<b>", "**")
        .replace("</b>", "**");
    while let Some(i) = t.find("<a href=\"") {
        let rest = &t[i + 9..];
        let (Some(q), Some(g)) = (rest.find('"'), rest.find('>')) else {
            break;
        };
        let Some(end) = rest[g..].find("</a>") else {
            break;
        };
        let url = rest[..q].to_owned();
        let label = rest[g + 1..g + end].to_owned();
        let tail = rest[g + end + 4..].to_owned();
        t = format!("{}[{label}]({url}){tail}", &t[..i]);
    }
    t
}

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    let src = html_inline(s)
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");
    for c in src.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Full post answer of the plugin -> editor draft. Paragraph/heading/list blocks become the
/// plain text the editor shows; any other block type locks the body (see `Draft::body_locked`).
#[must_use]
pub fn draft_from_post(v: &Value) -> Draft {
    let mut parts: Vec<String> = Vec::new();
    let mut locked = false;
    for b in v["blocks"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        let t = |x: &Value| unesc(x.as_str().unwrap_or_default());
        match b["type"].as_str().unwrap_or_default() {
            "paragraph" => parts.push(t(&b["text"])),
            "heading" => {
                let mark = if b["level"].as_u64().unwrap_or(2) <= 2 {
                    "# "
                } else {
                    "## "
                };
                parts.push(format!("{mark}{}", t(&b["text"])));
            }
            "list" => {
                let ordered = b["ordered"].as_bool().unwrap_or(false);
                let lines: Vec<String> = b["items"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .map(|(i, x)| {
                        if ordered {
                            format!("{}. {}", i + 1, t(x))
                        } else {
                            format!("- {}", t(x))
                        }
                    })
                    .collect();
                parts.push(lines.join("\n"));
            }
            _ => locked = true,
        }
    }
    let status = match v["status"].as_str().unwrap_or("draft") {
        s @ ("publish" | "future") => s.to_owned(),
        _ => "draft".to_owned(),
    };
    Draft {
        id: v["id"].as_u64().unwrap_or(0),
        title: unesc(v["title"].as_str().unwrap_or_default()),
        text: parts.join("\n\n"),
        category: v["categories"][0].as_u64().unwrap_or(0),
        featured: v["featured_media"].as_u64().unwrap_or(0),
        status,
        schedule: v["scheduled_for"].as_str().unwrap_or_default().to_owned(),
        body_locked: locked,
    }
}

/// Plain text -> plugin blocks. A blank line starts a new block; `# `/`## ` makes a heading,
/// lines starting with `- ` make a bullet list, `1. ` an ordered list, anything else a paragraph
/// (single newlines become `<br>`). Text is HTML-escaped.
#[must_use]
pub fn blocks(text: &str) -> Vec<Value> {
    text.replace("\r\n", "\n")
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            if let Some(h) = p.strip_prefix("# ") {
                return json!({"type": "heading", "level": 2, "text": inline_html(&esc(h.trim()))});
            }
            if let Some(h) = p.strip_prefix("## ") {
                return json!({"type": "heading", "level": 3, "text": inline_html(&esc(h.trim()))});
            }
            let lines: Vec<&str> = p.lines().map(str::trim).collect();
            if lines.iter().all(|l| l.starts_with("- ")) {
                let items: Vec<String> = lines
                    .iter()
                    .map(|l| inline_html(&esc(l[2..].trim())))
                    .collect();
                return json!({"type": "list", "ordered": false, "items": items});
            }
            if lines.iter().all(|l| {
                l.split_once(". ")
                    .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
            }) {
                let items: Vec<String> = lines
                    .iter()
                    .filter_map(|l| l.split_once(". ").map(|(_, r)| inline_html(&esc(r.trim()))))
                    .collect();
                return json!({"type": "list", "ordered": true, "items": items});
            }
            json!({"type": "paragraph", "text": inline_html(&esc(p)).replace('\n', "<br>")})
        })
        .collect()
}

/// In-app preview: the same blocks that get saved, rendered as simple HTML. All text is escaped by
/// `blocks`, which only ever emits `<strong>`, `<a href>` and `<br>`, so the result is safe to show.
pub fn preview_html(text: &str) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    blocks(text)
        .iter()
        .map(|b| match b["type"].as_str() {
            Some("heading") => {
                let l = if b["level"].as_u64() == Some(2) { 2 } else { 3 };
                format!("<h{l}>{}</h{l}>", s(&b["text"]))
            }
            Some("list") => {
                let tag = if b["ordered"].as_bool() == Some(true) {
                    "ol"
                } else {
                    "ul"
                };
                let items: String = b["items"]
                    .as_array()
                    .map(|a| a.iter().map(|i| format!("<li>{}</li>", s(i))).collect())
                    .unwrap_or_default();
                format!("<{tag}>{items}</{tag}>")
            }
            _ => format!("<p>{}</p>", s(&b["text"])),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_renders_blocks_escaped() {
        let h = preview_html("# Title\n\nhi **b** <script>x</script>\n\n- a\n- b\n\n1. x\n2. y");
        assert!(h.starts_with("<h2>Title</h2><p>hi <strong>b</strong> &lt;script"));
        assert!(h.contains("<ul><li>a</li><li>b</li></ul>"));
        assert!(h.contains("<ol><li>x</li><li>y</li></ol>"));
        assert!(!h.contains("<script"));
        assert_eq!(preview_html("  "), "");
    }

    #[test]
    fn parses_list_and_drops_bad_rows() {
        let v = json!({"items": [
            {"id": 5, "title": "Hi", "status": "publish", "comment_count": 2, "can_edit": false},
            {"title": "no id"}, {"id": 0}], "total": 7, "pages": 1});
        let p = parse_list(&v);
        assert_eq!(p.items.len(), 1);
        assert_eq!(p.items[0].comments, 2);
        assert!(!p.items[0].can_edit);
        assert_eq!((p.total, p.pages), (7, 1));
        assert!(parse_list(&Value::Null).items.is_empty());
    }

    #[test]
    fn post_round_trips_to_text_and_locks_unknown_blocks() {
        let v = json!({"id": 4, "title": "A &amp; B", "status": "publish", "categories": [3],
            "blocks": [{"type":"heading","level":2,"text":"Hi"},
                       {"type":"paragraph","text":"one<br>two &lt;x&gt;"},
                       {"type":"list","ordered":true,"items":["a","b"]}]});
        let d = draft_from_post(&v);
        assert_eq!((d.id, d.category, d.body_locked), (4, 3, false));
        assert_eq!(d.title, "A & B");
        assert_eq!(d.text, "# Hi\n\none\ntwo <x>\n\n1. a\n2. b");
        assert_eq!(blocks(&d.text).len(), 3);
        let img = json!({"id": 1, "blocks": [{"type":"image","url":"x"}]});
        let d = draft_from_post(&img);
        assert!(d.body_locked);
        assert!(d.save_body().get("blocks").is_none());
        assert_eq!(Draft::from_json(&d.to_json()), d);
    }

    #[test]
    fn list_path_filters_and_encodes() {
        assert_eq!(
            list_path("draft", "", 1),
            "/wpyar/v1/posts?status=draft&page=1&per_page=20"
        );
        assert!(list_path("zzz", " x ", 0).contains("status=any&page=1"));
        assert!(list_path("all", "a&b", 2).ends_with("&search=a%26b"));
        assert_eq!(encode("é"), "%C3%A9");
    }

    #[test]
    fn status_keys_have_translations() {
        use crate::i18n::{t, Lang};
        for s in [
            "publish", "draft", "pending", "future", "private", "trash", "?",
        ] {
            let k = status_key(s);
            assert_ne!(t(Lang::En, k), k);
            assert_ne!(t(Lang::Fa, k), k);
        }
    }

    #[test]
    fn text_becomes_blocks() {
        let b = blocks("# Title\n\na & b\nc\n\n- x\n- y\n\n1. one\n2. two\n\n");
        assert_eq!(b.len(), 4);
        assert_eq!(b[0]["type"], "heading");
        assert_eq!(b[1]["text"], "a &amp; b<br>c");
        assert_eq!(b[2]["items"][1], "y");
        assert_eq!(b[3]["ordered"], true);
        assert!(blocks("  \n\n ").is_empty());
    }

    #[test]
    fn draft_roundtrip_and_targets() {
        let d = Draft {
            id: 0,
            title: " T ".into(),
            text: "para".into(),
            category: 3,
            featured: 0,
            status: "future".into(),
            schedule: "2026-12-20 10:00:00".into(),
            body_locked: false,
        };
        assert_eq!(Draft::from_json(&d.to_json()), d);
        assert_eq!(d.key(), "draft.post.new");
        assert_eq!(d.save_target(), ("POST", "/wpyar/v1/posts".to_owned()));
        let b = d.save_body();
        assert_eq!(b["title"], "T");
        assert_eq!(b["blocks"][0]["text"], "para");
        assert_eq!(b["categories"][0], 3);
        assert_eq!(b["date"], "2026-12-20 10:00:00");
        let e = Draft {
            id: 9,
            status: "draft".into(),
            ..d
        };
        assert_eq!(e.save_target().1, "/wpyar/v1/posts/9");
        assert!(e.save_body().get("date").is_none());
        assert_eq!(Draft::from_json("{{").status, "draft");
        assert!(Draft::default().is_blank());
    }
    #[test]
    fn inline_markup_round_trips() {
        let b = blocks("hi **bold** and [site](https://a.com/x?y=1) [bad](javascript:x)");
        let t = b[0]["text"].as_str().unwrap();
        assert!(t.contains("<strong>bold</strong>"));
        assert!(t.contains("<a href=\"https://a.com/x?y=1\">site</a>"));
        assert!(!t.contains("<a href=\"javascript"));
        let d = draft_from_post(&json!({"id":1,"blocks":b}));
        assert!(d.text.contains("**bold**") && d.text.contains("[site](https://a.com/x?y=1)"));
    }

    #[test]
    fn terms_nest_and_skip_bad_rows() {
        let v = json!({"items": [
            {"id": 5, "name": "Kid", "parent": 2},
            {"id": 2, "name": "Top", "parent": 0},
            {"name": "NoId"},
            {"id": 7, "name": "Other", "parent": 0}]});
        let t = parse_terms(&v);
        let names: Vec<_> = t.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Top", "– Kid", "Other"]);
        assert!(parse_terms(&json!({})).is_empty());
    }
    #[test]
    fn featured_media_and_photo_sizing() {
        let d = Draft {
            id: 3,
            featured: 0,
            ..Draft::default()
        };
        assert_eq!(d.save_body()["featured_media"], 0);
        let n = Draft {
            featured: 9,
            ..Draft::default()
        };
        assert_eq!(n.save_body()["featured_media"], 9);
        assert!(Draft::default().save_body().get("featured_media").is_none());
        assert_eq!(Draft::from_json(&n.to_json()).featured, 9);
        assert_eq!(
            draft_from_post(&json!({"id":1,"featured_media":7})).featured,
            7
        );
        let m = parse_media(
            &json!({"items":[{"id":4,"title":"a","thumb":"t"},{"id":5,"url":"u"},{"thumb":"x"},{"id":6}]}),
        );
        assert_eq!(m.len(), 2);
        assert_eq!(m[1].thumb, "u");
        assert_eq!(fit_dimensions(4000, 3000, 1600), (1600, 1200));
        assert_eq!(fit_dimensions(3000, 4000, 1600), (1200, 1600));
        assert_eq!(fit_dimensions(800, 600, 1600), (800, 600));
        assert_eq!(fit_dimensions(0, 0, 1600), (1, 1));
    }
}
