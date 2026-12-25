//! Shop depth screens (WooCommerce): customers, coupons, sales reports, and the product extras
//! (description, categories, variations) used by the product editor.
use crate::dashboard::demo_requested;
use crate::fmt::{date as day, money, num};
use crate::icons::Icon;
use crate::lists::{state_view, Shell};
use leptos::prelude::*;
use serde_json::{json, Value};
use wpyar_core::i18n::{t, Lang};
use wpyar_core::shop;
use wpyar_core::shopdepth::{self as sd, Category, Coupon, Customer, ProductFull, Variation};

const DEMO_CATEGORIES: &str = r#"{"items":[{"id":3,"name":"Plumbing","parent":0,"count":12},{"id":4,"name":"Heating","parent":0,"count":8},{"id":5,"name":"Tools","parent":0,"count":5}]}"#;
const DEMO_PRODUCT_FULL: &str = r#"{"id":32,"type":"variable","content":"Brass pressure relief valve for sealed heating systems. Fits 15mm pipe.","categories":[3,4]}"#;
const DEMO_VARIATIONS: &str = r#"{"items":[
{"id":321,"name":"Size: 15mm","sku":"BV-15","status":"publish","price":"19","regular_price":"24","sale_price":"19","manage_stock":true,"stock":12,"stock_status":"instock"},
{"id":322,"name":"Size: 22mm","sku":"BV-22","status":"publish","price":"29","regular_price":"29","sale_price":"","manage_stock":true,"stock":0,"stock_status":"outofstock"},
{"id":323,"name":"Size: 28mm","sku":"BV-28","status":"publish","price":"39","regular_price":"39","sale_price":"","manage_stock":false,"stock":null,"stock_status":"instock"}]}"#;
const DEMO_CUSTOMERS: &str = r#"{"items":[
{"id":11,"name":"Ann Lee","email":"ann@example.com","phone":"07123 456789","orders":6,"currency":"GBP","total_spent":"842.50","registered":"2026-03-02"},
{"id":12,"name":"Sam Brown","email":"sam@example.com","phone":"07700 900123","orders":3,"currency":"GBP","total_spent":"214.00","registered":"2026-05-19"},
{"id":13,"name":"Mia Clark","email":"mia@example.com","phone":"","orders":1,"currency":"GBP","total_spent":"19.00","registered":"2026-11-30"},
{"id":14,"name":"Joe Hall","email":"joe@example.com","phone":"07911 123456","orders":2,"currency":"GBP","total_spent":"126.00","registered":"2026-09-08"}],"total":4}"#;
const DEMO_CUSTOMER: &str = r#"{"id":11,"name":"Ann Lee","email":"ann@example.com","phone":"07123 456789","orders":6,"currency":"GBP","total_spent":"842.50","registered":"2026-03-02",
"billing":{"address":"12 High Street<br/>Brighton BN1 1AA","phone":"07123 456789"},"shipping":{"address":"12 High Street<br/>Brighton BN1 1AA"},
"orders_recent":[{"id":101,"number":"101","status":"processing","total":"128.50"},{"id":88,"number":"88","status":"completed","total":"54.00"}]}"#;
const DEMO_COUPONS: &str = r#"{"items":[
{"id":51,"code":"WINTER10","type":"percent","amount":"10","expires":"2027-01-31","usage_count":14,"usage_limit":100,"free_shipping":false,"min_amount":""},
{"id":52,"code":"FREESHIP","type":"fixed_cart","amount":"5","expires":"","usage_count":3,"usage_limit":0,"free_shipping":true,"min_amount":"40"}],"total":2}"#;
const DEMO_SALES: &str = r#"{"period":"week","currency":"GBP","total":"1284.50","orders":23,"items":[
{"date":"2026-12-13","total":120,"orders":2},{"date":"2026-12-14","total":260.5,"orders":4},{"date":"2026-12-15","total":95,"orders":2},
{"date":"2026-12-16","total":340,"orders":6},{"date":"2026-12-17","total":0,"orders":0},{"date":"2026-12-18","total":210,"orders":4},{"date":"2026-12-19","total":259,"orders":5}]}"#;
const DEMO_TOP: &str = r#"{"days":30,"currency":"GBP","items":[
{"id":31,"name":"Copper pipe 15mm","quantity":48,"revenue":408},{"id":32,"name":"Boiler pressure valve","quantity":21,"revenue":399},{"id":33,"name":"Drain rod set","quantity":9,"revenue":315}]}"#;

const DEMO_FX: &str = r#"{"currency":"USD","shop":"IRT","rate":71500,"round":1000,"linked":42,"log":[
{"t":"2026-12-01","rate":64800,"updated":40},{"t":"2026-12-06","rate":66200,"updated":41},{"t":"2026-12-11","rate":65900,"updated":41},
{"t":"2026-12-16","rate":68400,"updated":42},{"t":"2026-12-21","rate":70100,"updated":42},{"t":"2026-12-25","rate":71500,"updated":42}]}"#;

#[derive(Clone, Copy, PartialEq)]
enum St {
    Loading,
    Ok,
    Failed,
}

