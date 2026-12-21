//! Shop model (WooCommerce, only when the plugin reports it): products + orders lists, quick
//! edit bodies, order status pills and contact links. Pure logic, host-testable.
use serde_json::{json, Map, Value};

/// Order status filter chips (id as WooCommerce sends it, without `wc-`).
pub const ORDER_FILTERS: [&str; 6] = [
    "all",
    "pending",
    "processing",
    "on-hold",
    "completed",
    "cancelled",
];

/// Product stock filters: (id, plugin `stock` query value).
pub const STOCK_FILTERS: [(&str, &str); 4] = [
    ("all", ""),
    ("low", "low"),
    ("out", "outofstock"),
    ("in", "instock"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct ProductItem {
    pub id: u64,
    pub name: String,
    pub status: String,
    pub sku: String,
    pub price: String,
    pub regular_price: String,
    pub sale_price: String,
    pub manage_stock: bool,
    pub stock: Option<i64>,
    pub stock_status: String,
    pub image: String,
}

impl ProductItem {
    #[must_use]
    pub fn on_sale(&self) -> bool {
        !self.sale_price.is_empty()
    }
    /// Low stock = managed quantity of 1..=`limit`.
    #[must_use]
    pub fn is_low(&self, limit: i64) -> bool {
        self.manage_stock && self.stock.is_some_and(|s| s > 0 && s <= limit)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderItem {
    pub id: u64,
    pub number: String,
    pub status: String,
    pub total: String,
    pub currency: String,
    pub date: String,
    pub customer: String,
    pub items: u32,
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

/// Parse `GET wpyar/v1/products`; rows without id are dropped.
#[must_use]
pub fn parse_products(v: &Value) -> Page<ProductItem> {
    let items = v["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let id = p["id"].as_u64().filter(|i| *i > 0)?;
                    Some(ProductItem {
                        id,
                        name: s(p, "name"),
                        status: s(p, "status"),
                        sku: s(p, "sku"),
                        price: s(p, "price"),
                        regular_price: s(p, "regular_price"),
                        sale_price: s(p, "sale_price"),
                        manage_stock: p["manage_stock"].as_bool().unwrap_or(false),
                        stock: p["stock"].as_i64(),
                        stock_status: s(p, "stock_status"),
                        image: s(p, "image"),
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

/// Parse `GET wpyar/v1/orders`.
#[must_use]
pub fn parse_orders(v: &Value) -> Page<OrderItem> {
    let items = v["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|o| {
                    let id = o["id"].as_u64().filter(|i| *i > 0)?;
                    Some(OrderItem {
                        id,
                        number: s(o, "number"),
                        status: s(o, "status"),
                        total: s(o, "total"),
                        currency: s(o, "currency"),
                        date: s(o, "date"),
                        customer: s(o, "customer"),
                        items: u32::try_from(o["items"].as_u64().unwrap_or(0)).unwrap_or(0),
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

fn enc(x: &str) -> String {
    crate::posts::encode(x)
}

/// Path for the products list.
#[must_use]
pub fn products_path(search: &str, stock_filter: &str, page: u32) -> String {
    let mut q = format!("page={}", page.max(1));
    if !search.trim().is_empty() {
        q.push_str(&format!("&search={}", enc(search.trim())));
    }
    if let Some((_, v)) = STOCK_FILTERS
        .iter()
        .find(|(id, v)| *id == stock_filter && !v.is_empty())
    {
        q.push_str(&format!("&stock={v}"));
    }
    format!("wpyar/v1/products?{q}")
}

/// Path for the orders list; unknown filter ids fall back to all.
#[must_use]
pub fn orders_path(search: &str, status: &str, page: u32) -> String {
    let mut q = format!("page={}", page.max(1));
    if ORDER_FILTERS.contains(&status) && status != "all" {
        q.push_str(&format!("&status={status}"));
    }
    if !search.trim().is_empty() {
        q.push_str(&format!("&search={}", enc(search.trim())));
    }
    format!("wpyar/v1/orders?{q}")
}

/// Stock stepper: never below zero.
#[must_use]
pub fn step_stock(current: Option<i64>, delta: i64) -> i64 {
    (current.unwrap_or(0) + delta).max(0)
}

/// Normalise a typed price (Persian/Arabic digits, decimal comma or Arabic decimal mark) to
/// `1234.50`; `None` = invalid, empty string = clear (valid for sale price).
#[must_use]
pub fn clean_price(input: &str) -> Option<String> {
    let mut out = String::new();
    for c in input.trim().chars() {
        let d = match c {
            '\u{06F0}'..='\u{06F9}' => char::from(b'0' + u8::try_from(u32::from(c) - 0x06F0).ok()?),
            '\u{0660}'..='\u{0669}' => char::from(b'0' + u8::try_from(u32::from(c) - 0x0660).ok()?),
            '\u{066B}' | ',' | '.' => '.',
            ' ' | '\u{066C}' => continue,
            '0'..='9' => c,
            _ => return None,
        };
        out.push(d);
    }
    if out.matches('.').count() > 1 || out == "." {
        return None;
    }
    Some(out)
}

/// Body for `PUT products/{id}` containing only changed fields; `None` when nothing changed or a
/// price is invalid; sale above regular is rejected.
#[must_use]
pub fn product_update_body(
    old: &ProductItem,
    name: &str,
    regular: &str,
    sale: &str,
    stock: Option<i64>,
    in_stock: bool,
    publish: bool,
) -> Option<Value> {
    let reg = clean_price(regular)?;
    let sal = clean_price(sale)?;
    if let (Ok(r), Ok(x)) = (reg.parse::<f64>(), sal.parse::<f64>()) {
        if x > r {
            return None;
        }
    }
    let mut m = Map::new();
    if name.trim() != old.name {
        m.insert("name".into(), json!(name.trim()));
    }
    if reg != old.regular_price {
        m.insert("regular_price".into(), json!(reg));
    }
    if sal != old.sale_price {
        m.insert("sale_price".into(), json!(sal));
    }
    if old.manage_stock && stock != old.stock {
        m.insert("stock".into(), json!(stock.unwrap_or(0).max(0)));
    }
    let st = if in_stock { "instock" } else { "outofstock" };
    if st != old.stock_status {
        m.insert("stock_status".into(), json!(st));
    }
    let status = if publish { "publish" } else { "draft" };
    if status != old.status {
        m.insert("status".into(), json!(status));
    }
    if m.is_empty() {
        None
    } else {
        Some(Value::Object(m))
    }
}

/// Pill colour class for an order status.
#[must_use]
pub fn status_tone(status: &str) -> &'static str {
    match status {
        "completed" => "ok",
        "processing" => "info",
        "pending" | "on-hold" => "warn",
        "cancelled" | "failed" | "refunded" => "bad",
        _ => "neutral",
    }
}

/// `tel:` link from a phone number (digits and leading plus only); `None` when too short.
#[must_use]
pub fn tel_link(phone: &str) -> Option<String> {
    let d = digits_plus(phone)?;
    Some(format!("tel:{d}"))
}

/// WhatsApp link: international digits without `+` / `00`; a local leading `0` is replaced by
/// `default_cc` (e.g. `44`).
#[must_use]
pub fn whatsapp_link(phone: &str, default_cc: &str) -> Option<String> {
    let d = digits_plus(phone)?;
    let n = if let Some(r) = d.strip_prefix('+') {
        r.to_owned()
    } else if let Some(r) = d.strip_prefix("00") {
        r.to_owned()
    } else if let Some(r) = d.strip_prefix('0') {
        format!("{default_cc}{r}")
    } else {
        d
    };
    Some(format!("https://wa.me/{n}"))
}

/// `sms:` link; `None` when the number is too short.
#[must_use]
pub fn sms_link(phone: &str) -> Option<String> {
    let d = digits_plus(phone)?;
    Some(format!("sms:{d}"))
}

/// Telegram link by phone (`https://t.me/+98...`), same number rules as WhatsApp.
#[must_use]
pub fn telegram_link(phone: &str, default_cc: &str) -> Option<String> {
    let wa = whatsapp_link(phone, default_cc)?;
    Some(wa.replace("https://wa.me/", "https://t.me/+"))
}

fn digits_plus(phone: &str) -> Option<String> {
    let mut out = String::new();
    for c in phone.trim().chars() {
        match c {
            '0'..='9' => out.push(c),
            '\u{06F0}'..='\u{06F9}' => {
                out.push(char::from(b'0' + u8::try_from(u32::from(c) - 0x06F0).ok()?));
            }
            '+' if out.is_empty() => out.push(c),
            _ => {}
        }
    }
    (out.trim_start_matches('+').len() >= 5).then_some(out)
}

/// One order line.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderLine {
    pub name: String,
    pub quantity: u32,
    pub total: String,
}

/// Full order (`GET orders/{id}`).
#[derive(Debug, Clone, PartialEq)]
pub struct OrderDetail {
    pub head: OrderItem,
    pub lines: Vec<OrderLine>,
    pub payment: String,
    pub customer_note: String,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    /// Allowed statuses (id without `wc-`, label) in the order WooCommerce lists them.
    pub statuses: Vec<(String, String)>,
}

/// One order note.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderNote {
    pub note: String,
    pub customer_note: bool,
    pub author: String,
    pub date: String,
}

/// Parse `GET orders/{id}`; `None` without an id.
#[must_use]
pub fn parse_order_detail(v: &Value) -> Option<OrderDetail> {
    let id = v["id"].as_u64().filter(|i| *i > 0)?;
    let head = parse_orders(&json!({"items": [v]}))
        .items
        .into_iter()
        .next()?;
    debug_assert_eq!(head.id, id);
    let lines = v["lines"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|l| OrderLine {
                    name: s(l, "name"),
                    quantity: u32::try_from(l["quantity"].as_u64().unwrap_or(0)).unwrap_or(0),
                    total: s(l, "total"),
                })
                .collect()
        })
        .unwrap_or_default();
    let statuses = v["statuses"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, x)| (k.clone(), x.as_str().unwrap_or(k).to_owned()))
                .collect()
        })
        .unwrap_or_default();
    let b = &v["billing"];
    Some(OrderDetail {
        head,
        lines,
        payment: s(v, "payment_method"),
        customer_note: s(v, "customer_note"),
        name: s(b, "name"),
        email: s(b, "email"),
        phone: s(b, "phone"),
        address: s(b, "address").replace("<br/>", ", ").replace("<br>", ", "),
        statuses,
    })
}

/// Parse `GET orders/{id}/notes`.
#[must_use]
pub fn parse_notes(v: &Value) -> Vec<OrderNote> {
    v["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|n| OrderNote {
                    note: s(n, "note"),
                    customer_note: n["customer_note"].as_bool().unwrap_or(false),
                    author: s(n, "author"),
                    date: s(n, "date"),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Body for `POST orders/{id}/status`.
#[must_use]
pub fn status_body(status: &str) -> Value {
    json!({ "status": status })
}

/// Body for `POST orders/{id}/notes`; `None` for an empty note.
#[must_use]
pub fn note_body(text: &str, to_customer: bool) -> Option<Value> {
    let t = text.trim();
    (!t.is_empty()).then(|| json!({"note": t, "customer_note": to_customer}))
}

/// Body for `POST products` (a new product from a photo: name + optional price, created as a
/// draft by the plugin); `None` when the name is empty or the price invalid.
#[must_use]
pub fn new_product_body(name: &str, price: &str, image: u64) -> Option<Value> {
    let n = name.trim();
    if n.is_empty() {
        return None;
    }
    let p = clean_price(price)?;
    let mut m = Map::new();
    m.insert("name".into(), json!(n));
    if !p.is_empty() {
        m.insert("regular_price".into(), json!(p));
    }
    if image > 0 {
        m.insert("image_id".into(), json!(image));
    }
    Some(Value::Object(m))
}

/// Order status i18n key (`shop.os.<id>`).
#[must_use]
pub fn order_status_key(status: &str) -> String {
    format!("shop.os.{status}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> ProductItem {
        parse_products(
            &json!({"items":[{"id":7,"name":"Mug","status":"publish","sku":"M1",
            "regular_price":"10.00","sale_price":"","price":"10.00","manage_stock":true,"stock":4,
            "stock_status":"instock","image":""}],"total":1}),
        )
        .items
        .remove(0)
    }

    #[test]
    fn parses_products_and_drops_bad_rows() {
        let v = json!({"items":[{"id":0,"name":"x"},{"id":3,"name":"A","stock":null,"price":12}],"total":9});
        let pg = parse_products(&v);
        assert_eq!(pg.items.len(), 1);
        assert_eq!(pg.total, 9);
        assert_eq!(pg.items[0].price, "12");
        assert_eq!(pg.items[0].stock, None);
    }

    #[test]
    fn parses_orders() {
        let v = json!({"items":[{"id":5,"number":"5","status":"processing","total":"20.00",
            "currency":"GBP","date":"2026-12-01T10:00:00+00:00","customer":"Ann B","items":3}],"total":1});
        let o = &parse_orders(&v).items[0];
        assert_eq!(o.customer, "Ann B");
        assert_eq!(o.items, 3);
        assert!(parse_orders(&json!({})).items.is_empty());
    }

    #[test]
    fn paths() {
        assert_eq!(
            products_path(" a b ", "low", 0),
            "wpyar/v1/products?page=1&search=a%20b&stock=low"
        );
        assert_eq!(products_path("", "all", 2), "wpyar/v1/products?page=2");
        assert_eq!(
            orders_path("", "on-hold", 1),
            "wpyar/v1/orders?page=1&status=on-hold"
        );
        assert_eq!(orders_path("", "bogus", 1), "wpyar/v1/orders?page=1");
    }

    #[test]
    fn stock_never_negative() {
        assert_eq!(step_stock(Some(1), -5), 0);
        assert_eq!(step_stock(None, 1), 1);
    }

    #[test]
    fn prices_normalise() {
        assert_eq!(
            clean_price("\u{06F1}\u{06F2}\u{066B}\u{06F5}\u{06F0}").as_deref(),
            Some("12.50")
        );
        assert_eq!(clean_price("1,5").as_deref(), Some("1.5"));
        assert_eq!(clean_price("").as_deref(), Some(""));
        assert_eq!(clean_price("1.2.3"), None);
        assert_eq!(clean_price("abc"), None);
    }

    #[test]
    fn update_body_only_changes() {
        let o = p();
        assert!(product_update_body(&o, "Mug", "10.00", "", Some(4), true, true).is_none());
        let b = product_update_body(&o, "Mug", "12", "9", Some(2), false, false).unwrap();
        assert_eq!(b["regular_price"], "12");
        assert_eq!(b["sale_price"], "9");
        assert_eq!(b["stock"], 2);
        assert_eq!(b["stock_status"], "outofstock");
        assert_eq!(b["status"], "draft");
        assert!(b.get("name").is_none());
    }

    #[test]
    fn update_rejects_bad_sale() {
        let o = p();
        assert!(product_update_body(&o, "Mug", "10", "11", Some(4), true, true).is_none());
        assert!(product_update_body(&o, "Mug", "x", "", Some(4), true, true).is_none());
    }

    #[test]
    fn low_stock_and_sale() {
        let mut o = p();
        assert!(o.is_low(5));
        assert!(!o.is_low(3));
        o.sale_price = "8".into();
        assert!(o.on_sale());
    }

    #[test]
    fn tones() {
        assert_eq!(status_tone("completed"), "ok");
        assert_eq!(status_tone("on-hold"), "warn");
        assert_eq!(status_tone("refunded"), "bad");
        assert_eq!(status_tone("weird"), "neutral");
    }

    #[test]
    fn contact_links() {
        assert_eq!(
            tel_link("+44 7700 900123").as_deref(),
            Some("tel:+447700900123")
        );
        assert_eq!(tel_link("12"), None);
        assert_eq!(
            whatsapp_link("07700 900123", "44").as_deref(),
            Some("https://wa.me/447700900123")
        );
        assert_eq!(
            whatsapp_link("+98 912 111 2233", "44").as_deref(),
            Some("https://wa.me/989121112233")
        );
        assert_eq!(
            whatsapp_link("0098 912 1112233", "44").as_deref(),
            Some("https://wa.me/989121112233")
        );
    }
    #[test]
    fn sms_and_telegram_links() {
        assert_eq!(
            sms_link("0912 111 2233").as_deref(),
            Some("sms:09121112233")
        );
        assert_eq!(sms_link("1"), None);
        assert_eq!(
            telegram_link("0912 111 2233", "98").as_deref(),
            Some("https://t.me/+989121112233")
        );
    }
    #[test]
    fn order_detail_and_notes() {
        let v = json!({"id": 7, "number": "7", "status": "processing", "total": "90", "currency": "GBP",
            "lines": [{"name": "Pipe", "quantity": 2, "total": "40"}],
            "payment_method": "Card", "customer_note": "Ring bell",
            "billing": {"name": "Ann Lee", "email": "a@x.co", "phone": "07123 456789", "address": "1 High St<br/>Brighton"},
            "statuses": {"pending": "Pending payment", "completed": "Completed"}});
        let d = parse_order_detail(&v).unwrap();
        assert_eq!(d.head.id, 7);
        assert_eq!(d.lines[0].quantity, 2);
        assert_eq!(d.address, "1 High St, Brighton");
        assert_eq!(d.statuses.len(), 2);
        assert!(parse_order_detail(&json!({})).is_none());
        let n = parse_notes(
            &json!({"items": [{"note": "Hi", "customer_note": true, "author": "system"}]}),
        );
        assert!(n[0].customer_note);
    }
    #[test]
    fn note_status_and_new_product_bodies() {
        assert_eq!(status_body("completed")["status"], "completed");
        assert!(note_body("  ", false).is_none());
        assert_eq!(note_body(" hi ", true).unwrap()["note"], "hi");
        let b = new_product_body(" Tap ", "۱۲٫۵", 9).unwrap();
        assert_eq!(
            (b["name"].as_str(), b["regular_price"].as_str()),
            (Some("Tap"), Some("12.5"))
        );
        assert!(new_product_body("", "1", 0).is_none());
        assert!(new_product_body("x", "abc", 0).is_none());
        assert!(new_product_body("x", "", 0)
            .unwrap()
            .get("regular_price")
            .is_none());
    }
}
