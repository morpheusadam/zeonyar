//! Shop tabs (WooCommerce, shown only when the plugin reports it): Products (search, stock filters,
//! quick edit, new product from photo) and Orders (filters, detail, status change, notes, contact).
use crate::dashboard::demo_requested;
use crate::icons::Icon;
use crate::lists::{state_view, Act, Shell, SwipeRow};
use leptos::prelude::*;
use serde_json::{json, Value};
use wpyar_core::i18n::{t, Lang};
use wpyar_core::shop::{
    self, OrderDetail, OrderItem, OrderNote, ProductItem, ORDER_FILTERS, STOCK_FILTERS,
};

const LOW_LIMIT: i64 = 5;

/// Whether the connected site has WooCommerce (tabs Products/Orders hide when false).
#[derive(Clone, Copy)]
pub struct Woo(pub RwSignal<bool>);

const DEMO_PRODUCTS: &str = r#"{"items":[
{"id":31,"name":"Copper pipe 15mm","status":"publish","sku":"CP-15","price":"8.5","regular_price":"8.5","sale_price":"","manage_stock":true,"stock":24,"stock_status":"instock","image":""},
{"id":32,"name":"Boiler pressure valve","status":"publish","sku":"BV-2","price":"19","regular_price":"24","sale_price":"19","manage_stock":true,"stock":3,"stock_status":"instock","image":""},
{"id":33,"name":"Drain rod set","status":"publish","sku":"DR-9","price":"35","regular_price":"35","sale_price":"","manage_stock":true,"stock":0,"stock_status":"outofstock","image":""},
{"id":34,"name":"Radiator key","status":"draft","sku":"","price":"2","regular_price":"2","sale_price":"","manage_stock":false,"stock":null,"stock_status":"instock","image":""}],"total":4}"#;
const DEMO_ORDERS: &str = r#"{"items":[
{"id":101,"number":"101","status":"processing","total":"128.50","currency":"GBP","date":"2026-12-16T09:12:00","customer":"Ann Lee","items":3},
{"id":100,"number":"100","status":"completed","total":"54.00","currency":"GBP","date":"2026-12-15T17:40:00","customer":"Sam Brown","items":1},
{"id":99,"number":"99","status":"pending","total":"19.00","currency":"GBP","date":"2026-12-15T11:05:00","customer":"Mia Clark","items":1},
{"id":98,"number":"98","status":"cancelled","total":"72.00","currency":"GBP","date":"2026-12-14T08:30:00","customer":"Joe Hall","items":2}],"total":4}"#;
const DEMO_ORDER: &str = r#"{"id":101,"number":"101","status":"processing","total":"128.50","currency":"GBP","date":"2026-12-16T09:12:00","customer":"Ann Lee","items":3,
"lines":[{"name":"Copper pipe 15mm","quantity":2,"total":"17.00"},{"name":"Boiler pressure valve","quantity":1,"total":"19.00"}],
"payment_method":"Card","customer_note":"Please ring the bell twice.",
"billing":{"name":"Ann Lee","email":"ann@example.com","phone":"07123 456789","address":"12 High Street<br/>Brighton BN1 1AA"},
"statuses":{"pending":"Pending payment","processing":"Processing","on-hold":"On hold","completed":"Completed","cancelled":"Cancelled"}}"#;
const DEMO_NOTES: &str = r#"{"items":[{"note":"Payment received.","customer_note":false,"author":"system","date":"2026-12-16T09:13:00"},
{"note":"Your order is being prepared.","customer_note":true,"author":"admin","date":"2026-12-16T10:00:00"}]}"#;

#[derive(Clone, Copy, PartialEq)]
enum St {
    Loading,
    Ok,
    Failed,
}

fn flag(key: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .is_some_and(|h| h.contains(key))
}

use crate::fmt::{date as day, money, num};

fn tone(status: &str) -> &'static str {
    match shop::status_tone(status) {
        "ok" => "wy-pill--success",
        "info" => "wy-pill--info",
        "warn" => "wy-pill--warning",
        "bad" => "wy-pill--danger",
        _ => "wy-pill--neutral",
    }
}

fn status_label(l: Lang, status: &str) -> String {
    let key = shop::order_status_key(status);
    let s = t(l, &key);
    if s == key {
        status.to_owned()
    } else {
        s
    }
}