fn demo(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

/// GET `path` (or the demo payload) into `ok`; stale answers are dropped by ticket `key`.
fn load(
    key: &'static str,
    path: String,
    demo_src: &'static str,
    st: RwSignal<St>,
    err: RwSignal<String>,
    ok: impl Fn(&Value) + 'static,
) {
    if demo_requested() {
        ok(&demo(demo_src));
        st.set(St::Ok);
        return;
    }
    st.set(St::Loading);
    let tk = crate::live::ticket(key);
    leptos::task::spawn_local(async move {
        let res = crate::ipc::invoke("api_get", json!({ "path": path })).await;
        if !crate::live::is_current(key, tk) {
            return;
        }
        match res {
            Ok(v) => {
                ok(&v["data"]);
                st.set(St::Ok);
            }
            Err(k) => {
                err.set(k);
                st.set(St::Failed);
            }
        }
    });
}

fn back_button(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    view! {
        <button class="wy-btn wy-btn--plain" on:click=move |_| back.run(())>
            <Icon name="chevl" class="wy-ic--sm" />{move || t(lang.get(), "shop.back")}
        </button>
    }
}

pub(crate) fn contact(l: Lang, phone: &str, email: &str) -> AnyView {
    let cc = if l == Lang::Fa { "98" } else { "44" };
    let call = shop::tel_link(phone);
    let wa = shop::whatsapp_link(phone, cc);
    let tg = shop::telegram_link(phone, cc);
    let sms = shop::sms_link(phone);
    let mail = (!email.is_empty()).then(|| format!("mailto:{email}"));
    view! {
        <div class="wy-contact">
            {call.map(|h| view! { <a class="wy-contact__btn" href=h><Icon name="phone" />{t(l, "shop.o.call")}</a> })}
            {wa.map(|h| view! { <a class="wy-contact__btn" href=h><Icon name="whatsapp" />{t(l, "shop.o.wa")}</a> })}
            {tg.map(|h| view! { <a class="wy-contact__btn" href=h><Icon name="telegram" />{t(l, "shop.o.tg")}</a> })}
            {sms.map(|h| view! { <a class="wy-contact__btn" href=h><Icon name="sms" />{t(l, "shop.o.sms")}</a> })}
            {mail.map(|h| view! { <a class="wy-contact__btn" href=h><Icon name="mail" />{t(l, "shop.o.email")}</a> })}
        </div>
    }
    .into_any()
}

// ---------------------------------------------------------------- Customers

/// Customers: searchable list and a detail card with contact buttons and recent orders.
#[component]
pub fn Customers(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let open: RwSignal<Option<u64>> = RwSignal::new(None);
    crate::nav::guard(move || open.get().is_some(), move || open.set(None));
    view! {
        {move || match open.get() {
            Some(id) => view! { <CustomerView lang=lang id=id back=Callback::new(move |()| open.set(None)) /> }.into_any(),
            None => view! { <CustomerList lang=lang back=back open=open /> }.into_any(),
        }}
    }
}

#[component]
fn CustomerList(
    lang: RwSignal<Lang>,
    back: Callback<()>,
    open: RwSignal<Option<u64>>,
) -> impl IntoView {
    let items: RwSignal<Vec<Customer>> = RwSignal::new(Vec::new());
    let total = RwSignal::new(0_u32);
    let page = RwSignal::new(1_u32);
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let query = RwSignal::new(String::new());
    let fetch = move |p: u32| {
        load(
            "customers",
            sd::customers_path(&query.get_untracked(), p),
            DEMO_CUSTOMERS,
            st,
            err,
            move |v| {
                let r = sd::parse_customers(v);
                total.set(r.total);
                if p <= 1 {
                    items.set(r.items);
                } else {
                    items.update(|l| l.extend(r.items));
                }
            },
        );
    };
    let reload = move || {
        page.set(1);
        fetch(1);
    };
    reload();
    let more = move |_| {
        let n = page.get_untracked() + 1;
        page.set(n);
        fetch(n);
    };
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, back, "more.customers")}
            <label class="wy-search wy-glass">
                <Icon name="search" class="wy-ic--sm" />
                <input type="search" enterkeyhint="search"
                    placeholder=move || t(lang.get(), "sm.cust.search")
                    prop:value=move || query.get()
                    on:input=move |e| { query.set(event_target_value(&e)); crate::live::after_quiet("customers.q", reload); }
                    on:keydown=move |e| { if e.key() == "Enter" { reload(); } } />
            </label>
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| reload());
                match st.get() {
                    St::Loading if items.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "user", "sm.cust.none", retry),
                    St::Failed if items.with(Vec::is_empty) => state_view(l, Shell::Failed, &err.get(), "user", "sm.cust.none", retry),
                    _ if items.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "user", "sm.cust.none", retry),
                    _ => view! {
                        <div class="wy-lstack">
                            {items.get().into_iter().map(|c| {
                                let id = c.id;
                                let sub = format!("{} {} · {}", num(l, &c.orders.to_string()), t(l, "sm.cust.orders"), t(l, "sm.cust.spent"));
                                view! {
                                    <button class="wy-lcard wy-sm-row" on:click=move |_| open.set(Some(id))>
                                        <span class="wy-row__icon"><Icon name="user" class="wy-ic--sm" /></span>
                                        <span class="wy-row__body">
                                            <span class="wy-row__title" dir="auto">{c.name.clone()}</span>
                                            <span class="wy-row__sub wy-t-footnote wy-muted">{sub}</span>
                                        </span>
                                        <span class="wy-row__trail wy-t-footnote"><bdi>{money(l, &c.total_spent, &c.currency)}</bdi></span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                        {(items.with(Vec::len) < total.get() as usize).then(|| view! {
                            <button class="wy-btn" on:click=more>{t(l, "shop.more")}</button>
                        })}
                    }.into_any(),
                }
            }}
        </section>
    }
}

