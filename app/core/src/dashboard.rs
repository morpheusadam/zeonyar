//! Dashboard model: parses `GET wpyar/v1/dashboard`, deltas, chart heights, activity feed, and the
//! editable card layout (order + hidden). Pure logic, host-testable.
use serde_json::{json, Value};

/// Cards the user can reorder or hide. Stable ids (stored in the layout).
pub const CARDS: [&str; 12] = [
    "stats",
    "actions",
    "compare",
    "sales",
    "fx",
    "goal",
    "orders",
    "top",
    "hours",
    "attention",
    "activity",
    "work",
];

/// One best-seller row (last 7 days).
#[derive(Debug, Clone, PartialEq)]
pub struct TopProduct {
    pub name: String,
    pub qty: u32,
    pub revenue: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dashboard {
    pub currency: String,
    pub woo: bool,
    pub today: f64,
    pub yesterday: f64,
    pub week: f64,
    pub prev_week: f64,
    pub month: f64,
    pub prev_month: f64,
    /// Last 7 days, oldest first: (`YYYY-MM-DD`, total).
    pub daily: Vec<(String, f64)>,
    /// (status slug, count), plugin order.
    pub order_counts: Vec<(String, u32)>,
    pub low_stock: u32,
    pub out_of_stock: u32,
    pub pending_comments: u32,
    pub new_forms: u32,
    pub published: u32,
    pub drafts: u32,
    pub scheduled: u32,
    /// Today's sales per hour of the day (24 values, local time); empty when the plugin is old.
    pub hourly: Vec<f64>,
    /// Best sellers of the last 7 days, best first.
    pub top: Vec<TopProduct>,
    pub week_orders: u32,
}

/// One row of the live activity feed (`GET wpyar/v1/events`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedEvent {
    pub id: u64,
    /// `order`, `comment`, `form`, `low_stock`, `summary` or `security`.
    pub kind: String,
    pub title: String,
    /// Plugin timestamp `YYYY-MM-DD HH:MM:SS` (site time).
    pub at: String,
}

