//! Project feature model: checklists, done-work timeline and invoices (`wpyar/v1/work/*`).
//! Pure parsing and grouping logic, host-testable. Read-only: the owner edits in WP admin.
use serde_json::Value;

pub const PATH_SUMMARY: &str = "wpyar/v1/work/summary";
pub const PATH_CHECKLISTS: &str = "wpyar/v1/work/checklists";
pub const PATH_TIMELINE: &str = "wpyar/v1/work/timeline?limit=50";
pub const PATH_INVOICES: &str = "wpyar/v1/work/invoices";

/// Path of one invoice.
#[must_use]
pub fn invoice_path(id: u64) -> String {
    format!("wpyar/v1/work/invoices/{id}")
}

/// Poll interval while the Project screen is open, in milliseconds.
pub const POLL_MS: u32 = 5000;

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

fn num(v: &Value, k: &str) -> f64 {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(t)) => t.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn uint(v: &Value, k: &str) -> u64 {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
        Some(Value::String(t)) => t.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

/// Short summary used by the dashboard card and as the cheap change probe.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summary {
    pub total_items: u32,
    pub done_items: u32,
    pub unpaid_count: u32,
    pub unpaid_total: f64,
    pub currency: String,
    /// Changes whenever anything in the Project area changes.
    pub rev: String,
}

impl Summary {
    /// Done share of all checklist items, 0 to 100.
    #[must_use]
    pub fn percent(&self) -> u32 {
        percent(self.done_items, self.total_items)
    }
}

/// Integer percent, 0 when there is nothing to do.
#[must_use]
pub fn percent(done: u32, total: u32) -> u32 {
    (done.min(total) * 100 + total / 2)
        .checked_div(total)
        .unwrap_or(0)
}

fn rev_of(v: &Value) -> String {
    match v.get("rev") {
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(t)) => t.clone(),
        _ => s(v, "updated_at"),
    }
}