#[component]
fn CustomerView(lang: RwSignal<Lang>, id: u64, back: Callback<()>) -> impl IntoView {
    let detail: RwSignal<Option<sd::CustomerDetail>> = RwSignal::new(None);
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let fetch = move || {
        load(
            "customer",
            sd::customer_path(id),
            DEMO_CUSTOMER,
            st,
            err,
            move |v| {
                detail.set(sd::parse_customer(v));
            },
        );
    };
    fetch();
    view! {
        <section class="wy-editor">
            {back_button(lang, back)}
            {move || {
                let l = lang.get();
                let Some(d) = detail.get() else {
                    let retry = Callback::new(move |()| fetch());
                    return match st.get() {
                        St::Failed => state_view(l, Shell::Failed, &err.get(), "user", "sm.cust.none", retry),
                        _ => state_view(l, Shell::Loading, "", "user", "sm.cust.none", retry),
                    };
                };
                view! {
                    <section class="wy-card">
                        <h2 class="wy-t-title3" dir="auto">{d.head.name.clone()}</h2>
                        <p class="wy-t-footnote wy-muted">
                            {format!("{} {} · {} {}", num(l, &d.head.orders.to_string()), t(l, "sm.cust.orders"), t(l, "sm.cust.spent"), money(l, &d.head.total_spent, &d.head.currency))}
                        </p>
                        {contact(l, &d.head.phone, &d.head.email)}
                    </section>
                    {(!d.billing.is_empty()).then(|| view! {
                        <section class="wy-card">
                            <div class="wy-t-footnote wy-muted">{t(l, "sm.cust.billing")}</div>
                            <p class="wy-t-body">{d.billing.clone()}</p>
                        </section>
                    })}
                    {(!d.shipping.is_empty() && d.shipping != d.billing).then(|| view! {
                        <section class="wy-card">
                            <div class="wy-t-footnote wy-muted">{t(l, "sm.cust.shipping")}</div>
                            <p class="wy-t-body">{d.shipping.clone()}</p>
                        </section>
                    })}
                    {(!d.recent.is_empty()).then(|| view! {
                        <section class="wy-card">
                            <div class="wy-t-footnote wy-muted">{t(l, "sm.cust.recent")}</div>
                            {d.recent.iter().map(|(_, number, status, total)| view! {
                                <div class="wy-row-flex wy-u-daae84">
                                    <span class="wy-t-body">{format!("#{}", num(l, number))}</span>
                                    <span class="wy-t-footnote wy-muted">{status.clone()}</span>
                                    <span class="wy-t-body">{money(l, total, &d.head.currency)}</span>
                                </div>
                            }).collect_view()}
                        </section>
                    })}
                }.into_any()
            }}
        </section>
    }
}

// ---------------------------------------------------------------- Coupons

