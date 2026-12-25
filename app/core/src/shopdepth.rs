//! WooCommerce depth models: variations, categories, customers, coupons, reports and the extra
//! product / order fields. Pure logic, host-testable.
use serde_json::{json, Map, Value};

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

fn items(v: &Value) -> Vec<&Value> {
    v["items"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

fn enc(x: &str) -> String {
    crate::posts::encode(x)
}

fn n32(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap_or(0)).unwrap_or(0)
}

/// Sales report periods.
pub const PERIODS: [&str; 3] = ["day", "week", "month"];

/// Product category chip.
#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub id: u64,
    pub name: String,
    pub count: u32,
    /// Parent category id, 0 for a top-level one.
    pub parent: u64,
}

/// Parse `GET products/categories`.
#[must_use]
pub fn parse_categories(v: &Value) -> Vec<Category> {
    items(v)
        .into_iter()
        .filter_map(|c| {
            let id = c["id"].as_u64().filter(|i| *i > 0)?;
            Some(Category {
                id,
                name: s(c, "name"),
                count: n32(&c["count"]),
                parent: c["parent"].as_u64().unwrap_or(0),
            })
        })
        .collect()
}

/// Categories as a tree, flattened depth-first: `(category, depth)`, children under their
/// parent in name order. A category whose parent is missing (or a loop) shows at the top.
pub fn category_tree(all: &[Category]) -> Vec<(Category, usize)> {
    let ids: std::collections::HashSet<u64> = all.iter().map(|c| c.id).collect();
    let mut out = Vec::with_capacity(all.len());
    let mut seen = std::collections::HashSet::new();
    fn walk(
        all: &[Category],
        parent: u64,
        depth: usize,
        out: &mut Vec<(Category, usize)>,
        seen: &mut std::collections::HashSet<u64>,
    ) {
        let mut kids: Vec<&Category> = all.iter().filter(|c| c.parent == parent && c.id != parent).collect();
        kids.sort_by_key(|c| c.name.to_lowercase());
        for c in kids {
            if seen.insert(c.id) {
                out.push((c.clone(), depth));
                walk(all, c.id, depth + 1, out, seen);
            }
        }
    }
    walk(all, 0, 0, &mut out, &mut seen);
    // Orphans (parent not in the list) and anything caught in a loop become roots.
    for c in all {
        if !seen.contains(&c.id) && (!ids.contains(&c.parent) || c.parent == c.id) {
            seen.insert(c.id);
            out.push((c.clone(), 0));
            walk(all, c.id, 1, &mut out, &mut seen);
        }
    }
    for c in all {
        if seen.insert(c.id) {
            out.push((c.clone(), 0));
        }
    }
    out
}

/// Extra product fields from `GET products/{id}`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProductFull {
    pub kind: String,
    pub content: String,
    pub categories: Vec<u64>,
}