/// Newest-first feed, at most `max` rows; unknown kinds and untitled rows are dropped. An empty
/// list means "no events yet / no relay": the dashboard then hides the feed.
#[must_use]
pub fn parse_events(v: &Value, max: usize) -> Vec<FeedEvent> {
    let mut out: Vec<FeedEvent> = v["events"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|e| {
                    let kind = e["type"].as_str()?;
                    if ![
                        "order",
                        "comment",
                        "form",
                        "low_stock",
                        "summary",
                        "security",
                        "expiry",
                        "reminder",
                    ]
                    .contains(&kind)
                    {
                        return None;
                    }
                    let title = e["title"].as_str().filter(|t| !t.is_empty())?;
                    Some(FeedEvent {
                        id: e["id"].as_u64().unwrap_or(0),
                        kind: kind.to_owned(),
                        title: title.to_owned(),
                        at: e["created_at"].as_str().unwrap_or_default().to_owned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|e| std::cmp::Reverse(e.id));
    out.truncate(max);
    out
}

/// `MM-DD HH:MM` from a plugin timestamp (empty when it does not parse).
#[must_use]
pub fn short_time(at: &str) -> String {
    match (at.get(5..10), at.get(11..16)) {
        (Some(d), Some(t)) if at.len() >= 16 => format!("{d} {t}"),
        _ => String::new(),
    }
}

fn num(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0.0)
}

fn cnt(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap_or(0)).unwrap_or(u32::MAX)
}

impl Dashboard {
    /// Parse the plugin answer; missing parts count as zero (blog-only sites have `woocommerce: null`).
    #[must_use]
    pub fn parse(v: &Value) -> Self {
        let w = &v["woocommerce"];
        let s = &w["sales"];
        let mut daily: Vec<(String, f64)> = w["daily"]
            .as_object()
            .map(|m| m.iter().map(|(k, x)| (k.clone(), num(x))).collect())
            .unwrap_or_default();
        daily.sort_by(|a, b| a.0.cmp(&b.0));
        let order_counts = w["order_counts"]
            .as_object()
            .map(|m| m.iter().map(|(k, x)| (k.clone(), cnt(x))).collect())
            .unwrap_or_default();
        let hourly: Vec<f64> = w["hourly"]
            .as_array()
            .map(|a| a.iter().map(num).collect())
            .unwrap_or_default();
        let top = w["top_products"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|p| TopProduct {
                        name: p["name"].as_str().unwrap_or_default().to_owned(),
                        qty: cnt(&p["qty"]),
                        revenue: num(&p["revenue"]),
                    })
                    .filter(|p| !p.name.is_empty())
                    .take(5)
                    .collect()
            })
            .unwrap_or_default();
        Self {
            hourly,
            top,
            week_orders: cnt(&w["week_orders"]),
            currency: w["currency"].as_str().unwrap_or_default().to_owned(),
            woo: w.is_object(),
            today: num(&s["today"]),
            yesterday: num(&s["yesterday"]),
            week: num(&s["week"]),
            prev_week: num(&s["prev_week"]),
            month: num(&s["month"]),
            prev_month: num(&s["prev_month"]),
            daily,
            order_counts,
            low_stock: cnt(&w["low_stock"]),
            out_of_stock: cnt(&w["out_of_stock"]),
            pending_comments: cnt(&v["pending_comments"]),
            new_forms: cnt(&v["new_form_messages"]),
            published: cnt(&v["posts"]["published"]),
            drafts: cnt(&v["posts"]["drafts"]),
            scheduled: cnt(&v["posts"]["scheduled"]),
        }
    }

    /// Orders still needing work (processing + on-hold + pending).
    #[must_use]
    pub fn open_orders(&self) -> u32 {
        self.count_of(&["processing", "on-hold", "pending"])
    }

    #[must_use]
    pub fn count_of(&self, slugs: &[&str]) -> u32 {
        self.order_counts
            .iter()
            .filter(|(k, _)| slugs.contains(&k.as_str()))
            .map(|(_, n)| n)
            .sum()
    }

    #[must_use]
    pub fn total_orders(&self) -> u32 {
        self.order_counts.iter().map(|(_, n)| n).sum()
    }

    /// Share (0..=100) of orders that are completed; the ring on the dashboard.
    #[must_use]
    pub fn completed_percent(&self) -> u32 {
        let total = self.total_orders();
        if total == 0 {
            return 0;
        }
        (self.count_of(&["completed"]) * 100 + total / 2) / total
    }

    /// Bell badge: things that wait for the manager.
    #[must_use]
    pub fn attention(&self) -> u32 {
        self.pending_comments + self.new_forms + self.low_stock + self.out_of_stock
    }

    /// Bar heights 0..1 for the sales chart. `range`: 0 = day (today vs yesterday as 2 bars is
    /// pointless, so day shows the week), 1 = week (7 days), 2 = month (4 weekly buckets are not
    /// available, so month shows week/prev-week/month/prev-month comparison bars).
    #[must_use]
    pub fn bars(&self, range: usize) -> Vec<f32> {
        let raw: Vec<f64> = match range {
            2 => vec![self.prev_month, self.month],
            1 => vec![self.prev_week, self.week],
            _ => self.daily.iter().map(|d| d.1).collect(),
        };
        let max = raw.iter().copied().fold(0.0_f64, f64::max);
        raw.iter()
            .map(|v| {
                if max <= 0.0 {
                    0.04
                } else {
                    ((v / max) as f32).max(0.04)
                }
            })
            .collect()
    }

    /// Values for the sales line: 0 = today by hour (24), 1 = last 7 days. Empty = nothing to draw.
    #[must_use]
    pub fn line_values(&self, range: usize) -> Vec<f64> {
        let v: Vec<f64> = if range == 0 {
            self.hourly.clone()
        } else {
            self.daily.iter().map(|d| d.1).collect()
        };
        if v.iter().all(|x| *x <= 0.0) {
            Vec::new()
        } else {
            v
        }
    }

    /// Heat level 0..=4 for each hour of today (24 cells); empty when there is no hourly data.
    #[must_use]
    pub fn hour_levels(&self) -> Vec<u8> {
        let max = self.hourly.iter().copied().fold(0.0_f64, f64::max);
        if self.hourly.len() != 24 || max <= 0.0 {
            return Vec::new();
        }
        self.hourly
            .iter()
            .map(|v| {
                if *v <= 0.0 {
                    0
                } else {
                    (((v / max) * 4.0).ceil() as u8).clamp(1, 4)
                }
            })
            .collect()
    }

    /// Month progress against last month (the goal): percent, `None` without a last month.
    #[must_use]
    pub fn goal_percent(&self) -> Option<u32> {
        if self.prev_month <= 0.0 {
            return None;
        }
        Some(
            ((self.month / self.prev_month) * 100.0)
                .round()
                .clamp(0.0, 999.0) as u32,
        )
    }

    /// Order statuses with a count, as (slug, count, share 0..1) for the stacked bar.
    #[must_use]
    pub fn status_shares(&self) -> Vec<(String, u32, f32)> {
        let total = self.total_orders();
        if total == 0 {
            return Vec::new();
        }
        self.order_counts
            .iter()
            .filter(|(_, n)| *n > 0)
            .map(|(k, n)| (k.clone(), *n, *n as f32 / total as f32))
            .collect()
    }

    /// (current, previous) for a range: 0 day, 1 week, 2 month.
    #[must_use]
    pub fn pair(&self, range: usize) -> (f64, f64) {
        match range {
            2 => (self.month, self.prev_month),
            1 => (self.week, self.prev_week),
            _ => (self.today, self.yesterday),
        }
    }
}