/// Coupons: list and a create form (code, kind, amount, expiry, free shipping).
#[component]
pub fn Coupons(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let items: RwSignal<Vec<Coupon>> = RwSignal::new(Vec::new());
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let creating = RwSignal::new(false);
    crate::nav::guard(move || creating.get(), move || creating.set(false));
    let fetch = move || {
        load(
            "coupons",
            "wpyar/v1/coupons".to_owned(),
            DEMO_COUPONS,
            st,
            err,
            move |v| {
                items.set(sd::parse_coupons(v).0);
            },
        );
    };
    fetch();
    view! {
        {move || if creating.get() {
            view! { <NewCoupon lang=lang done=Callback::new(move |ok| { creating.set(false); if ok { fetch(); } }) /> }.into_any()
        } else {
            view! {
                <section class="wy-posts">
                    {back_button(lang, back)}
                    <div class="wy-row-flex">
                        <h2 class="wy-t-title3">{move || t(lang.get(), "more.coupons")}</h2>
                        <button class="wy-btn wy-btn--primary" on:click=move |_| creating.set(true)>
                            <Icon name="plus" class="wy-ic--sm" />{move || t(lang.get(), "sm.cp.new")}
                        </button>
                    </div>
                    {move || {
                        let l = lang.get();
                        let retry = Callback::new(move |()| fetch());
                        match st.get() {
                            St::Loading if items.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "wallet", "sm.cp.none", retry),
                            St::Failed if items.with(Vec::is_empty) => state_view(l, Shell::Failed, &err.get(), "wallet", "sm.cp.none", retry),
                            _ if items.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "wallet", "sm.cp.none", retry),
                            _ => view! {
                                <div class="wy-lstack">
                                    {items.get().into_iter().map(|c| {
                                        let amount = if c.kind == "percent" { format!("{}%", num(l, &c.amount)) } else { money(l, &c.amount, "") };
                                        let used = if c.usage_limit > 0 {
                                            format!("{} / {} {}", num(l, &c.usage_count.to_string()), num(l, &c.usage_limit.to_string()), t(l, "sm.cp.used"))
                                        } else {
                                            format!("{} {}", num(l, &c.usage_count.to_string()), t(l, "sm.cp.used"))
                                        };
                                        let sub = if c.expires.is_empty() { used } else { format!("{} · {} {}", used, t(l, "sm.cp.exp"), day(l, &c.expires)) };
                                        view! {
                                            <div class="wy-lcard wy-sm-row">
                                                <span class="wy-row__icon"><Icon name="wallet" class="wy-ic--sm" /></span>
                                                <span class="wy-row__body">
                                                    <span class="wy-row__title">{c.code.clone()}</span>
                                                    <span class="wy-row__sub wy-t-footnote wy-muted">{sub}</span>
                                                </span>
                                                <span class="wy-pill wy-pill--info">{amount}</span>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any(),
                        }
                    }}
                </section>
            }.into_any()
        }}
    }
}

#[component]
fn NewCoupon(lang: RwSignal<Lang>, done: Callback<bool>) -> impl IntoView {
    let code = RwSignal::new(String::new());
    let kind = RwSignal::new(0_usize);
    let amount = RwSignal::new(String::new());
    let expires = RwSignal::new(String::new());
    let free = RwSignal::new(false);
    let msg = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let create = move |_| {
        if busy.get_untracked() {
            return;
        }
        let Some(body) = sd::coupon_body(
            &code.get_untracked(),
            sd::COUPON_KINDS[kind.get_untracked()],
            &amount.get_untracked(),
            &expires.get_untracked(),
            free.get_untracked(),
        ) else {
            msg.set("sm.cp.bad".to_owned());
            return;
        };
        if demo_requested() {
            done.run(true);
            return;
        }
        busy.set(true);
        msg.set("shop.saving".to_owned());
        leptos::task::spawn_local(async move {
            let args = json!({"method": "POST", "path": "wpyar/v1/coupons", "body": body});
            match crate::ipc::invoke("api_send", args).await {
                Ok(_) => done.run(true),
                Err(k) => msg.set(k),
            }
            busy.set(false);
        });
    };
    view! {
        <section class="wy-editor">
            {crate::components::subhead(lang, Callback::new(move |()| done.run(false)), "sm.cp.new")}
            <label class="wy-field">
                <span class="wy-field__label">{move || t(lang.get(), "sm.cp.code")}</span>
                <span class="wy-field__box">
                    <input type="text" autocapitalize="characters" prop:value=move || code.get() on:input=move |e| code.set(event_target_value(&e)) />
                </span>
            </label>
            <div class="wy-pill-row">
                {sd::COUPON_KINDS.iter().enumerate().map(|(i, k)| {
                    let key = format!("sm.cp.k.{k}");
                    view! {
                        <button class="wy-pill wy-pill--lg wy-pill--neutral"
                            class:is-selected=move || kind.get() == i
                            aria-pressed=move || (kind.get() == i).to_string()
                            on:click=move |_| kind.set(i)>{move || t(lang.get(), &key)}</button>
                    }
                }).collect_view()}
            </div>
            <label class="wy-field">
                <span class="wy-field__label">{move || t(lang.get(), "sm.cp.amount")}</span>
                <span class="wy-field__box">
                    <input type="text" inputmode="decimal" prop:value=move || amount.get() on:input=move |e| amount.set(event_target_value(&e)) />
                </span>
            </label>
            <label class="wy-field">
                <span class="wy-field__label">{move || t(lang.get(), "sm.cp.expires")}</span>
                <span class="wy-field__box">
                    <input type="text" inputmode="numeric" dir="ltr" placeholder="2027-01-31" prop:value=move || expires.get() on:input=move |e| expires.set(event_target_value(&e)) />
                </span>
            </label>
            <label class="wy-row-flex wy-u-daae84">
                <span class="wy-t-body">{move || t(lang.get(), "sm.cp.free")}</span>
                <input class="wy-switch" type="checkbox" role="switch" prop:checked=move || free.get()
                    on:change=move |e| free.set(event_target_checked(&e)) />
            </label>
            {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-muted" role="status">{t(lang.get(), &m)}</p> }) }}
            <button class="wy-btn wy-btn--primary" prop:disabled=move || busy.get() on:click=create>
                {move || t(lang.get(), "sm.cp.create")}
            </button>
        </section>
    }
}

// ---------------------------------------------------------------- Reports

/// Sales report: day/week/month toggle, a bar chart and the top products.
#[component]
pub fn Reports(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let period = RwSignal::new(1_usize);
    let report: RwSignal<Option<sd::SalesReport>> = RwSignal::new(None);
    let top: RwSignal<Vec<sd::TopProduct>> = RwSignal::new(Vec::new());
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let st2 = RwSignal::new(St::Loading);
    let err2 = RwSignal::new(String::new());
    let fetch = move || {
        load(
            "sales",
            sd::sales_path(sd::PERIODS[period.get_untracked()]),
            DEMO_SALES,
            st,
            err,
            move |v| report.set(Some(sd::parse_sales(v))),
        );
        load("top", sd::top_path(30), DEMO_TOP, st2, err2, move |v| {
            top.set(sd::parse_top(v));
        });
    };
    fetch();
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, back, "more.reports")}
            <div class="wy-pill-row">
                {sd::PERIODS.iter().enumerate().map(|(i, p)| {
                    let key = format!("sm.rp.{p}");
                    view! {
                        <button class="wy-pill wy-pill--lg wy-pill--neutral"
                            class:is-selected=move || period.get() == i
                            aria-pressed=move || (period.get() == i).to_string()
                            on:click=move |_| { period.set(i); fetch(); }>{move || t(lang.get(), &key)}</button>
                    }
                }).collect_view()}
            </div>
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| fetch());
                match (st.get(), report.get()) {
                    (St::Failed, None) => state_view(l, Shell::Failed, &err.get(), "trend", "sm.rp.none", retry),
                    (_, None) => state_view(l, Shell::Loading, "", "trend", "sm.rp.none", retry),
                    (_, Some(r)) if r.points.is_empty() && r.orders == 0 => state_view(l, Shell::Empty, "", "trend", "sm.rp.none", retry),
                    (_, Some(r)) => {
                        let cur = r.currency.clone();
                        let vals: Vec<f64> = r.points.iter().map(|p| p.total).collect();
                        let labels: Vec<String> = r.points.iter().map(|p| day(l, &p.date)).collect();
                        let fmt = Callback::new(move |v: f64| money(l, &format!("{v:.2}"), &cur));
                        view! {
                            <section class="wy-card">
                                <div class="wy-row-flex">
                                    <span>
                                        <span class="wy-t-footnote wy-muted">{t(l, "sm.rp.total")}</span>
                                        <span class="wy-t-title2 wy-sm-kpi">{money(l, &format!("{:.2}", r.total), &r.currency)}</span>
                                    </span>
                                    <span>
                                        <span class="wy-t-footnote wy-muted">{t(l, "sm.rp.orders")}</span>
                                        <span class="wy-t-title2 wy-sm-kpi">{num(l, &r.orders.to_string())}</span>
                                    </span>
                                </div>
                                <crate::chart::LineChart lang=l vals labels fmt from_zero=true aria=t(l, "sm.rp.total") />
                            </section>
                        }.into_any()
                    }
                }
            }}
            <section class="wy-card">
                <div class="wy-t-footnote wy-muted">{move || t(lang.get(), "sm.rp.top")}</div>
                {move || {
                    let l = lang.get();
                    let rows = top.get();
                    if rows.is_empty() {
                        let msg = if st2.get() == St::Failed { t(l, &err2.get()) } else { t(l, "sm.rp.none") };
                        view! { <p class="wy-muted">{msg}</p> }.into_any()
                    } else {
                        let cur = report.with(|r| r.as_ref().map(|r| r.currency.clone()));
                        let best = rows.iter().map(|p| p.quantity).max().unwrap_or(0).max(1);
                        rows.into_iter().enumerate().map(|(i, p)| {
                            let rev = cur.as_ref().map(|c| money(l, &format!("{:.2}", p.revenue), c));
                            view! {
                            <div class="wy-row-flex wy-u-daae84">
                                <span class="wy-sm-rank">{num(l, &(i + 1).to_string())}</span>
                                <span class="wy-t-body wy-sm-name" dir="auto">{p.name.clone()}</span>
                                <span class="wy-t-footnote wy-sm-sold">
                                    <strong>{num(l, &p.quantity.to_string())}</strong>" "{t(l, "sm.rp.sold")}
                                    {rev.map(|r| view! { <bdi class="wy-muted">{r}</bdi> })}
                                </span>
                            </div>
                            <div class="wy-sm-share" aria-hidden="true"><i style=format!("inline-size:{}%", p.quantity * 100 / best)></i></div>
                        }}).collect_view().into_any()
                    }
                }}
            </section>
        </section>
    }
}