/// Parse the depth fields of one product.
#[must_use]
pub fn parse_product_full(v: &Value) -> ProductFull {
    ProductFull {
        kind: s(v, "type"),
        content: s(v, "content"),
        categories: v["categories"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default(),
    }
}

/// Merge the description / category changes into a base update body (from
/// `shop::product_update_body`, may be `None`). `None` when nothing changed at all.
#[must_use]
pub fn merge_full_body(
    base: Option<Value>,
    old: &ProductFull,
    content: &str,
    categories: &[u64],
) -> Option<Value> {
    let mut m: Map<String, Value> = match base {
        Some(Value::Object(o)) => o,
        _ => Map::new(),
    };
    if content.trim() != old.content.trim() {
        m.insert("content".into(), json!(content.trim()));
    }
    let mut a: Vec<u64> = categories.to_vec();
    let mut b: Vec<u64> = old.categories.clone();
    a.sort_unstable();
    b.sort_unstable();
    if a != b {
        m.insert("categories".into(), json!(a));
    }
    if m.is_empty() {
        None
    } else {
        Some(Value::Object(m))
    }
}

/// Toggle a category id in a selection.
#[must_use]
pub fn toggle_id(list: &[u64], id: u64) -> Vec<u64> {
    if list.contains(&id) {
        list.iter().copied().filter(|x| *x != id).collect()
    } else {
        let mut n = list.to_vec();
        n.push(id);
        n
    }
}

/// One variation row.
#[derive(Debug, Clone, PartialEq)]
pub struct Variation {
    pub id: u64,
    pub name: String,
    pub sku: String,
    pub regular_price: String,
    pub sale_price: String,
    pub manage_stock: bool,
    pub stock: Option<i64>,
    pub stock_status: String,
}

/// Path `GET products/{id}/variations`.
#[must_use]
pub fn variations_path(product: u64) -> String {
    format!("wpyar/v1/products/{product}/variations")
}

/// Path `PUT variations/{id}`.
#[must_use]
pub fn variation_path(id: u64) -> String {
    format!("wpyar/v1/variations/{id}")
}

/// Parse the variations list.
#[must_use]
pub fn parse_variations(v: &Value) -> Vec<Variation> {
    items(v)
        .into_iter()
        .filter_map(|x| {
            let id = x["id"].as_u64().filter(|i| *i > 0)?;
            Some(Variation {
                id,
                name: s(x, "name"),
                sku: s(x, "sku"),
                regular_price: s(x, "regular_price"),
                sale_price: s(x, "sale_price"),
                manage_stock: x["manage_stock"].as_bool().unwrap_or(false),
                stock: x["stock"].as_i64(),
                stock_status: s(x, "stock_status"),
            })
        })
        .collect()
}

/// Body for `PUT variations/{id}` with changed fields only; `None` when nothing changed or a
/// price is invalid (sale above regular is rejected).
#[must_use]
pub fn variation_body(
    old: &Variation,
    regular: &str,
    sale: &str,
    stock: Option<i64>,
    in_stock: bool,
) -> Option<Value> {
    let reg = crate::shop::clean_price(regular)?;
    let sal = crate::shop::clean_price(sale)?;
    if let (Ok(r), Ok(x)) = (reg.parse::<f64>(), sal.parse::<f64>()) {
        if x > r {
            return None;
        }
    }
    let mut m = Map::new();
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
    if m.is_empty() {
        None
    } else {
        Some(Value::Object(m))
    }
}

/// Customer list row.
#[derive(Debug, Clone, PartialEq)]
pub struct Customer {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub orders: u32,
    pub total_spent: String,
    /// Shop currency code; empty when an older plugin does not send it.
    pub currency: String,
}

/// One page of customers.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomerPage {
    pub items: Vec<Customer>,
    pub total: u32,
}

/// Parse `GET customers`.
#[must_use]
pub fn parse_customers(v: &Value) -> CustomerPage {
    let list = items(v)
        .into_iter()
        .filter_map(|c| {
            let id = c["id"].as_u64().filter(|i| *i > 0)?;
            Some(Customer {
                id,
                name: s(c, "name"),
                email: s(c, "email"),
                phone: s(c, "phone"),
                orders: n32(&c["orders"]),
                total_spent: s(c, "total_spent"),
                currency: s(c, "currency"),
            })
        })
        .collect();
    CustomerPage {
        items: list,
        total: total(v),
    }
}

/// Path for the customers list.
#[must_use]
pub fn customers_path(search: &str, page: u32) -> String {
    let mut p = format!("wpyar/v1/customers?page={}", page.max(1));
    if !search.trim().is_empty() {
        p.push_str("&search=");
        p.push_str(&enc(search.trim()));
    }
    p
}

/// Path for one customer.
#[must_use]
pub fn customer_path(id: u64) -> String {
    format!("wpyar/v1/customers/{id}")
}

/// Customer detail: the list fields plus addresses and the latest orders.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomerDetail {
    pub head: Customer,
    pub billing: String,
    pub shipping: String,
    /// (order id, number, status, total)
    pub recent: Vec<(u64, String, String, String)>,
}