/// SVG paths for a sparkline in a `w` x `h` box (with `pad` all around): (line, closed area).
#[must_use]
pub fn spark_paths(vals: &[f64], w: f32, h: f32, pad: f32) -> (String, String) {
    if vals.len() < 2 {
        return (String::new(), String::new());
    }
    let max = vals.iter().copied().fold(0.0_f64, f64::max).max(1e-9);
    let n = (vals.len() - 1) as f32;
    let pts: Vec<(f32, f32)> = vals
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = pad + (w - 2.0 * pad) * i as f32 / n;
            let y = h - pad - (h - 2.0 * pad) * (*v / max) as f32;
            (x, y)
        })
        .collect();
    let mut line = String::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        let c = if i == 0 { 'M' } else { 'L' };
        line.push_str(&format!("{c}{x:.1} {y:.1} "));
    }
    let line = line.trim_end().to_owned();
    let area = format!(
        "{line} L{:.1} {:.1} L{:.1} {:.1} Z",
        pts[pts.len() - 1].0,
        h - pad,
        pts[0].0,
        h - pad
    );
    (line, area)
}

/// Percent change; `None` when there is nothing to compare with.
#[must_use]
pub fn delta_pct(cur: f64, prev: f64) -> Option<i32> {
    if prev <= 0.0 {
        return None;
    }
    Some(((cur - prev) / prev * 100.0).round() as i32)
}

/// Group digits by three with `,` (callers swap the separator and digits for fa).
#[must_use]
pub fn group_digits(v: f64) -> String {
    let n = v.round() as i64;
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// Which cards show and in which order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    /// Quick-action ids shown on the Home "actions" card, in order (1..=`MAX_ACTIONS`).
    pub actions: Vec<String>,
}