// ---------------------------------------------------------------- Product extras

/// Description, category chips and (for variable products) the variations list. Loads the
/// full product and the categories itself and writes the results into the editor's signals.
#[component]
pub fn ProductDepth(
    lang: RwSignal<Lang>,
    id: u64,
    full: RwSignal<ProductFull>,
    content: RwSignal<String>,
    cats: RwSignal<Vec<u64>>,
) -> impl IntoView {
    let all: RwSignal<Vec<Category>> = RwSignal::new(Vec::new());
    let vars: RwSignal<Vec<Variation>> = RwSignal::new(Vec::new());
    let vst = RwSignal::new(St::Loading);
    let verr = RwSignal::new(String::new());
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    load(
        "pcats",
        "wpyar/v1/products/categories".to_owned(),
        DEMO_CATEGORIES,
        st,
        err,
        move |v| {
            all.set(sd::parse_categories(v));
        },
    );
    let st3 = RwSignal::new(St::Loading);
    let err3 = RwSignal::new(String::new());
    load(
        "pfull",
        format!("wpyar/v1/products/{id}"),
        DEMO_PRODUCT_FULL,
        st3,
        err3,
        move |v| {
            let f = sd::parse_product_full(v);
            content.set(f.content.clone());
            cats.set(f.categories.clone());
            full.set(f);
        },
    );
    let fetch_vars = move || {
        load(
            "pvars",
            sd::variations_path(id),
            DEMO_VARIATIONS,
            vst,
            verr,
            move |v| {
                vars.set(sd::parse_variations(v));
            },
        );
    };
    Effect::new(move |done: Option<bool>| {
        if done != Some(true) && full.with(|f| f.kind == "variable") {
            fetch_vars();
            return true;
        }
        done.unwrap_or(false)
    });
    view! {
        <div class="wy-field">
            <span class="wy-field__label">{move || t(lang.get(), "sm.p.desc")}</span>
            <RichText lang=lang content=content />
        </div>
        <div class="wy-t-footnote wy-muted">
            {move || t(lang.get(), "sm.p.cats")}
            {move || cats.with(|l| (!l.is_empty()).then(|| format!(" · {}", num(lang.get(), &l.len().to_string()))))}
        </div>
        // Fixed-height box: a long category list scrolls inside, the page does not.
        <div class="wy-cattree" role="group" aria-label=move || t(lang.get(), "sm.p.cats")>
            {move || sd::category_tree(&all.get()).into_iter().map(|(c, depth)| {
                let cid = c.id;
                let child = depth > 0;
                view! {
                    <label class="wy-cattree__row" class:is-child=child
                        style=format!("padding-inline-start:{}px", 10 + depth * 20)>
                        <input type="checkbox" class="wy-cattree__box"
                            prop:checked=move || cats.with(|l| l.contains(&cid))
                            on:change=move |_| cats.update(|l| *l = sd::toggle_id(l, cid)) />
                        <span class="wy-cattree__name">{c.name.clone()}</span>
                        <span class="wy-cattree__count">{num(lang.get_untracked(), &c.count.to_string())}</span>
                    </label>
                }
            }).collect_view()}
        </div>
        {move || full.with(|f| f.kind == "variable").then(|| view! {
            <section class="wy-card">
                <div class="wy-t-footnote wy-muted">{move || t(lang.get(), "sm.p.var")}</div>
                {move || {
                    let l = lang.get();
                    let retry = Callback::new(move |()| fetch_vars());
                    match vst.get() {
                        St::Loading if vars.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "box", "sm.p.novar", retry),
                        St::Failed if vars.with(Vec::is_empty) => state_view(l, Shell::Failed, &verr.get(), "box", "sm.p.novar", retry),
                        _ if vars.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "box", "sm.p.novar", retry),
                        _ => vars.get().into_iter().map(|v| view! { <VariationRow lang=lang v=v /> }).collect_view().into_any(),
                    }
                }}
            </section>
        })}
    }
}

/// Run one editing command on the current selection (bold, list, link…).
fn exec(cmd: &str, val: &str) {
    use wasm_bindgen::JsCast;
    if let Some(d) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.dyn_into::<web_sys::HtmlDocument>().ok())
    {
        let _ = d.exec_command_with_show_ui_and_value(cmd, false, val);
    }
}