/// Parse `GET customers/{id}`.
#[must_use]
pub fn parse_customer(v: &Value) -> Option<CustomerDetail> {
    let head = parse_customers(&json!({"items": [v]}))
        .items
        .into_iter()
        .next()?;
    let phone = if head.phone.is_empty() {
        s(&v["billing"], "phone")
    } else {
        head.phone.clone()
    };
    let recent = v["orders"]
        .as_array()
        .or_else(|| v["recent_orders"].as_array())
        .map(|a| {
            a.iter()
                .map(|o| {
                    (
                        o["id"].as_u64().unwrap_or(0),
                        s(o, "number"),
                        s(o, "status"),
                        s(o, "total"),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    Some(CustomerDetail {
        head: Customer { phone, ..head },
        billing: s(&v["billing"], "address"),
        shipping: s(&v["shipping"], "address"),
        recent,
    })
}

/// Coupon row.
#[derive(Debug, Clone, PartialEq)]
pub struct Coupon {
    pub id: u64,
    pub code: String,
    pub kind: String,
    pub amount: String,
    pub expires: String,
    pub usage_count: u32,
    pub usage_limit: u32,
}

/// Parse `GET coupons`; returns rows and the total.
#[must_use]
pub fn parse_coupons(v: &Value) -> (Vec<Coupon>, u32) {
    let list = items(v)
        .into_iter()
        .filter_map(|c| {
            let id = c["id"].as_u64().filter(|i| *i > 0)?;
            Some(Coupon {
                id,
                code: s(c, "code"),
                kind: s(c, "type"),
                amount: s(c, "amount"),
                expires: s(c, "expires"),
                usage_count: n32(&c["usage_count"]),
                usage_limit: n32(&c["usage_limit"]),
            })
        })
        .collect();
    (list, total(v))
}

/// Coupon kinds accepted by the plugin.
pub const COUPON_KINDS: [&str; 3] = ["percent", "fixed_cart", "fixed_product"];

/// Body for `POST coupons`. `None` for an empty code, a bad amount (not > 0, percent over 100)
/// or a malformed expiry date (empty is allowed).
#[must_use]
pub fn coupon_body(
    code: &str,
    kind: &str,
    amount: &str,
    expires: &str,
    free_shipping: bool,
) -> Option<Value> {
    let code = code.trim();
    if code.is_empty() || !COUPON_KINDS.contains(&kind) {
        return None;
    }
    let amt = crate::shop::clean_price(amount).filter(|a| !a.is_empty())?;
    let n: f64 = amt.parse().ok()?;
    if n <= 0.0 || (kind == "percent" && n > 100.0) {
        return None;
    }
    let ex = expires.trim();
    if !ex.is_empty() && !valid_date(ex) {
        return None;
    }
    let mut m = Map::new();
    m.insert("code".into(), json!(code));
    m.insert("type".into(), json!(kind));
    m.insert("amount".into(), json!(amt));
    if !ex.is_empty() {
        m.insert("expires".into(), json!(ex));
    }
    if free_shipping {
        m.insert("free_shipping".into(), json!(true));
    }
    Some(Value::Object(m))
}

fn valid_date(d: &str) -> bool {
    let p: Vec<&str> = d.split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
        return false;
    }
    match (
        p[0].parse::<u32>(),
        p[1].parse::<u32>(),
        p[2].parse::<u32>(),
    ) {
        (Ok(y), Ok(m), Ok(dd)) => {
            let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
            let last = match m {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                2 => 28 + u32::from(leap),
                _ => 0,
            };
            (1..=last).contains(&dd)
        }
        _ => false,
    }
}

/// One bar of the sales chart.
#[derive(Debug, Clone, PartialEq)]
pub struct SalesPoint {
    pub date: String,
    pub total: f64,
    pub orders: u32,
}

/// Sales report.
#[derive(Debug, Clone, PartialEq)]
pub struct SalesReport {
    pub currency: String,
    pub total: f64,
    pub orders: u32,
    pub points: Vec<SalesPoint>,
}

fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(x) => x.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Path `GET reports/sales`; an unknown period falls back to `week`.
#[must_use]
pub fn sales_path(period: &str) -> String {
    let p = if PERIODS.contains(&period) {
        period
    } else {
        "week"
    };
    format!("wpyar/v1/reports/sales?period={p}")
}

/// Parse `GET reports/sales`.
#[must_use]
pub fn parse_sales(v: &Value) -> SalesReport {
    SalesReport {
        currency: s(v, "currency"),
        total: num(&v["total"]),
        orders: n32(&v["orders"]),
        points: items(v)
            .into_iter()
            .map(|p| SalesPoint {
                date: s(p, "date"),
                total: num(&p["total"]),
                orders: n32(&p["orders"]),
            })
            .collect(),
    }
}

/// Bar heights in percent (0..=100) scaled to the biggest value; empty or all-zero -> zeros.
#[must_use]
pub fn bar_heights(points: &[SalesPoint]) -> Vec<u32> {
    let max = points.iter().map(|p| p.total).fold(0.0_f64, f64::max);
    points
        .iter()
        .map(|p| {
            if max <= 0.0 || p.total <= 0.0 {
                0
            } else {
                let pct = (p.total / max * 100.0).round().clamp(1.0, 100.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let r = pct as u32;
                r
            }
        })
        .collect()
}

/// Top product row.
#[derive(Debug, Clone, PartialEq)]
pub struct TopProduct {
    pub id: u64,
    pub name: String,
    pub quantity: u32,
    pub revenue: f64,
}

/// Path `GET reports/top-products`.
#[must_use]
pub fn top_path(days: u32) -> String {
    format!("wpyar/v1/reports/top-products?days={}", days.clamp(1, 365))
}

/// Parse `GET reports/top-products`.
#[must_use]
pub fn parse_top(v: &Value) -> Vec<TopProduct> {
    items(v)
        .into_iter()
        .map(|p| TopProduct {
            id: p["id"].as_u64().unwrap_or(0),
            name: s(p, "name"),
            quantity: n32(&p["quantity"]),
            revenue: num(&p["revenue"]),
        })
        .collect()
}

/// Shipping and totals of an order (`GET orders/{id}` extra fields).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OrderExtra {
    pub ship_name: String,
    pub ship_phone: String,
    pub ship_address: String,
    pub ship_total: String,
    pub methods: String,
    pub discount: String,
    pub tax: String,
}

/// Parse the extra order fields; all empty when absent.
#[must_use]
pub fn parse_order_extra(v: &Value) -> OrderExtra {
    let sh = &v["shipping"];
    let methods = sh["methods"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    OrderExtra {
        ship_name: s(sh, "name"),
        ship_phone: s(sh, "phone"),
        ship_address: s(sh, "address"),
        ship_total: s(sh, "total"),
        methods,
        discount: s(v, "discount"),
        tax: s(v, "tax"),
    }
}

/// One entry of the manual USD rate log.
#[derive(Debug, Clone, PartialEq)]
pub struct FxEntry {
    pub t: String,
    pub rate: f64,
    pub updated: u32,
}

/// `GET /fx`: the manual USD rate, its rounding step, log and linked-product count.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fx {
    pub rate: f64,
    pub round: u64,
    pub shop: String,
    pub linked: u32,
    pub log: Vec<FxEntry>,
}

/// Path of the USD rate endpoint.
pub const FX_PATH: &str = "wpyar/v1/fx";

/// Rounding steps offered for repriced products (0 = keep cents).
pub const FX_ROUNDS: [u64; 5] = [0, 1, 100, 1000, 10000];

/// Parse `GET /fx` (and the `POST /fx` reply, which has the same shape).
#[must_use]
pub fn parse_fx(v: &Value) -> Fx {
    Fx {
        rate: num(&v["rate"]),
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        round: num(&v["round"]).max(0.0) as u64,
        shop: s(v, "shop"),
        linked: n32(&v["linked"]),
        log: v["log"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|e| FxEntry { t: s(e, "t"), rate: num(&e["rate"]), updated: n32(&e["updated"]) })
                    .filter(|e| e.rate > 0.0)
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// Body of `POST /fx`; `None` when the typed rate is not a positive number.
/// Accepts Persian/Arabic digits and thousands separators.
#[must_use]
pub fn fx_body(rate: &str, round: u64, apply: bool, link_all: bool) -> Option<Value> {
    let clean: String = rate
        .chars()
        .filter_map(|c| match c {
            '۰'..='۹' => char::from_digit(c as u32 - '۰' as u32, 10),
            '٠'..='٩' => char::from_digit(c as u32 - '٠' as u32, 10),
            '٫' | '.' => Some('.'),
            ',' | '٬' | '،' | ' ' => None,
            c => Some(c),
        })
        .collect();
    let r: f64 = clean.parse().ok().filter(|r: &f64| r.is_finite() && *r > 0.0)?;
    Some(serde_json::json!({ "rate": r, "round": round, "apply": apply, "link_all": link_all }))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_date_is_a_real_calendar_day() {
        assert!(valid_date("2026-12-31"));
        assert!(valid_date("2028-02-29"));
        assert!(!valid_date("2027-02-29"));
        assert!(!valid_date("2026-02-30"));
        assert!(!valid_date("2026-04-31"));
        assert!(!valid_date("2026-13-01"));
        assert!(!valid_date("2026-00-10"));
        assert!(!valid_date("2026-1-10"));
    }

    #[test]
    fn categories_and_full() {
        let c = parse_categories(
            &json!({"items":[{"id":3,"name":"Taps","count":4},{"id":0,"name":"x"}]}),
        );
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].count, 4);
        let f = parse_product_full(&json!({"type":"variable","content":"hi","categories":[3,5]}));
        assert_eq!(f.kind, "variable");
        assert_eq!(f.categories, vec![3, 5]);
    }

    #[test]
    fn merge_body() {
        let old = ProductFull {
            kind: "simple".into(),
            content: "a".into(),
            categories: vec![1, 2],
        };
        assert!(merge_full_body(None, &old, "a ", &[2, 1]).is_none());
        let b = merge_full_body(None, &old, "b", &[1, 2, 3]).unwrap();
        assert_eq!(b["content"], "b");
        assert_eq!(b["categories"], json!([1, 2, 3]));
        let b2 = merge_full_body(Some(json!({"name":"N"})), &old, "a", &[1, 2]).unwrap();
        assert_eq!(b2["name"], "N");
        assert!(b2.get("content").is_none());
        assert_eq!(toggle_id(&[1, 2], 2), vec![1]);
        assert_eq!(toggle_id(&[1], 4), vec![1, 4]);
    }

    fn var() -> Variation {
        Variation {
            id: 9,
            name: "Red".into(),
            sku: String::new(),
            regular_price: "10".into(),
            sale_price: String::new(),
            manage_stock: true,
            stock: Some(5),
            stock_status: "instock".into(),
        }
    }

    #[test]
    fn variations() {
        let p = parse_variations(
            &json!({"items":[{"id":9,"name":"Red","regular_price":"10","manage_stock":true,"stock":5,"stock_status":"instock"}]}),
        );
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].stock, Some(5));
        assert!(variation_body(&var(), "10", "", Some(5), true).is_none());
        let b = variation_body(&var(), "12", "9", Some(7), false).unwrap();
        assert_eq!(b["regular_price"], "12");
        assert_eq!(b["sale_price"], "9");
        assert_eq!(b["stock"], 7);
        assert_eq!(b["stock_status"], "outofstock");
        assert!(variation_body(&var(), "10", "11", Some(5), true).is_none());
        assert!(variation_body(&var(), "abc", "", Some(5), true).is_none());
        assert_eq!(variations_path(4), "wpyar/v1/products/4/variations");
    }

    #[test]
    fn customers() {
        let p = parse_customers(
            &json!({"items":[{"id":2,"name":"Ann","email":"a@x.co","phone":"0712","orders":3,"total_spent":"120.50"}],"total":7}),
        );
        assert_eq!(p.total, 7);
        assert_eq!(p.items[0].orders, 3);
        assert_eq!(
            customers_path(" a b ", 2),
            "wpyar/v1/customers?page=2&search=a%20b"
        );
        assert_eq!(customers_path("", 0), "wpyar/v1/customers?page=1");
        let d = parse_customer(&json!({"id":2,"name":"Ann","billing":{"address":"1 High St","phone":"0799"},"shipping":{"address":"2 Low St"},"orders":[{"id":5,"number":"5","status":"completed","total":"20"}]})).unwrap();
        assert_eq!(d.head.phone, "0799");
        assert_eq!(d.billing, "1 High St");
        assert_eq!(d.recent.len(), 1);
        assert!(parse_customer(&json!({"name":"x"})).is_none());
    }

    #[test]
    fn coupons() {
        let (l, t) = parse_coupons(
            &json!({"items":[{"id":1,"code":"SAVE","type":"percent","amount":"10","usage_count":2,"usage_limit":5}],"total":1}),
        );
        assert_eq!((l.len(), t), (1, 1));
        assert_eq!(l[0].usage_limit, 5);
        let b = coupon_body(" SAVE10 ", "percent", "10", "2027-01-31", true).unwrap();
        assert_eq!(b["code"], "SAVE10");
        assert_eq!(b["free_shipping"], true);
        assert!(coupon_body("", "percent", "10", "", false).is_none());
        assert!(coupon_body("A", "percent", "101", "", false).is_none());
        assert!(coupon_body("A", "fixed_cart", "0", "", false).is_none());
        assert!(coupon_body("A", "bogus", "5", "", false).is_none());
        assert!(coupon_body("A", "fixed_cart", "5", "31/01/2027", false).is_none());
        assert!(coupon_body("A", "fixed_cart", "5", "2027-13-01", false).is_none());
        assert!(coupon_body("A", "fixed_cart", "5", "", false)
            .unwrap()
            .get("expires")
            .is_none());
    }

    #[test]
    fn reports() {
        let r = parse_sales(
            &json!({"currency":"GBP","total":"150.5","orders":4,"items":[{"date":"2026-12-01","total":100,"orders":2},{"date":"2026-12-02","total":"50.5","orders":2}]}),
        );
        assert_eq!(r.points.len(), 2);
        assert!((r.total - 150.5).abs() < 1e-9);
        assert_eq!(bar_heights(&r.points), vec![100, 51]);
        assert_eq!(bar_heights(&[]), Vec::<u32>::new());
        let z = [SalesPoint {
            date: String::new(),
            total: 0.0,
            orders: 0,
        }];
        assert_eq!(bar_heights(&z), vec![0]);
        assert_eq!(sales_path("month"), "wpyar/v1/reports/sales?period=month");
        assert_eq!(sales_path("x"), "wpyar/v1/reports/sales?period=week");
        assert_eq!(top_path(0), "wpyar/v1/reports/top-products?days=1");
        let t = parse_top(&json!({"items":[{"id":1,"name":"Tap","quantity":3,"revenue":"30"}]}));
        assert_eq!(t[0].quantity, 3);
    }

    #[test]
    fn order_extra() {
        let e = parse_order_extra(
            &json!({"discount":"5.00","tax":"2","shipping":{"name":"Ann","phone":"07","address":"1 St","total":"4","methods":["Flat rate","Express"]}}),
        );
        assert_eq!(e.methods, "Flat rate, Express");
        assert_eq!(e.discount, "5.00");
        assert_eq!(parse_order_extra(&json!({})), OrderExtra::default());
    }

    #[test]
    fn category_tree_nests_and_survives_bad_parents() {
        let c = |id, name: &str, parent| Category { id, name: name.into(), count: 0, parent };
        let all = vec![c(5, "Taps", 3), c(3, "Plumbing", 0), c(4, "Heating", 0), c(9, "Lost", 77), c(7, "A", 8), c(8, "B", 7)];
        let t: Vec<(u64, usize)> = category_tree(&all).into_iter().map(|(c, d)| (c.id, d)).collect();
        assert_eq!(&t[..3], &[(4, 0), (3, 0), (5, 1)]);
        assert!(t.contains(&(9, 0)));
        assert_eq!(t.len(), all.len(), "every category shown once, loops included");
        assert_eq!(parse_categories(&json!({"items":[{"id":2,"name":"x","parent":1}]}))[0].parent, 1);
    }

    #[test]
    fn fx_parse_and_body() {
        let v = serde_json::json!({"rate":"95000","round":1000,"shop":"IRT","linked":3,
            "log":[{"t":"2026-12-01T10:00:00+00:00","rate":90000,"updated":2},{"t":"x","rate":0}]});
        let f = parse_fx(&v);
        assert_eq!((f.rate, f.round, f.linked, f.shop.as_str()), (95000.0, 1000, 3, "IRT"));
        assert_eq!(f.log.len(), 1);
        assert_eq!(parse_fx(&serde_json::json!({})), Fx::default());
        let b = fx_body("۹۵,۵۰۰", 1000, true, false).unwrap();
        assert_eq!(b["rate"], 95500.0);
        assert_eq!(b["apply"], true);
        assert!(fx_body("0", 0, false, false).is_none());
        assert!(fx_body("abc", 0, false, false).is_none());
        assert!(fx_body("-5", 0, false, false).is_none());
    }
}