fn demo(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

// ---------------------------------------------------------------- Products

fn load_products(
    filter: usize,
    search: String,
    page: u32,
    items: RwSignal<Vec<ProductItem>>,
    total: RwSignal<u32>,
    st: RwSignal<St>,
    err: RwSignal<String>,
) {
    if demo_requested() {
        let p = shop::parse_products(&demo(DEMO_PRODUCTS));
        total.set(p.total);
        items.set(p.items);
        st.set(St::Ok);
        return;
    }
    st.set(St::Loading);
    let tk = crate::live::ticket("products");
    leptos::task::spawn_local(async move {
        let path = shop::products_path(&search, STOCK_FILTERS[filter].0, page);
        let res = crate::ipc::invoke("api_get", json!({ "path": path })).await;
        if !crate::live::is_current("products", tk) {
            return;
        }
        match res {
            Ok(v) => {
                let p = shop::parse_products(&v["data"]);
                total.set(p.total);
                if page <= 1 {
                    items.set(p.items);
                } else {
                    items.update(|l| l.extend(p.items));
                }
                st.set(St::Ok);
            }
            Err(k) => {
                err.set(if k == "err.no_plugin" {
                    "err.no_woo".to_owned()
                } else {
                    k
                });
                st.set(St::Failed);
            }
        }
    });
}

#[derive(Clone, PartialEq)]
enum PView {
    List,
    Edit(Box<ProductItem>),
    New,
}

thread_local! { static OPEN_NEW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// The next Products screen opens straight on "new product" (Home quick action).
pub fn open_new_next() {
    OPEN_NEW.with(|c| c.set(true));
}

#[component]
pub fn Products(lang: RwSignal<Lang>) -> impl IntoView {
    let start = if OPEN_NEW.with(|c| c.replace(false)) { PView::New } else { PView::List };
    let view_ = RwSignal::new(start);
    crate::nav::guard(
        move || !matches!(view_.get(), PView::List),
        move || view_.set(PView::List),
    );
    let refresh = RwSignal::new(0_u32);
    view! {
        {move || match view_.get() {
            PView::Edit(p) => view! {
                <ProductEditor lang=lang product=*p done=Callback::new(move |saved| {
                    view_.set(PView::List);
                    if saved { refresh.update(|n| *n += 1); }
                }) />
            }.into_any(),
            PView::New => view! {
                <NewProduct lang=lang done=Callback::new(move |saved| {
                    view_.set(PView::List);
                    if saved { refresh.update(|n| *n += 1); }
                }) />
            }.into_any(),
            PView::List => {
                let _ = refresh.get();
                view! { <ProductList lang=lang view_=view_ /> }.into_any()
            }
        }}
    }
}

#[component]
fn ProductList(lang: RwSignal<Lang>, view_: RwSignal<PView>) -> impl IntoView {
    let items: RwSignal<Vec<ProductItem>> = RwSignal::new(Vec::new());
    let total = RwSignal::new(0_u32);
    let page = RwSignal::new(1_u32);
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let filter = RwSignal::new(0_usize);
    let query = RwSignal::new(String::new());
    let reload = move || {
        page.set(1);
        load_products(
            filter.get_untracked(),
            query.get_untracked(),
            1,
            items,
            total,
            st,
            err,
        );
    };
    reload();
    if flag("sel=1") {
        if let Some(p) = shop::parse_products(&demo(DEMO_PRODUCTS))
            .items
            .into_iter()
            .nth(1)
        {
            view_.set(PView::Edit(Box::new(p)));
        }
    }
    let more = move |_| {
        let n = page.get_untracked() + 1;
        page.set(n);
        load_products(
            filter.get_untracked(),
            query.get_untracked(),
            n,
            items,
            total,
            st,
            err,
        );
    };
    view! {
        <section class="wy-posts">
            <button class="wy-btn wy-btn--primary" on:click=move |_| view_.set(PView::New)>
                <Icon name="image" class="wy-ic--sm" />{move || t(lang.get(), "shop.new")}
            </button>
            <label class="wy-search wy-glass">
                <Icon name="search" class="wy-ic--sm" />
                <input
                    type="search"
                    enterkeyhint="search"
                    placeholder=move || t(lang.get(), "shop.search.p")
                    prop:value=move || query.get()
                    on:input=move |e| { query.set(event_target_value(&e)); crate::live::after_quiet("products.q", reload); }
                    on:keydown=move |e| { if e.key() == "Enter" { reload(); } }
                />
            </label>
            <div class="wy-pill-row">
                {STOCK_FILTERS.iter().enumerate().map(|(i, (id, _))| {
                    let key = format!("shop.pf.{id}");
                    view! {
                        <button
                            class="wy-pill wy-pill--lg wy-pill--neutral"
                            class:is-selected=move || filter.get() == i
                            aria-pressed=move || (filter.get() == i).to_string()
                            on:click=move |_| { filter.set(i); reload(); }
                        >{move || t(lang.get(), &key)}</button>
                    }
                }).collect_view()}
            </div>
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| reload());
                match st.get() {
                    St::Loading if items.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "box", "shop.none.p", retry),
                    St::Failed if items.with(Vec::is_empty) => state_view(l, Shell::Failed, &err.get(), "box", "shop.none.p", retry),
                    _ if items.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "box", "shop.none.p", retry),
                    _ => view! {
                        <div class="wy-lstack">
                            {items.get().into_iter().map(|p| {
                                let row = p.clone();
                                let pid = p.id;
                                let open = RwSignal::new(false);
                                let badge = if p.stock_status == "outofstock" {
                                    Some(("wy-pill--danger", "shop.out"))
                                } else if p.is_low(LOW_LIMIT) {
                                    Some(("wy-pill--warning", "shop.low"))
                                } else if p.on_sale() {
                                    Some(("wy-pill--info", "shop.sale"))
                                } else if p.status != "publish" {
                                    Some(("wy-pill--draft", "shop.draft"))
                                } else {
                                    None
                                };
                                let stock = match (p.manage_stock, p.stock) {
                                    (true, Some(s)) => format!("{} {}", t(l, "shop.stock"), num(l, &s.to_string())),
                                    _ => String::new(),
                                };
                                let price = money(l, &p.price, "");
                                let sub = if stock.is_empty() { price } else { format!("{} · {}", price, stock) };
                                let icon = if p.image.is_empty() {
                                    view! { <Icon name="box" class="wy-ic--sm" /> }.into_any()
                                } else {
                                    view! { <img src=p.image.clone() alt="" loading="lazy" decoding="async" /> }.into_any()
                                };
                                let out = p.stock_status == "outofstock";
                                let toggle_src = p.clone();
                                let acts = vec![Act {
                                    icon: if out { "check" } else { "ban" },
                                    label: t(l, if out { "swipe.instock" } else { "swipe.outstock" }),
                                    tone: if out { "success" } else { "amber" },
                                    run: Callback::new(move |()| {
                                        let o = toggle_src.clone();
                                        let Some(body) = shop::product_update_body(
                                            &o,
                                            &o.name,
                                            &o.regular_price,
                                            &o.sale_price,
                                            o.stock,
                                            out,
                                            o.status == "publish",
                                        ) else { return };
                                        leptos::task::spawn_local(async move {
                                            let args = json!({"method": "PUT", "path": format!("wpyar/v1/products/{}", o.id), "body": body});
                                            if crate::ipc::invoke("api_send", args).await.is_ok() {
                                                items.update(|v| {
                                                    if let Some(x) = v.iter_mut().find(|x| x.id == o.id) {
                                                        x.stock_status = if out { "instock" } else { "outofstock" }.to_owned();
                                                    }
                                                });
                                            }
                                        });
                                    }),
                                }];
                                let pname = p.name.clone();
                                let pq = p.clone();
                                view! {
                                    <div class="wy-lgroup">
                                        <SwipeRow actions=acts on_tap=Callback::new(move |()| view_.set(PView::Edit(Box::new(row.clone()))))>
                                            <span class="wy-row__icon wy-row__thumb">{icon}</span>
                                            <span class="wy-row__body">
                                                <span class="wy-row__title" dir="auto">{pname.clone()}</span>
                                                <span class="wy-row__sub wy-t-footnote wy-muted">{sub}</span>
                                            </span>
                                            <span class="wy-row__trail wy-t-footnote">
                                                {badge.map(|(c, k)| view! { <span class=format!("wy-pill {c}")>{t(l, k)}</span> })}
                                                <button
                                                    class="wy-iconbtn wy-qedit__open"
                                                    aria-label=t(l, "qedit.open")
                                                    on:click=move |e| { e.stop_propagation(); open.update(|o| *o = !*o); }
                                                ><Icon name="edit" class="wy-ic--sm" /></button>
                                            </span>
                                        </SwipeRow>
                                        {move || open.get().then(|| view! {
                                            <ProductQuick lang=lang product=pq.clone() saved=Callback::new(move |np: ProductItem| {
                                                items.update(|v| {
                                                    if let Some(x) = v.iter_mut().find(|x| x.id == pid) { *x = np; }
                                                });
                                                open.set(false);
                                            }) />
                                        })}
                                    </div>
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

/// Inline price + stock edit under a product row (Wave2 6b).
#[component]
fn ProductQuick(
    lang: RwSignal<Lang>,
    product: ProductItem,
    saved: Callback<ProductItem>,
) -> impl IntoView {
    let old = StoredValue::new(product.clone());
    let price = RwSignal::new(product.regular_price.clone());
    let stock = RwSignal::new(product.stock);
    let managed = product.manage_stock;
    let msg = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let step = move |d: i64| stock.update(|s| *s = Some(shop::step_stock(*s, d)));
    let save = move |_| {
        if busy.get_untracked() {
            return;
        }
        let o = old.get_value();
        let p = price.get_untracked();
        let Some(body) = shop::product_update_body(
            &o,
            &o.name,
            &p,
            &o.sale_price,
            stock.get_untracked(),
            o.stock_status != "outofstock",
            o.status == "publish",
        ) else {
            msg.set(
                if bad_prices(&p, &o.sale_price) {
                    "qedit.bad"
                } else {
                    "shop.nochange"
                }
                .to_owned(),
            );
            return;
        };
        let mut np = o.clone();
        np.regular_price = shop::clean_price(&p).unwrap_or_default();
        if !np.on_sale() {
            np.price = np.regular_price.clone();
        }
        if managed {
            np.stock = stock.get_untracked();
        }
        if demo_requested() {
            saved.run(np);
            return;
        }
        busy.set(true);
        msg.set("qedit.saving".to_owned());
        leptos::task::spawn_local(async move {
            let args = json!({"method": "PUT", "path": format!("wpyar/v1/products/{}", o.id), "body": body});
            match crate::ipc::invoke("api_send", args).await {
                Ok(_) => saved.run(np),
                Err(k) => msg.set(k),
            }
            busy.set(false);
        });
    };
    view! {
        <div class="wy-lcard wy-qpanel">
            <div class="wy-qedit">
                <label class="wy-field">
                    <span class="wy-field__label">{move || t(lang.get(), "qedit.price")}</span>
                    <span class="wy-field__box">
                        <input type="text" inputmode="decimal" prop:value=move || price.get() on:input=move |e| price.set(event_target_value(&e)) />
                    </span>
                </label>
                {managed.then(|| view! {
                    <div class="wy-qedit__stock">
                        <span class="wy-t-footnote wy-muted">{move || t(lang.get(), "qedit.stock")}</span>
                        <div class="wy-stepper">
                            <button class="wy-stepper__btn" aria-label="-" on:click=move |_| step(-1)><Icon name="minus" class="wy-ic--sm" /></button>
                            <span class="wy-stepper__value">{move || num(lang.get(), &stock.get().unwrap_or(0).to_string())}</span>
                            <button class="wy-stepper__btn" aria-label="+" on:click=move |_| step(1)><Icon name="plus" class="wy-ic--sm" /></button>
                        </div>
                    </div>
                })}
                <button class="wy-btn wy-btn--primary wy-qedit__save" prop:disabled=move || busy.get() on:click=save>
                    {move || t(lang.get(), if busy.get() { "qedit.saving" } else { "qedit.save" })}
                </button>
            </div>
            {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-muted wy-t-footnote" role="status">{t(lang.get(), &m)}</p> }) }}
        </div>
    }
}

fn bad_prices(regular: &str, sale: &str) -> bool {
    match (shop::clean_price(regular), shop::clean_price(sale)) {
        (Some(r), Some(s)) => {
            matches!((r.parse::<f64>(), s.parse::<f64>()), (Ok(r), Ok(s)) if s > r)
        }
        _ => true,
    }
}

/// Quick edit: name, prices, stock stepper, in-stock + published switches.
#[component]
fn ProductEditor(
    lang: RwSignal<Lang>,
    product: ProductItem,
    done: Callback<bool>,
) -> impl IntoView {
    let old = StoredValue::new(product.clone());
    let name = RwSignal::new(product.name.clone());
    let regular = RwSignal::new(product.regular_price.clone());
    let sale = RwSignal::new(product.sale_price.clone());
    let stock = RwSignal::new(product.stock);
    let in_stock = RwSignal::new(product.stock_status != "outofstock");
    let publish = RwSignal::new(product.status == "publish");
    let managed = product.manage_stock;
    let msg = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let full = RwSignal::new(wpyar_core::shopdepth::ProductFull::default());
    let content = RwSignal::new(String::new());
    let cats: RwSignal<Vec<u64>> = RwSignal::new(Vec::new());
    let pid = product.id;
    let step = move |d: i64| stock.update(|s| *s = Some(shop::step_stock(*s, d)));
    let save = move |_| {
        if busy.get_untracked() {
            return;
        }
        let o = old.get_value();
        let (r, s) = (regular.get_untracked(), sale.get_untracked());
        let base = shop::product_update_body(
            &o,
            &name.get_untracked(),
            &r,
            &s,
            stock.get_untracked(),
            in_stock.get_untracked(),
            publish.get_untracked(),
        );
        if base.is_none() && bad_prices(&r, &s) {
            msg.set("shop.bad_price".to_owned());
            return;
        }
        let Some(body) = wpyar_core::shopdepth::merge_full_body(
            base,
            &full.get_untracked(),
            &content.get_untracked(),
            &cats.get_untracked(),
        ) else {
            msg.set("shop.nochange".to_owned());
            return;
        };
        if demo_requested() {
            done.run(true);
            return;
        }
        busy.set(true);
        msg.set("shop.saving".to_owned());
        leptos::task::spawn_local(async move {
            let args = json!({"method": "PUT", "path": format!("wpyar/v1/products/{}", o.id), "body": body});
            match crate::ipc::invoke("api_send", args).await {
                Ok(_) => done.run(true),
                Err(k) => msg.set(k),
            }
            busy.set(false);
        });
    };
    view! {
        <section class="wy-editor">
            {crate::components::subhead(lang, Callback::new(move |()| done.run(false)), "shop.edit")}
            <label class="wy-field">
                <span class="wy-field__label">{move || t(lang.get(), "shop.name")}</span>
                <span class="wy-field__box">
                    <input type="text" prop:value=move || name.get() on:input=move |e| name.set(event_target_value(&e)) />
                </span>
            </label>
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
            {managed.then(|| view! {
                <div class="wy-row-flex wy-u-daae84">
                    <span class="wy-t-body">{move || t(lang.get(), "shop.stockqty")}</span>
                    <div class="wy-stepper">
                        <button class="wy-stepper__btn" aria-label="-" on:click=move |_| step(-1)><Icon name="minus" class="wy-ic--sm" /></button>
                        <span class="wy-stepper__value">{move || num(lang.get(), &stock.get().unwrap_or(0).to_string())}</span>
                        <button class="wy-stepper__btn" aria-label="+" on:click=move |_| step(1)><Icon name="plus" class="wy-ic--sm" /></button>
                    </div>
                </div>
            })}
            <label class="wy-row-flex wy-u-daae84">
                <span class="wy-t-body">{move || t(lang.get(), "shop.instock")}</span>
                <input class="wy-switch" type="checkbox" role="switch" prop:checked=move || in_stock.get()
                    on:change=move |e| in_stock.set(event_target_checked(&e)) />
            </label>
            <label class="wy-row-flex wy-u-daae84">
                <span class="wy-t-body">{move || t(lang.get(), "shop.published")}</span>
                <input class="wy-switch" type="checkbox" role="switch" prop:checked=move || publish.get()
                    on:change=move |e| publish.set(event_target_checked(&e)) />
            </label>
            <crate::shopmore::ProductDepth lang=lang id=pid full=full content=content cats=cats />
            {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-muted" role="status">{t(lang.get(), &m)}</p> }) }}
            <div class="wy-savebar">
                <button class="wy-btn wy-btn--primary" prop:disabled=move || busy.get() on:click=save>
                    {move || t(lang.get(), if busy.get() { "shop.saving" } else { "shop.save" })}
                </button>
                <button class="wy-btn wy-btn--glass" type="button" on:click=move |_| done.run(false)>
                    {move || t(lang.get(), "shop.cancel")}
                </button>
            </div>
        </section>
    }
}

/// New product from a phone photo: name + price + photo, created as a draft.
#[component]
fn NewProduct(lang: RwSignal<Lang>, done: Callback<bool>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let price = RwSignal::new(String::new());
    let image = RwSignal::new(0_u64);
    let thumb = RwSignal::new(String::new());
    let msg = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let pick = move |_| {
        if busy.get_untracked() {
            return;
        }
        let Ok(p) = crate::photo::open_picker() else {
            return;
        };
        busy.set(true);
        leptos::task::spawn_local(async move {
            let res = async {
                let Some((fname, data)) = crate::photo::finish(p).await? else {
                    return Ok(());
                };
                let v = crate::ipc::invoke(
                    "api_upload",
                    json!({"filename": fname, "mime": "image/jpeg", "data": data}),
                )
                .await?;
                if let Some(m) = wpyar_core::posts::parse_media(&json!([v]))
                    .into_iter()
                    .next()
                {
                    image.set(m.id);
                    thumb.set(m.thumb);
                }
                Ok::<(), String>(())
            }
            .await;
            if let Err(k) = res {
                msg.set(k);
            }
            busy.set(false);
        });
    };
    let create = move |_| {
        if busy.get_untracked() {
            return;
        }
        let Some(body) = shop::new_product_body(
            &name.get_untracked(),
            &price.get_untracked(),
            image.get_untracked(),
        ) else {
            msg.set(
                if name.get_untracked().trim().is_empty() {
                    "shop.new.badname"
                } else {
                    "shop.bad_price"
                }
                .to_owned(),
            );
            return;
        };
        if demo_requested() {
            done.run(true);
            return;
        }
        busy.set(true);
        msg.set("shop.saving".to_owned());
        leptos::task::spawn_local(async move {
            let args = json!({"method": "POST", "path": "wpyar/v1/products", "body": body});
            match crate::ipc::invoke("api_send", args).await {
                Ok(_) => done.run(true),
                Err(k) => msg.set(k),
            }
            busy.set(false);
        });
    };
    view! {
        <section class="wy-editor">
            {crate::components::subhead(lang, Callback::new(move |()| done.run(false)), "shop.new.title")}
            <div class="wy-featured">
                {move || (!thumb.get().is_empty()).then(|| view! { <img class="wy-featured__img" src=thumb.get() alt="" loading="lazy" decoding="async" /> })}
                <button class="wy-btn wy-btn--glass" prop:disabled=move || busy.get() on:click=pick>
                    <Icon name="image" class="wy-ic--sm" />{move || t(lang.get(), "shop.new.photo")}
                </button>
            </div>
            <label class="wy-field">
                <span class="wy-field__label">{move || t(lang.get(), "shop.name")}</span>
                <span class="wy-field__box">
                    <input type="text" prop:value=move || name.get() on:input=move |e| name.set(event_target_value(&e)) />
                </span>
            </label>
            <label class="wy-field">
                <span class="wy-field__label">{move || t(lang.get(), "shop.price")}</span>
                <span class="wy-field__box">
                    <input type="text" inputmode="decimal" prop:value=move || price.get() on:input=move |e| price.set(event_target_value(&e)) />
                </span>
            </label>
            <p class="wy-muted wy-t-footnote">{move || t(lang.get(), "shop.new.hint")}</p>
            {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-muted" role="status">{t(lang.get(), &m)}</p> }) }}
            <button class="wy-btn wy-btn--primary" prop:disabled=move || busy.get() on:click=create>
                {move || t(lang.get(), "shop.new.create")}
            </button>
        </section>
    }
}

// ---------------------------------------------------------------- Orders

fn load_orders(
    filter: usize,
    search: String,
    page: u32,
    items: RwSignal<Vec<OrderItem>>,
    total: RwSignal<u32>,
    st: RwSignal<St>,
    err: RwSignal<String>,
) {
    if demo_requested() {
        let p = shop::parse_orders(&demo(DEMO_ORDERS));
        total.set(p.total);
        items.set(p.items);
        st.set(St::Ok);
        return;
    }
    st.set(St::Loading);
    let tk = crate::live::ticket("orders");
    leptos::task::spawn_local(async move {
        let path = shop::orders_path(&search, ORDER_FILTERS[filter], page);
        let res = crate::ipc::invoke("api_get", json!({ "path": path })).await;
        if !crate::live::is_current("orders", tk) {
            return;
        }
        match res {
            Ok(v) => {
                let p = shop::parse_orders(&v["data"]);
                total.set(p.total);
                if page <= 1 {
                    items.set(p.items);
                } else {
                    items.update(|l| l.extend(p.items));
                }
                st.set(St::Ok);
            }
            Err(k) => {
                err.set(if k == "err.no_plugin" {
                    "err.no_woo".to_owned()
                } else {
                    k
                });
                st.set(St::Failed);
            }
        }
    });
}

#[component]
pub fn Orders(lang: RwSignal<Lang>) -> impl IntoView {
    let open: RwSignal<Option<u64>> = RwSignal::new(flag("sel=1").then_some(101));
    crate::nav::guard(move || open.get().is_some(), move || open.set(None));
    let refresh = RwSignal::new(0_u32);
    view! {
        {move || match open.get() {
            Some(id) => view! {
                <OrderView lang=lang id=id done=Callback::new(move |changed| {
                    open.set(None);
                    if changed { refresh.update(|n| *n += 1); }
                }) />
            }.into_any(),
            None => {
                let _ = refresh.get();
                view! { <OrderList lang=lang open=open /> }.into_any()
            }
        }}
    }
}

#[component]
fn OrderList(lang: RwSignal<Lang>, open: RwSignal<Option<u64>>) -> impl IntoView {
    let items: RwSignal<Vec<OrderItem>> = RwSignal::new(Vec::new());
    let total = RwSignal::new(0_u32);
    let page = RwSignal::new(1_u32);
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let filter = RwSignal::new(0_usize);
    let query = RwSignal::new(String::new());
    let reload = move || {
        page.set(1);
        load_orders(
            filter.get_untracked(),
            query.get_untracked(),
            1,
            items,
            total,
            st,
            err,
        );
    };
    reload();
    let more = move |_| {
        let n = page.get_untracked() + 1;
        page.set(n);
        load_orders(
            filter.get_untracked(),
            query.get_untracked(),
            n,
            items,
            total,
            st,
            err,
        );
    };
    view! {
        <section class="wy-posts">
            <label class="wy-search wy-glass">
                <Icon name="search" class="wy-ic--sm" />
                <input
                    type="search"
                    enterkeyhint="search"
                    placeholder=move || t(lang.get(), "shop.search.o")
                    prop:value=move || query.get()
                    on:input=move |e| { query.set(event_target_value(&e)); crate::live::after_quiet("orders.q", reload); }
                    on:keydown=move |e| { if e.key() == "Enter" { reload(); } }
                />
            </label>
            <div class="wy-pill-row">
                {ORDER_FILTERS.iter().enumerate().map(|(i, id)| {
                    let key = format!("shop.of.{id}");
                    view! {
                        <button
                            class="wy-pill wy-pill--lg wy-pill--neutral"
                            class:is-selected=move || filter.get() == i
                            aria-pressed=move || (filter.get() == i).to_string()
                            on:click=move |_| { filter.set(i); reload(); }
                        >{move || t(lang.get(), &key)}</button>
                    }
                }).collect_view()}
            </div>
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| reload());
                match st.get() {
                    St::Loading if items.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "bag", "shop.none.o", retry),
                    St::Failed if items.with(Vec::is_empty) => state_view(l, Shell::Failed, &err.get(), "bag", "shop.none.o", retry),
                    _ if items.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "bag", "shop.none.o", retry),
                    _ => view! {
                        <div class="wy-lstack">
                            {items.get().into_iter().map(|o| {
                                let id = o.id;
                                let title = format!("#{} {}", num(l, &o.number), o.customer);
                                let sub = format!("{} · {} {}", day(l, &o.date), num(l, &o.items.to_string()), t(l, "shop.o.items"));
                                let amount = money(l, &o.total, &o.currency);
                                let mut acts = Vec::new();
                                if o.status != "completed" && o.status != "cancelled" {
                                    for (new_status, icon, key, tone_) in [("completed", "check", "swipe.complete", "success"), ("cancelled", "ban", "swipe.cancel", "danger")] {
                                        acts.push(Act {
                                            icon,
                                            label: t(l, key),
                                            tone: tone_,
                                            run: Callback::new(move |()| {
                                                leptos::task::spawn_local(async move {
                                                    let args = json!({"method": "POST", "path": format!("wpyar/v1/orders/{id}/status"), "body": shop::status_body(new_status)});
                                                    if crate::ipc::invoke("api_send", args).await.is_ok() {
                                                        items.update(|v| {
                                                            if let Some(x) = v.iter_mut().find(|x| x.id == id) {
                                                                x.status = new_status.to_owned();
                                                            }
                                                        });
                                                    }
                                                });
                                            }),
                                        });
                                    }
                                }
                                view! {
                                    <SwipeRow actions=acts on_tap=Callback::new(move |()| open.set(Some(id)))>
                                        <span class="wy-row__icon"><Icon name="bag" class="wy-ic--sm" /></span>
                                        <span class="wy-row__body">
                                            <span class="wy-row__title" dir="auto">{title}</span>
                                            <span class="wy-row__sub wy-t-footnote wy-muted">{sub}</span>
                                        </span>
                                        <span class="wy-row__trail wy-t-footnote wy-u-1c9f41">
                                            <span>{amount}</span>
                                            <span class=format!("wy-pill {}", tone(&o.status))>{status_label(l, &o.status)}</span>
                                        </span>
                                    </SwipeRow>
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

/// Order detail: summary, contact buttons, items, status change, notes timeline.
#[component]
fn OrderView(lang: RwSignal<Lang>, id: u64, done: Callback<bool>) -> impl IntoView {
    let detail: RwSignal<Option<OrderDetail>> = RwSignal::new(None);
    let extra: RwSignal<wpyar_core::shopdepth::OrderExtra> = RwSignal::new(Default::default());
    let notes: RwSignal<Vec<OrderNote>> = RwSignal::new(Vec::new());
    let err = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let changed = RwSignal::new(false);
    let text = RwSignal::new(String::new());
    let to_customer = RwSignal::new(false);
    let load_notes = move || {
        if demo_requested() {
            notes.set(shop::parse_notes(&demo(DEMO_NOTES)));
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(v) = crate::ipc::invoke(
                "api_get",
                json!({"path": format!("wpyar/v1/orders/{id}/notes")}),
            )
            .await
            {
                notes.set(shop::parse_notes(&v["data"]));
            }
        });
    };
    if demo_requested() {
        detail.set(shop::parse_order_detail(&demo(DEMO_ORDER)));
        extra.set(wpyar_core::shopdepth::parse_order_extra(&demo(DEMO_ORDER)));
    } else {
        leptos::task::spawn_local(async move {
            match crate::ipc::invoke("api_get", json!({"path": format!("wpyar/v1/orders/{id}")}))
                .await
            {
                Ok(v) => {
                    extra.set(wpyar_core::shopdepth::parse_order_extra(&v["data"]));
                    detail.set(shop::parse_order_detail(&v["data"]));
                }
                Err(k) => err.set(k),
            }
        });
    }
    load_notes();
    let set_status = move |s: String| {
        if busy.get_untracked() {
            return;
        }
        if demo_requested() {
            detail.update(|d| {
                if let Some(d) = d {
                    d.head.status = s;
                }
            });
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            let args = json!({"method": "POST", "path": format!("wpyar/v1/orders/{id}/status"), "body": shop::status_body(&s)});
            match crate::ipc::invoke("api_send", args).await {
                Ok(v) => {
                    if let Some(d) = shop::parse_order_detail(&v["data"])
                        .or_else(|| shop::parse_order_detail(&v))
                    {
                        detail.set(Some(d));
                    }
                    changed.set(true);
                    load_notes();
                }
                Err(k) => err.set(k),
            }
            busy.set(false);
        });
    };
    let add_note = move |_| {
        let Some(body) = shop::note_body(&text.get_untracked(), to_customer.get_untracked()) else {
            return;
        };
        if busy.get_untracked() {
            return;
        }
        if demo_requested() {
            text.set(String::new());
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            let args = json!({"method": "POST", "path": format!("wpyar/v1/orders/{id}/notes"), "body": body});
            match crate::ipc::invoke("api_send", args).await {
                Ok(_) => {
                    text.set(String::new());
                    load_notes();
                }
                Err(k) => err.set(k),
            }
            busy.set(false);
        });
    };
    view! {
        <section class="wy-editor">
            <button class="wy-btn wy-btn--plain" on:click=move |_| done.run(changed.get_untracked())>
                <Icon name="chevl" class="wy-ic--sm" />{move || t(lang.get(), "shop.back")}
            </button>
            {move || {
                let l = lang.get();
                let Some(d) = detail.get() else {
                    let e = err.get();
                    return view! { <p class="wy-muted">{if e.is_empty() { t(l, "shop.loading") } else { t(l, &e) }}</p> }.into_any();
                };
                let head = format!("#{} · {}", num(l, &d.head.number), money(l, &d.head.total, &d.head.currency));
                let cur_code = d.head.currency.clone();
                let cur = d.head.status.clone();
                view! {
                    <section class="wy-card wy-ohead">
                        <div class="wy-ohead__row">
                            <h2 class="wy-t-title3">{head}</h2>
                            <span class=format!("wy-pill {}", tone(&cur))>{status_label(l, &cur)}</span>
                        </div>
                        <p class="wy-t-footnote wy-muted">{day(l, &d.head.date)}" · "{pay_label(l, &d.payment)}</p>
                    </section>
                    <section class="wy-card">
                        <div class="wy-t-footnote wy-muted">{t(l, "shop.o.customer")}</div>
                        <div class="wy-t-body" dir="auto">{d.name.clone()}</div>
                        {(!d.address.is_empty()).then(|| view! { <p class="wy-t-footnote wy-muted wy-ltr-text" dir="auto">{d.address.clone()}</p> })}
                        {crate::shopmore::contact(l, &d.phone, &d.email)}
                        {(!d.customer_note.is_empty()).then(|| view! {
                            <div class="wy-t-footnote wy-muted">{t(l, "shop.o.cnote")}</div>
                            <p class="wy-t-body wy-ltr-text" dir="auto">{d.customer_note.clone()}</p>
                        })}
                    </section>
                    <section class="wy-card">
                        <div class="wy-t-footnote wy-muted">{t(l, "shop.o.lines")}</div>
                        {d.lines.iter().map(|x| view! {
                            <div class="wy-row-flex wy-u-daae84">
                                <span class="wy-t-body">{format!("{} × {}", num(l, &x.quantity.to_string()), x.name)}</span>
                                <span class="wy-t-body">{money(l, &x.total, &cur_code)}</span>
                            </div>
                        }).collect_view()}
                    </section>
                    {move || {
                        let x = extra.get();
                        let any = !x.ship_address.is_empty() || !x.discount.is_empty() || !x.tax.is_empty() || !x.ship_total.is_empty();
                        any.then(|| view! {
                            <section class="wy-card">
                                {(!x.ship_address.is_empty()).then(|| view! {
                                    <div class="wy-t-footnote wy-muted">{t(l, "sm.o.shipto")}</div>
                                    <p class="wy-t-body" dir="auto">{format!("{} {}", x.ship_name, x.ship_address)}</p>
                                })}
                                {(!x.ship_total.is_empty()).then(|| view! {
                                    <div class="wy-row-flex wy-u-daae84"><span class="wy-t-body">{format!("{} {}", t(l, "sm.o.ship"), x.methods)}</span><span class="wy-t-body">{money(l, &x.ship_total, &cur_code)}</span></div>
                                })}
                                {(!x.discount.is_empty()).then(|| view! {
                                    <div class="wy-row-flex wy-u-daae84"><span class="wy-t-body">{t(l, "sm.o.disc")}</span><span class="wy-t-body">{money(l, &x.discount, &cur_code)}</span></div>
                                })}
                                {(!x.tax.is_empty()).then(|| view! {
                                    <div class="wy-row-flex wy-u-daae84"><span class="wy-t-body">{t(l, "sm.o.tax")}</span><span class="wy-t-body">{money(l, &x.tax, &cur_code)}</span></div>
                                })}
                            </section>
                        })
                    }}
                    <section class="wy-card">
                        <div class="wy-t-footnote wy-muted">{t(l, "shop.o.status")}</div>
                        <div class="wy-pill-row">
                            {d.statuses.iter().map(|(sid, label)| {
                                let sid2 = sid.clone();
                                let selected = *sid == cur;
                                let text = { let s = status_label(l, sid); if s == *sid { label.clone() } else { s } };
                                view! {
                                    <button
                                        class=format!("wy-pill wy-pill--lg {}", tone(sid))
                                        class:is-selected=selected
                                        aria-pressed=selected.to_string()
                                        prop:disabled=move || busy.get()
                                        on:click=move |_| set_status(sid2.clone())
                                    >{text}</button>
                                }
                            }).collect_view()}
                        </div>
                    </section>
                }.into_any()
            }}
            <section class="wy-card">
                <div class="wy-t-footnote wy-muted">{move || t(lang.get(), "shop.o.timeline")}</div>
                {move || {
                    let l = lang.get();
                    let n = notes.get();
                    if n.is_empty() {
                        view! { <p class="wy-muted">{t(l, "shop.o.nonotes")}</p> }.into_any()
                    } else {
                        n.into_iter().map(|x| view! {
                            <div class="wy-row-flex wy-u-98d27a">
                                <span class="wy-t-body" dir="auto">{x.note.clone()}</span>
                                <span class="wy-t-footnote wy-muted">{day(l, &x.date)}" · "{x.author.clone()}{x.customer_note.then(|| format!(" · {}", t(l, "shop.o.cust")))}</span>
                            </div>
                        }).collect_view().into_any()
                    }
                }}
                <label class="wy-field">
                    <span class="wy-field__box">
                        <input type="text" placeholder=move || t(lang.get(), "shop.o.note.ph")
                            prop:value=move || text.get() on:input=move |e| text.set(event_target_value(&e)) />
                    </span>
                </label>
                <label class="wy-row-flex wy-u-daae84">
                    <span class="wy-t-body">{move || t(lang.get(), "shop.o.note.cust")}</span>
                    <input class="wy-switch" type="checkbox" role="switch" prop:checked=move || to_customer.get()
                        on:change=move |e| to_customer.set(event_target_checked(&e)) />
                </label>
                <button class="wy-btn wy-btn--primary" prop:disabled=move || busy.get() on:click=add_note>
                    {move || t(lang.get(), "shop.o.note.add")}
                </button>
            </section>
            {move || { let e = err.get(); (!e.is_empty() && detail.with(Option::is_some)).then(|| view! { <p class="wy-muted" role="status">{t(lang.get(), &e)}</p> }) }}
        </section>
    }
}

/// Gateway titles come from WooCommerce in English; translate the common ones.
fn pay_label(l: Lang, s: &str) -> String {
    if l != Lang::Fa {
        return s.to_string();
    }
    match s.trim().to_lowercase().as_str() {
        "card" | "credit card" | "debit card" => "کارت بانکی".into(),
        "cash on delivery" => "پرداخت در محل".into(),
        "bank transfer" | "direct bank transfer" => "انتقال بانکی".into(),
        "cheque" | "check payments" => "چک".into(),
        _ => s.to_string(),
    }
}