/// Rich-text editor for product descriptions: toolbar + editable area, with an HTML view.
/// `content` holds the HTML WordPress stores.
#[component]
fn RichText(lang: RwSignal<Lang>, content: RwSignal<String>) -> impl IntoView {
    let ed = NodeRef::<leptos::html::Div>::new();
    let source = RwSignal::new(false);
    // Copy outside changes (product loaded, HTML view edits) into the editor; typing leaves it equal.
    Effect::new(move |_| {
        let html = content.get();
        if let Some(el) = ed.get() {
            if el.inner_html() != html {
                el.set_inner_html(&html);
            }
        }
    });
    let pull = move || {
        if let Some(el) = ed.get_untracked() {
            content.set(el.inner_html());
        }
    };
    let run = move |cmd: &'static str, val: &'static str| {
        if cmd == "createLink" {
            let l = lang.get_untracked();
            let url = web_sys::window()
                .and_then(|w| w.prompt_with_message_and_default(&t(l, "rt.link.ask"), "https://").ok().flatten())
                .unwrap_or_default();
            let url = url.trim();
            // Only web and mail links: never `javascript:` into a product page.
            if url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:") {
                exec("createLink", url);
            }
        } else {
            exec(cmd, val);
        }
        pull();
    };
    const TOOLS: [(&str, &str, &str, &str); 14] = [
        ("B", "bold", "", "rt.bold"),
        ("I", "italic", "", "rt.italic"),
        ("U", "underline", "", "rt.underline"),
        ("H2", "formatBlock", "h2", "rt.h2"),
        ("H3", "formatBlock", "h3", "rt.h3"),
        ("¶", "formatBlock", "p", "rt.para"),
        ("•", "insertUnorderedList", "", "rt.ul"),
        ("1.", "insertOrderedList", "", "rt.ol"),
        ("❝", "formatBlock", "blockquote", "rt.quote"),
        ("🔗", "createLink", "", "rt.link"),
        ("⇥", "justifyRight", "", "rt.right"),
        ("≡", "justifyCenter", "", "rt.center"),
        ("Tx", "removeFormat", "", "rt.clear"),
        ("↶", "undo", "", "rt.undo"),
    ];
    view! {
        <div class="wy-rte" class:is-source=move || source.get()>
            <div class="wy-rte__bar" role="toolbar" aria-label=move || t(lang.get(), "sm.p.desc")>
                {TOOLS.iter().map(|&(glyph, cmd, val, key)| view! {
                    <button type="button" class="wy-rte__btn" title=move || t(lang.get(), key)
                        aria-label=move || t(lang.get(), key) disabled=move || source.get()
                        // mousedown keeps the text selection the command acts on
                        on:mousedown=|e| e.prevent_default()
                        on:click=move |_| run(cmd, val)>{glyph}</button>
                }).collect_view()}
                <button type="button" class="wy-rte__btn wy-rte__btn--src" aria-pressed=move || source.get().to_string()
                    title=move || t(lang.get(), "rt.source") aria-label=move || t(lang.get(), "rt.source")
                    on:click=move |_| source.update(|v| *v = !*v)>"</>"</button>
            </div>
            <div class="wy-rte__area" node_ref=ed contenteditable="true" role="textbox" aria-multiline="true"
                aria-label=move || t(lang.get(), "sm.p.desc") hidden=move || source.get()
                on:input=move |_| pull() on:blur=move |_| pull()></div>
            <textarea class="wy-textarea wy-rte__src" rows="8" dir="ltr" hidden=move || !source.get()
                prop:value=move || content.get() on:input=move |e| content.set(event_target_value(&e))></textarea>
        </div>
    }
}