/// Parse `work/summary`.
#[must_use]
pub fn parse_summary(v: &Value) -> Summary {
    let c = v.get("checklists").cloned().unwrap_or(Value::Null);
    let i = v.get("invoices").cloned().unwrap_or(Value::Null);
    Summary {
        total_items: uint(&c, "total_items") as u32,
        done_items: uint(&c, "done_items") as u32,
        unpaid_count: uint(&i, "unpaid_count") as u32,
        unpaid_total: num(&i, "unpaid_total"),
        currency: s(&i, "currency"),
        rev: rev_of(v),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: u64,
    pub title: String,
    pub note: String,
    pub done: bool,
    pub done_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Checklist {
    pub id: u64,
    pub title: String,
    pub done: u32,
    pub total: u32,
    pub items: Vec<Item>,
}

impl Checklist {
    #[must_use]
    pub fn percent(&self) -> u32 {
        percent(self.done, self.total)
    }
}

/// Parse `work/checklists`.
#[must_use]
pub fn parse_checklists(v: &Value) -> Vec<Checklist> {
    let Some(arr) = v.get("checklists").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .map(|c| {
            let items: Vec<Item> = c
                .get("items")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|i| Item {
                            id: uint(i, "id"),
                            title: s(i, "title"),
                            note: s(i, "note"),
                            done: i.get("done").and_then(Value::as_bool).unwrap_or(false),
                            done_at: i.get("done_at").and_then(Value::as_str).map(str::to_string),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let p = c.get("progress").cloned().unwrap_or(Value::Null);
            let total = if p.get("total").is_some() {
                uint(&p, "total") as u32
            } else {
                items.len() as u32
            };
            let done = if p.get("done").is_some() {
                uint(&p, "done") as u32
            } else {
                items.iter().filter(|i| i.done).count() as u32
            };
            Checklist {
                id: uint(c, "id"),
                title: s(c, "title"),
                done,
                total,
                items,
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    pub id: u64,
    pub title: String,
    pub checklist: String,
    /// ISO 8601 UTC.
    pub done_at: String,
}

/// Parse `work/timeline` (newest first, as served).
#[must_use]
pub fn parse_timeline(v: &Value) -> Vec<Done> {
    v.get("items")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|i| Done {
                    id: uint(i, "id"),
                    title: s(i, "title"),
                    checklist: s(i, "checklist"),
                    done_at: s(i, "done_at"),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Group the timeline by day (`YYYY-MM-DD` of `done_at`), keeping the served order.
#[must_use]
pub fn group_by_day(items: &[Done]) -> Vec<(String, Vec<Done>)> {
    let mut out: Vec<(String, Vec<Done>)> = Vec::new();
    for d in items {
        let day: String = d.done_at.chars().take(10).collect();
        match out.last_mut() {
            Some((k, list)) if *k == day => list.push(d.clone()),
            _ => out.push((day, vec![d.clone()])),
        }
    }
    out
}

/// `HH:MM` part of an ISO time, empty when missing.
#[must_use]
pub fn clock(iso: &str) -> String {
    iso.get(11..16).unwrap_or("").to_string()
}

/// Ids of items that are done in `new` but were not done in `old` (for the soft "just ticked" animation).
#[must_use]
pub fn newly_done(old: &[Checklist], new: &[Checklist]) -> Vec<u64> {
    let was: Vec<u64> = old
        .iter()
        .flat_map(|c| c.items.iter())
        .filter(|i| i.done)
        .map(|i| i.id)
        .collect();
    new.iter()
        .flat_map(|c| c.items.iter())
        .filter(|i| i.done && !was.contains(&i.id))
        .map(|i| i.id)
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct InvoiceRow {
    pub id: u64,
    pub number: String,
    pub title: String,
    pub status: String,
    pub currency: String,
    pub total: f64,
    pub issued_at: Option<String>,
    pub due_at: Option<String>,
}

fn opt(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

fn row(i: &Value) -> InvoiceRow {
    InvoiceRow {
        id: uint(i, "id"),
        number: s(i, "number"),
        title: s(i, "title"),
        status: s(i, "status"),
        currency: s(i, "currency"),
        total: num(i, "total"),
        issued_at: opt(i, "issued_at"),
        due_at: opt(i, "due_at"),
    }
}

/// Parse `work/invoices`.
#[must_use]
pub fn parse_invoices(v: &Value) -> Vec<InvoiceRow> {
    v.get("invoices")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(row).collect())
        .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub desc: String,
    pub qty: f64,
    pub price: f64,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InvoiceDetail {
    pub head: InvoiceRow,
    pub lines: Vec<Line>,
    pub discount: f64,
    pub tax_percent: f64,
    pub note: String,
    pub paid_at: Option<String>,
    pub site_name: String,
    pub site_logo: String,
}

impl InvoiceDetail {
    /// Sum of the line amounts, before discount and tax.
    #[must_use]
    pub fn subtotal(&self) -> f64 {
        self.lines.iter().map(|l| l.amount).sum()
    }

    /// Tax amount on the discounted subtotal.
    #[must_use]
    pub fn tax(&self) -> f64 {
        ((self.subtotal() - self.discount).max(0.0) * self.tax_percent) / 100.0
    }
}

/// Parse `work/invoices/<id>`.
#[must_use]
pub fn parse_invoice(v: &Value) -> InvoiceDetail {
    let site = v.get("site").cloned().unwrap_or(Value::Null);
    let lines = v
        .get("items")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|l| {
                    let qty = num(l, "qty");
                    let price = num(l, "price");
                    let amount = if l.get("amount").is_some() {
                        num(l, "amount")
                    } else {
                        qty * price
                    };
                    Line {
                        desc: s(l, "desc"),
                        qty,
                        price,
                        amount,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    InvoiceDetail {
        head: row(v),
        lines,
        discount: num(v, "discount"),
        tax_percent: num(v, "tax_percent"),
        note: s(v, "note"),
        paid_at: opt(v, "paid_at"),
        site_name: s(&site, "name"),
        site_logo: s(&site, "logo"),
    }
}

/// i18n key of a status label, with an "unknown" fallback.
#[must_use]
pub fn status_key(status: &str) -> &'static str {
    match status {
        "sent" => "work.st.sent",
        "paid" => "work.st.paid",
        "cancelled" => "work.st.cancelled",
        _ => "work.st.draft",
    }
}

/// Pill tone of a status: matches the `wy-pill--*` modifiers.
#[must_use]
pub fn status_tone(status: &str) -> &'static str {
    match status {
        "paid" => "success",
        "sent" => "warning",
        "cancelled" => "neutral",
        _ => "info",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn summary_parses_numbers_and_strings() {
        let v = json!({
            "checklists": {"total_items": 8, "done_items": 6},
            "invoices": {"unpaid_count": 2, "unpaid_total": "350.50", "currency": "USD"},
            "rev": 17,
            "updated_at": "2026-12-20T10:00:00Z"
        });
        let s = parse_summary(&v);
        assert_eq!((s.total_items, s.done_items, s.unpaid_count), (8, 6, 2));
        assert!((s.unpaid_total - 350.5).abs() < 1e-9);
        assert_eq!(s.currency, "USD");
        assert_eq!(s.rev, "17");
        assert_eq!(s.percent(), 75);
    }

    #[test]
    fn summary_survives_garbage() {
        let s = parse_summary(&json!({}));
        assert_eq!(s, Summary::default());
        assert_eq!(s.percent(), 0);
        assert_eq!(parse_summary(&json!({"updated_at": "x"})).rev, "x");
    }

    #[test]
    fn percent_rounds_and_clamps() {
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(2, 3), 67);
        assert_eq!(percent(5, 3), 100);
        assert_eq!(percent(0, 0), 0);
    }

    fn sample() -> Value {
        json!({"checklists": [
            {"id": 1, "title": "Launch", "progress": {"done": 1, "total": 2}, "items": [
                {"id": 10, "title": "Domain", "note": "n", "done": true, "done_at": "2026-12-20T09:30:00Z"},
                {"id": 11, "title": "Theme", "note": "", "done": false, "done_at": null}
            ]},
            {"id": 2, "title": "Empty", "items": []}
        ]})
    }

    #[test]
    fn checklists_parse_with_and_without_progress() {
        let l = parse_checklists(&sample());
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].done, l[0].total, l[0].percent()), (1, 2, 50));
        assert_eq!(
            l[0].items[0].done_at.as_deref(),
            Some("2026-12-20T09:30:00Z")
        );
        assert!(!l[0].items[1].done);
        assert_eq!(l[0].items[1].done_at, None);
        assert_eq!((l[1].done, l[1].total), (0, 0));
        assert!(parse_checklists(&json!({"nope": 1})).is_empty());
    }

    #[test]
    fn newly_done_finds_fresh_ticks_only() {
        let old = parse_checklists(&sample());
        let mut v = sample();
        v["checklists"][0]["items"][1]["done"] = json!(true);
        let new = parse_checklists(&v);
        assert_eq!(newly_done(&old, &new), vec![11]);
        assert!(newly_done(&new, &new).is_empty());
    }

    #[test]
    fn timeline_groups_by_day_in_order() {
        let v = json!({"items": [
            {"id": 3, "title": "c", "checklist": "L", "done_at": "2026-12-20T18:05:00Z"},
            {"id": 2, "title": "b", "checklist": "L", "done_at": "2026-12-20T09:00:00Z"},
            {"id": 1, "title": "a", "checklist": "M", "done_at": "2026-12-19T23:59:00Z"}
        ]});
        let t = parse_timeline(&v);
        assert_eq!(t.len(), 3);
        let g = group_by_day(&t);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].0, "2026-12-20");
        assert_eq!(g[0].1.len(), 2);
        assert_eq!(g[1].0, "2026-12-19");
        assert_eq!(clock(&t[0].done_at), "18:05");
        assert_eq!(clock(""), "");
        assert!(group_by_day(&[]).is_empty());
    }

    #[test]
    fn invoice_rows_and_detail() {
        let list = parse_invoices(&json!({"invoices": [
            {"id": 5, "number": "INV-0005", "title": "Site", "status": "sent",
             "currency": "IRT", "total": "1200000", "issued_at": "2026-12-01", "due_at": ""}
        ]}));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].number, "INV-0005");
        assert!((list[0].total - 1_200_000.0).abs() < 1e-6);
        assert_eq!(list[0].due_at, None);

        let d = parse_invoice(&json!({
            "id": 5, "number": "INV-0005", "title": "Site", "status": "sent", "currency": "USD",
            "total": 330, "issued_at": "2026-12-01", "due_at": "2026-12-15",
            "items": [
                {"desc": "Logo", "qty": 2, "price": 150, "amount": 300},
                {"desc": "Hosting", "qty": "1", "price": "50"}
            ],
            "discount": 50, "tax_percent": 10, "note": "thanks",
            "site": {"name": "Studio", "logo": "https://x/l.png"}
        }));
        assert_eq!(d.lines.len(), 2);
        assert!((d.lines[1].amount - 50.0).abs() < 1e-9);
        assert!((d.subtotal() - 350.0).abs() < 1e-9);
        assert!((d.tax() - 30.0).abs() < 1e-9);
        assert_eq!(d.site_name, "Studio");
        assert_eq!(d.note, "thanks");
        assert_eq!(d.paid_at, None);
    }

    #[test]
    fn status_helpers_and_paths() {
        assert_eq!(status_key("paid"), "work.st.paid");
        assert_eq!(status_key("weird"), "work.st.draft");
        assert_eq!(status_tone("paid"), "success");
        assert_eq!(status_tone("sent"), "warning");
        assert_eq!(status_tone("cancelled"), "neutral");
        assert_eq!(invoice_path(7), "wpyar/v1/work/invoices/7");
    }
}