/// Quick actions the user can pick from: `(id, icon, label key, tab index)`.
pub const ACTIONS: [(&str, &str, &str, usize); 5] = [
    ("new_product", "plus", "dash.new_product", 2),
    ("products", "box", "tab.products", 2),
    ("orders", "bag", "tab.orders", 3),
    ("comments", "msg", "dash.comments", 4),
    ("forms", "mail", "dash.forms", 4),
];
/// Most quick actions the card shows (one row of four).
pub const MAX_ACTIONS: usize = 4;

fn default_actions() -> Vec<String> {
    ACTIONS
        .iter()
        .take(MAX_ACTIONS)
        .map(|a| a.0.to_owned())
        .collect()
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            order: CARDS.iter().map(|s| (*s).to_owned()).collect(),
            hidden: Vec::new(),
            actions: default_actions(),
        }
    }
}

impl Layout {
    /// Read a saved layout; unknown ids are dropped, missing ones appended (so new cards appear
    /// after an app update), broken JSON gives the default.
    #[must_use]
    pub fn from_json(s: &str) -> Self {
        let Ok(v) = serde_json::from_str::<Value>(s) else {
            return Self::default();
        };
        let list = |k: &str| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            for x in v[k].as_array().into_iter().flatten() {
                if let Some(id) = x.as_str().filter(|id| CARDS.contains(id)) {
                    if !out.iter().any(|o| o == id) {
                        out.push(id.to_owned());
                    }
                }
            }
            out
        };
        let mut order = list("order");
        for c in CARDS {
            if !order.iter().any(|o| o == c) {
                order.push(c.to_owned());
            }
        }
        let mut actions: Vec<String> = Vec::new();
        for x in v["actions"].as_array().into_iter().flatten() {
            // Saved layouts from before 1.1 still say "new_post": that slot is now "new_product".
            let x = &serde_json::Value::from(x.as_str().map(|s| if s == "new_post" { "new_product" } else { s }));
            if let Some(id) = x.as_str().filter(|id| ACTIONS.iter().any(|a| a.0 == *id)) {
                if !actions.iter().any(|o| o == id) && actions.len() < MAX_ACTIONS {
                    actions.push(id.to_owned());
                }
            }
        }
        if actions.is_empty() {
            actions = default_actions();
        }
        Self {
            order,
            hidden: list("hidden"),
            actions,
        }
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        json!({"order": self.order, "hidden": self.hidden, "actions": self.actions}).to_string()
    }

    /// Turn a quick action on or off. Off is refused for the last one, on when `MAX_ACTIONS`
    /// are already shown. Returns whether anything changed.
    pub fn toggle_action(&mut self, id: &str) -> bool {
        if let Some(i) = self.actions.iter().position(|a| a == id) {
            if self.actions.len() <= 1 {
                return false;
            }
            self.actions.remove(i);
            return true;
        }
        if self.actions.len() >= MAX_ACTIONS || !ACTIONS.iter().any(|a| a.0 == id) {
            return false;
        }
        self.actions.push(id.to_owned());
        true
    }

    /// Move a quick action one place earlier (`-1`) or later (`1`).
    pub fn shift_action(&mut self, id: &str, by: i32) {
        let Some(i) = self.actions.iter().position(|c| c == id) else {
            return;
        };
        let j = i as i32 + by;
        if j < 0 || j as usize >= self.actions.len() {
            return;
        }
        self.actions.swap(i, j as usize);
    }

    #[must_use]
    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.iter().any(|h| h == id)
    }

    /// Visible cards in order.
    #[must_use]
    pub fn visible(&self) -> Vec<String> {
        self.order
            .iter()
            .filter(|c| !self.is_hidden(c))
            .cloned()
            .collect()
    }

    /// Move a card one place up (`-1`) or down (`1`) in the full order.
    pub fn shift(&mut self, id: &str, by: i32) {
        let Some(i) = self.order.iter().position(|c| c == id) else {
            return;
        };
        let j = i as i32 + by;
        if j < 0 || j as usize >= self.order.len() {
            return;
        }
        self.order.swap(i, j as usize);
    }

    pub fn toggle(&mut self, id: &str) {
        if self.is_hidden(id) {
            self.hidden.retain(|h| h != id);
        } else if CARDS.contains(&id) {
            self.hidden.push(id.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({
            "posts": {"published": 30, "drafts": 4, "scheduled": 1},
            "pending_comments": 5,
            "new_form_messages": 3,
            "woocommerce": {
                "currency": "IRT",
                "sales": {"today": 120.0, "yesterday": 100.0, "week": 700.0, "prev_week": 0.0,
                          "month": 3000.5, "prev_month": 2000.0},
                "daily": {"2026-12-16": 120.0, "2026-12-15": 100.0, "2026-12-14": 0.0},
                "order_counts": {"processing": 4, "completed": 6, "on-hold": 1, "cancelled": 2},
                "low_stock": 2, "out_of_stock": 1
            }
        })
    }

    #[test]
    fn parses_woo_and_blog_only() {
        let d = Dashboard::parse(&sample());
        assert!(d.woo);
        assert_eq!(d.pending_comments, 5);
        assert_eq!(d.daily.first().unwrap().0, "2026-12-14");
        assert_eq!(d.open_orders(), 5);
        assert_eq!(d.total_orders(), 13);
        assert_eq!(d.completed_percent(), 46);
        assert_eq!(d.attention(), 5 + 3 + 2 + 1);
        let blog = Dashboard::parse(&json!({"posts": {"published": 2}, "woocommerce": null}));
        assert!(!blog.woo);
        assert_eq!(blog.published, 2);
        assert_eq!(blog.completed_percent(), 0);
        assert!(Dashboard::parse(&Value::Null).daily.is_empty());
    }

    #[test]
    fn feed_newest_first_and_filtered() {
        let v = json!({"events": [
            {"id": 1, "type": "order", "title": "Order #1", "created_at": "2026-12-15 09:05:00"},
            {"id": 3, "type": "comment", "title": "New comment", "created_at": "2026-12-16 10:00:00"},
            {"id": 2, "type": "weird", "title": "x"},
            {"id": 4, "type": "form", "title": ""},
            {"id": 5, "type": "security", "title": "Alert", "created_at": "2026-12-16 10:30:00"},
            {"id": 6, "type": "summary", "title": "Morning", "created_at": "2026-12-16 08:00:00"}
        ], "next": 6});
        let f = parse_events(&v, 5);
        assert_eq!(f.iter().map(|e| e.id).collect::<Vec<_>>(), vec![6, 5, 3, 1]);
        assert_eq!(parse_events(&v, 1).len(), 1);
        assert!(parse_events(&json!({}), 5).is_empty());
        assert_eq!(short_time(&f[0].at), "12-16 08:00");
        assert_eq!(short_time("bad"), "");
    }

    #[test]
    fn deltas_and_bars() {
        assert_eq!(delta_pct(120.0, 100.0), Some(20));
        assert_eq!(delta_pct(80.0, 100.0), Some(-20));
        assert_eq!(delta_pct(5.0, 0.0), None);
        let d = Dashboard::parse(&sample());
        let b = d.bars(0);
        assert_eq!(b.len(), 3);
        assert!((b[2] - 1.0).abs() < f32::EPSILON);
        assert!((b[0] - 0.04).abs() < f32::EPSILON);
        assert_eq!(d.pair(1), (700.0, 0.0));
        assert_eq!(Dashboard::parse(&Value::Null).bars(0), Vec::<f32>::new());
    }

    #[test]
    fn widgets_data() {
        let v = json!({"woocommerce": {
            "sales": {"month": 150.0, "prev_month": 100.0},
            "daily": {"2026-12-01": 1.0, "2026-12-02": 3.0},
            "hourly": [0,0,0,0,0,0,0,0,10,0,5,0,0,0,0,0,0,0,0,0,0,0,0,0],
            "order_counts": {"completed": 3, "processing": 1, "cancelled": 0},
            "top_products": [{"name": "Tap", "qty": 4, "revenue": 40.0}, {"name": "", "qty": 1, "revenue": 1.0}],
            "week_orders": 9}});
        let d = Dashboard::parse(&v);
        assert_eq!(d.top.len(), 1);
        assert_eq!(d.week_orders, 9);
        assert_eq!(d.goal_percent(), Some(150));
        let lv = d.hour_levels();
        assert_eq!((lv.len(), lv[8], lv[10], lv[0]), (24, 4, 2, 0));
        assert_eq!(d.line_values(0).len(), 24);
        assert_eq!(d.line_values(1), vec![1.0, 3.0]);
        let sh = d.status_shares();
        assert_eq!(sh.len(), 2);
        assert!((sh.iter().map(|x| x.2).sum::<f32>() - 1.0).abs() < 1e-5);
        let old = Dashboard::parse(&json!({"woocommerce": {}}));
        assert!(old.hour_levels().is_empty() && old.goal_percent().is_none());
        assert!(old.line_values(0).is_empty() && old.top.is_empty());
        let (l, a) = spark_paths(&[0.0, 5.0, 10.0], 100.0, 40.0, 2.0);
        assert!(l.starts_with("M2.0 38.0") && a.ends_with('Z'));
        assert!(spark_paths(&[1.0], 10.0, 10.0, 1.0).0.is_empty());
    }
    #[test]
    fn digits_group() {
        assert_eq!(group_digits(12_450_000.4), "12,450,000");
        assert_eq!(group_digits(999.0), "999");
        assert_eq!(group_digits(-1234.0), "-1,234");
        assert_eq!(group_digits(0.0), "0");
    }

    #[test]
    fn layout_roundtrip_and_repair() {
        let mut l = Layout::default();
        l.shift("sales", -1);
        assert_eq!(l.order[2], "sales");
        l.shift("stats", -1);
        l.toggle("actions");
        assert!(l.is_hidden("actions"));
        assert!(!l.visible().iter().any(|c| c == "actions"));
        let back = Layout::from_json(&l.to_json());
        assert_eq!(back, l);
        l.toggle("actions");
        assert!(!l.is_hidden("actions"));
        let fixed =
            Layout::from_json(r#"{"order":["sales","bogus","sales"],"hidden":["nope","stats"]}"#);
        assert_eq!(fixed.order.len(), CARDS.len());
        assert_eq!(fixed.order[0], "sales");
        assert_eq!(fixed.hidden, vec!["stats".to_owned()]);
        assert_eq!(Layout::from_json("{{"), Layout::default());
    }

    #[test]
    fn quick_actions_customise() {
        let mut l = Layout::default();
        assert_eq!(
            l.actions,
            vec!["new_product", "products", "orders", "comments"]
        );
        assert!(!l.toggle_action("forms"), "full row refuses a fifth");
        let legacy = Layout::from_json(r#"{"actions":["new_post","orders"]}"#);
        assert_eq!(legacy.actions, vec!["new_product", "orders"]);
        assert!(l.toggle_action("products"));
        assert!(l.toggle_action("forms"));
        assert_eq!(l.actions.last().map(String::as_str), Some("forms"));
        l.shift_action("forms", -1);
        assert_eq!(l.actions[2], "forms");
        assert!(!l.toggle_action("bogus"));
        let back = Layout::from_json(&l.to_json());
        assert_eq!(back.actions, l.actions);
        let mut one = Layout::from_json(r#"{"actions":["orders","orders","x"]}"#);
        assert_eq!(one.actions, vec!["orders"]);
        assert!(!one.toggle_action("orders"), "last one stays");
        assert_eq!(Layout::from_json(r#"{"actions":[]}"#).actions.len(), 4);
    }
}