#[component]
fn VariationRow(lang: RwSignal<Lang>, v: Variation) -> impl IntoView {
    let old = StoredValue::new(v.clone());
    let regular = RwSignal::new(v.regular_price.clone());
    let sale = RwSignal::new(v.sale_price.clone());
    let stock = RwSignal::new(v.stock);
    let in_stock = RwSignal::new(v.stock_status != "outofstock");
    let msg = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let managed = v.manage_stock;
    let vid = v.id;
    let save = move |_| {
        if busy.get_untracked() {
            return;
        }
        let o = old.get_value();
        let Some(body) = sd::variation_body(
            &o,
            &regular.get_untracked(),
            &sale.get_untracked(),
            stock.get_untracked(),
            in_stock.get_untracked(),
        ) else {
            msg.set("shop.nochange".to_owned());
            return;
        };
        if demo_requested() {
            msg.set("sm.p.saved".to_owned());
            return;
        }
        busy.set(true);
        msg.set("shop.saving".to_owned());
        leptos::task::spawn_local(async move {
            let args = json!({"method": "PUT", "path": sd::variation_path(vid), "body": body});
            match crate::ipc::invoke("api_send", args).await {
                Ok(_) => msg.set("sm.p.saved".to_owned()),
                Err(k) => msg.set(k),
            }
            busy.set(false);
        });
    };
    view! {
        <div class="wy-sm-var">
            <div class="wy-t-body" dir="auto">{v.name.clone()}</div>
            <div class="wy-row-flex wy-sm-pair">
                <label class="wy-field">
                    <span class="wy-field__label">{move || t(lang.get(), "shop.price")}</span>
                    <span class="wy-field__box">
                        <input type="text" inputmode="decimal" prop:value=move || regular.get() on:input=move |e| regular.set(event_target_value(&e)) />
                    </span>
                </label>
                <label class="wy-field">
                    <span class="wy-field__label">{move || t(lang.get(), "shop.saleprice")}</span>
                    <span class="wy-field__box">
                        <input type="text" inputmode="decimal" prop:value=move || sale.get() on:input=move |e| sale.set(event_target_value(&e)) />
                    </span>
                </label>
            </div>
            {managed.then(|| view! {
                <div class="wy-row-flex wy-u-daae84">
                    <span class="wy-t-body">{move || t(lang.get(), "shop.stockqty")}</span>
                    <div class="wy-stepper">
                        <button class="wy-stepper__btn" aria-label="-" on:click=move |_| stock.update(|s| *s = Some(shop::step_stock(*s, -1)))><Icon name="minus" class="wy-ic--sm" /></button>
                        <span class="wy-stepper__value">{move || num(lang.get(), &stock.get().unwrap_or(0).to_string())}</span>
                        <button class="wy-stepper__btn" aria-label="+" on:click=move |_| stock.update(|s| *s = Some(shop::step_stock(*s, 1)))><Icon name="plus" class="wy-ic--sm" /></button>
                    </div>
                </div>
            })}
            <label class="wy-row-flex wy-u-daae84">
                <span class="wy-t-body">{move || t(lang.get(), "shop.instock")}</span>
                <input class="wy-switch" type="checkbox" role="switch" prop:checked=move || in_stock.get()
                    on:change=move |e| in_stock.set(event_target_checked(&e)) />
            </label>
            {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-muted wy-t-footnote" role="status">{t(lang.get(), &m)}</p> }) }}
            <button class="wy-btn wy-btn--glass" prop:disabled=move || busy.get() on:click=save>
                {move || t(lang.get(), "sm.p.varsave")}
            </button>
        </div>
    }
}

/// Store hub (WooCommerce sites): sales summary from the dashboard feed + cards to shop screens.
/// `go(tab)` switches tab; Customers/Coupons/Reports/Products open inside the More tab.
#[component]
pub fn Store(lang: RwSignal<Lang>, go: Callback<usize>) -> impl IntoView {
    use crate::dashboard::{money as dmoney, refresh, stat, Status};
    use wpyar_core::dashboard::Dashboard;
    let data: RwSignal<Option<Dashboard>> = RwSignal::new(None);
    let status = RwSignal::new(Status::Loading);
    let err = RwSignal::new(String::new());
    refresh(data, status, err);
    let more = use_context::<crate::route::MoreView>();
    let open_more = move |n: u8| {
        if let Some(m) = more {
            m.0.set(n);
        }
        go.run(4);
    };
    view! {
        <section class="wy-posts wy-store">
            <h2 class="wy-t-title3">{move || t(lang.get(), "tab.store")}</h2>
            {move || {
                let l = lang.get();
                match data.get() {
                    Some(d) if d.woo => {
                        let cur = d.currency.clone();
                        let (c, p) = d.pair(0);
                        let (wc, wp) = d.pair(1);
                        let _ = (p, wp);
                        view! {
                            <div class="wy-grid-2 wy-grid-2--hero">
                                {stat("wallet", t(l, "dash.sales_today"), dmoney(l, c, &cur), String::new(), view! { <span></span> })}
                                {stat("trend", t(l, "dash.sales_week"), dmoney(l, wc, &cur), String::new(), view! { <span></span> })}
                            </div>
                            <div class="wy-grid-2">
                                {stat("bag", t(l, "dash.orders"), num(l, &d.open_orders().to_string()), t(l, "dash.open"), view! { <span></span> })}
                                {stat("box", t(l, "dash.low_stock"), num(l, &(d.low_stock + d.out_of_stock).to_string()), String::new(), view! { <span></span> })}
                            </div>
                            <section class="wy-card wy-qa">
                                <button class="wy-qa__item" type="button" on:click=move |_| go.run(3)>
                                    <span class="wy-stat__tile"><Icon name="bag" /></span>
                                    <span>{t(l, "tab.orders")}</span>
                                </button>
                                <button class="wy-qa__item" type="button" on:click=move |_| go.run(2)>
                                    <span class="wy-stat__tile"><Icon name="box" /></span>
                                    <span>{t(l, "tab.products")}</span>
                                </button>
                                <button class="wy-qa__item" type="button" on:click=move |_| open_more(9)>
                                    <span class="wy-stat__tile"><Icon name="user" /></span>
                                    <span>{t(l, "more.customers")}</span>
                                </button>
                                <button class="wy-qa__item" type="button" on:click=move |_| open_more(10)>
                                    <span class="wy-stat__tile"><Icon name="tag" /></span>
                                    <span>{t(l, "more.coupons")}</span>
                                </button>
                                <button class="wy-qa__item" type="button" on:click=move |_| open_more(11)>
                                    <span class="wy-stat__tile"><Icon name="trend" /></span>
                                    <span>{t(l, "more.reports")}</span>
                                </button>
                                <button class="wy-qa__item" type="button" on:click=move |_| open_more(15)>
                                    <span class="wy-stat__tile"><Icon name="wallet" /></span>
                                    <span>{t(l, "more.fx")}</span>
                                </button>
                            </section>
                        }
                        .into_any()
                    }
                    Some(_) => state_view(l, Shell::Failed, "err.no_woo", "store", "store.hint", Callback::new(|()| ())).into_any(),
                    None if status.get() == Status::Failed => {
                        let e = err.get();
                        state_view(l, Shell::Failed, &e, "store", "store.hint", Callback::new(move |()| refresh(data, status, err))).into_any()
                    }
                    None => view! { <p class="wy-muted">{t(l, "shop.loading")}</p> }.into_any(),
                }
            }}
        </section>
    }
}

/// Manual USD rate: set it, link prices to USD, re-price the shop, and see the rate history.
#[component]
pub fn Fx(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let fx = RwSignal::new(sd::Fx::default());
    let rate = RwSignal::new(String::new());
    let round = RwSignal::new(0u64);
    let busy = RwSignal::new(false);
    let msg = RwSignal::new(String::new());
    let armed = RwSignal::new(false);
    let fetch = move || {
        load("fx", sd::FX_PATH.into(), DEMO_FX, st, err, move |v| {
            let f = sd::parse_fx(v);
            if f.rate > 0.0 {
                rate.set(format!("{}", f.rate));
            }
            round.set(f.round);
            fx.set(f);
        })
    };
    fetch();
    let send = move |apply: bool, link_all: bool| {
        if busy.get_untracked() {
            return;
        }
        let Some(body) = sd::fx_body(&rate.get_untracked(), round.get_untracked(), apply, link_all) else {
            msg.set(t(lang.get_untracked(), "fx.bad").to_owned());
            return;
        };
        armed.set(false);
        if demo_requested() {
            msg.set(t(lang.get_untracked(), "sm.p.saved").to_owned());
            return;
        }
        busy.set(true);
        msg.set(t(lang.get_untracked(), "shop.saving").to_owned());
        leptos::task::spawn_local(async move {
            let args = json!({"method": "POST", "path": sd::FX_PATH, "body": body});
            match crate::ipc::invoke("api_send", args).await {
                Ok(v) => {
                    let d = &v["data"];
                    let l = lang.get_untracked();
                    let n = d["updated"].as_u64().unwrap_or(0) + d["newly"].as_u64().unwrap_or(0);
                    fx.set(sd::parse_fx(d));
                    msg.set(if apply || link_all {
                        t(l, "fx.updated").replace("{n}", &num(l, &n.to_string()))
                    } else {
                        t(l, "sm.p.saved").to_owned()
                    });
                }
                Err(k) => msg.set(t(lang.get_untracked(), &k).to_owned()),
            }
            busy.set(false);
        });
    };
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, back, "more.fx")}
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| fetch());
                match st.get() {
                    St::Failed => state_view(l, Shell::Failed, &err.get(), "trend", "fx.none", retry),
                    St::Loading => state_view(l, Shell::Loading, "", "trend", "fx.none", retry),
                    St::Ok => {
                        let f = fx.get();
                        let shop = f.shop.clone();
                        let rate_txt = if f.rate > 0.0 { money(l, &format!("{}", f.rate), &shop) } else { "—".to_owned() };
                        let delta = match f.log.as_slice() {
                            [.., a, b] => b.rate - a.rate,
                            _ => 0.0,
                        };
                        let delta_view = (delta != 0.0).then(|| {
                            let cls = if delta > 0.0 { "wy-up" } else { "wy-down" };
                            let arrow = if delta > 0.0 { "↑ " } else { "↓ " };
                            view! { <span class=cls>{arrow}{num(l, &format!("{}", delta.abs()))}</span> }
                        });
                        let vals: Vec<f64> = f.log.iter().map(|e| e.rate).collect();
                        let labels: Vec<String> = f.log.iter().map(|e| day(l, &e.t)).collect();
                        let cur = shop.clone();
                        let fmt = Callback::new(move |v: f64| money(l, &format!("{v}"), &cur));
                        let recent: Vec<sd::FxEntry> = f.log.iter().rev().take(8).cloned().collect();
                        view! {
                            <section class="wy-card wy-fx-kpis">
                                <div class="wy-fx-kpi">
                                    <span class="wy-t-footnote wy-muted">{t(l, "fx.rate")}</span>
                                    <span class="wy-t-title2 wy-sm-kpi">{rate_txt}</span>
                                    {delta_view}
                                </div>
                                <div class="wy-fx-kpi">
                                    <span class="wy-t-footnote wy-muted">{t(l, "fx.linked")}</span>
                                    <span class="wy-t-title2 wy-sm-kpi">{num(l, &f.linked.to_string())}</span>
                                </div>
                            </section>
                            {(vals.len() > 1).then(|| view! {
                                <section class="wy-card">
                                    <div class="wy-t-headline">{t(l, "fx.history")}</div>
                                    <crate::chart::LineChart lang=l vals labels fmt aria=t(l, "fx.history").to_owned() />
                                </section>
                            })}
                            <section class="wy-card">
                                <label class="wy-field">
                                    <span class="wy-field__label">{t(l, "fx.newrate").replace("{c}", &shop)}</span>
                                    <span class="wy-field__box">
                                        <input type="text" inputmode="decimal" dir="ltr" prop:value=move || rate.get() on:input=move |e| { rate.set(event_target_value(&e)); armed.set(false); } />
                                    </span>
                                </label>
                                <div class="wy-t-footnote wy-muted">{t(l, "fx.round")}</div>
                                <div class="wy-pill-row">
                                    {sd::FX_ROUNDS.iter().map(|&r| {
                                        let label = if r <= 1 { t(l, if r == 0 { "fx.round.none" } else { "fx.round.int" }).to_owned() } else { num(l, &r.to_string()) };
                                        view! {
                                            <button class="wy-pill wy-pill--neutral" class:is-selected=move || round.get() == r
                                                aria-pressed=move || (round.get() == r).to_string()
                                                on:click=move |_| round.set(r)>{label}</button>
                                        }
                                    }).collect_view()}
                                </div>
                                <div class="wy-fx-actions">
                                    <button class="wy-btn wy-btn--primary" disabled=move || busy.get()
                                        on:click=move |_| if armed.get_untracked() { send(true, false) } else { armed.set(true) }>
                                        {move || t(lang.get(), if armed.get() { "fx.apply.confirm" } else { "fx.apply" })}
                                    </button>
                                    <button class="wy-btn wy-btn--secondary" disabled=move || busy.get() on:click=move |_| send(false, false)>
                                        {t(l, "fx.save")}
                                    </button>
                                    <button class="wy-btn wy-btn--plain" disabled=move || busy.get() on:click=move |_| send(false, true)>
                                        {t(l, "fx.link")}
                                    </button>
                                </div>
                                <p class="wy-t-footnote wy-muted">{t(l, "fx.help")}</p>
                                <p class="wy-t-footnote" role="status" aria-live="polite">{move || msg.get()}</p>
                            </section>
                            {(!recent.is_empty()).then(|| view! {
                                <section class="wy-card">
                                    <div class="wy-t-headline">{t(l, "fx.history")}</div>
                                    <ul class="wy-fx-log">
                                        {recent.into_iter().map(|e| view! {
                                            <li>
                                                <span class="wy-muted">{day(l, &e.t)}</span>
                                                <b dir="ltr">{num(l, &format!("{}", e.rate))}</b>
                                                <span class="wy-t-footnote wy-muted">{t(l, "fx.updated").replace("{n}", &num(l, &e.updated.to_string()))}</span>
                                            </li>
                                        }).collect_view()}
                                    </ul>
                                </section>
                            })}
                        }.into_any()
                    }
                }
            }}
        </section>
    }
}


/// Home card: the manual USD rate over time. Hidden until the rate has at least two entries
/// (or the site's plugin has no `/fx` yet). Tapping opens the USD rate screen.
#[component]
pub fn FxCard(lang: Lang, go: Callback<usize>) -> impl IntoView {
    let l = lang;
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let fx = RwSignal::new(sd::Fx::default());
    load("fxcard", sd::FX_PATH.into(), DEMO_FX, st, err, move |v| fx.set(sd::parse_fx(v)));
    let more = use_context::<crate::route::MoreView>();
    move || {
        let f = fx.get();
        (st.get() == St::Ok && f.log.len() > 1).then(|| {
            let vals: Vec<f64> = f.log.iter().map(|e| e.rate).collect();
            let labels: Vec<String> = f.log.iter().map(|e| day(l, &e.t)).collect();
            let cur = f.shop.clone();
            let fmt = Callback::new(move |v: f64| money(l, &format!("{v}"), &cur));
            view! {
                <section class="wy-w">
                    <div class="wy-w__head">
                        <h3 class="wy-w__t">{t(l, "dash.fx")}</h3>
                        <button class="wy-btn wy-btn--plain" type="button" on:click=move |_| {
                            if let Some(m) = &more {
                                m.0.set(15);
                            }
                            go.run(4);
                        }>{t(l, "fx.edit")}</button>
                    </div>
                    <div class="wy-w__big">{money(l, &format!("{}", f.rate), &f.shop)}</div>
                    <crate::chart::LineChart lang=l vals labels fmt aria=t(l, "dash.fx").to_owned() />
                </section>
            }
        })
    }
}
