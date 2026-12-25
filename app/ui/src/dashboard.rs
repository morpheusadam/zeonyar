//! Home tab: stat cards with deltas, orders ring, sales chart (day/week/month), quick actions,
//! "needs you" feed, bell badge, editable layout (reorder/hide), pull to refresh.
use crate::icons::Icon;
use leptos::prelude::*;
use serde_json::{json, Value};
use wpyar_core::dashboard::{
    delta_pct, parse_events, short_time, Dashboard, FeedEvent, Layout, ACTIONS,
    MAX_ACTIONS,
};
use wpyar_core::i18n::{t, Lang};

pub(crate) const LAYOUT_KEY: &str = "ui.home_layout";
const PATH: &str = "/wpyar/v1/dashboard";
const EVENTS_PATH: &str = "/wpyar/v1/events?since=0";
/// Sample answer for screenshots (`#demo=1`); same parser as the live answer.
const DEMO: &str = r#"{"posts":{"published":42,"drafts":3,"scheduled":2},"pending_comments":4,"new_form_messages":2,"woocommerce":{"currency":"IRT","sales":{"today":2390000,"yesterday":1980000,"week":14800000,"prev_week":16200000,"month":61500000,"prev_month":48000000},"daily":{"2026-12-10":1200000,"2026-12-11":2100000,"2026-12-12":900000,"2026-12-13":3100000,"2026-12-14":2500000,"2026-12-15":1980000,"2026-12-16":2390000},"order_counts":{"processing":5,"completed":18,"on-hold":1,"cancelled":2},"low_stock":3,"out_of_stock":1,"hourly":[0,0,0,0,0,0,40000,120000,310000,420000,380000,260000,300000,450000,520000,410000,330000,280000,360000,490000,330000,150000,60000,0],"top_products":[{"id":11,"name":"Winter jacket","qty":14,"revenue":8400000},{"id":12,"name":"Wool scarf","qty":22,"revenue":4400000},{"id":13,"name":"Leather boots","qty":5,"revenue":3900000},{"id":14,"name":"Gloves","qty":17,"revenue":2550000}],"week_orders":31}}"#;

const DEMO_EVENTS: &str = r#"{"events":[{"id":1,"type":"order","title":"Order #1042","created_at":"2026-12-16 09:12:00"},{"id":2,"type":"comment","title":"New comment on Winter offers","created_at":"2026-12-16 10:40:00"},{"id":3,"type":"form","title":"Contact form: Sara","created_at":"2026-12-16 11:05:00"},{"id":4,"type":"summary","title":"Morning summary","created_at":"2026-12-16 08:00:00"},{"id":5,"type":"security","title":"New administrator","created_at":"2026-12-16 11:30:00"}],"next":5}"#;

pub fn demo_requested() -> bool {
    web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .is_some_and(|h| h.contains("demo=1"))
}

use crate::fmt::num;
pub(crate) fn money(lang: Lang, v: f64, code: &str) -> String {
    crate::fmt::money_f(lang, v, code)
}
fn delta_view(lang: Lang, cur: f64, prev: f64) -> AnyView {
    let Some(pct) = delta_pct(cur, prev) else {
        return ().into_any();
    };
    let (cls, arrow, text) = match Some(pct) {
        Some(p) if p > 0 => ("up", "▲", num(lang, &format!("{p}%"))),
        Some(p) if p < 0 => ("down", "▼", num(lang, &format!("{}%", -p))),
        Some(_) => ("flat", "–", num(lang, "0%")),
        None => ("flat", "–", t(lang, "dash.nodelta")),
    };
    view! {
        <span class=format!("wy-delta wy-delta--{cls}")>
            <span aria-hidden="true">{arrow}</span>{text}
        </span>
    }
    .into_any()
}

fn empty_note(text: String) -> AnyView {
    view! { <p class="wy-w__empty">{text}</p> }.into_any()
}

/// Loading placeholder shaped like the widgets that will replace it.
fn widgets_skeleton(label: String) -> AnyView {
    view! {
        <div class="wy-dash-skel wy-w-skel" aria-busy="true" aria-label=label>
            <section class="wy-w"><span class="wy-sk wy-sk--line"></span><span class="wy-sk wy-sk--num"></span></section>
            <section class="wy-w"><span class="wy-sk wy-sk--line"></span><span class="wy-sk wy-sk--card wy-w-skel__plot"></span></section>
            <section class="wy-w"><span class="wy-sk wy-sk--line"></span><span class="wy-sk wy-sk--bar"></span><span class="wy-sk wy-sk--line"></span><span class="wy-sk wy-sk--line"></span></section>
        </div>
    }
    .into_any()
}

pub(crate) fn stat(
    icon: &'static str,
    label: String,
    value: String,
    u: String,
    d: impl IntoView,
) -> impl IntoView {
    view! {
        <article class="wy-stat">
            <div class="wy-stat__top">
                <span class="wy-stat__label">{label}</span>
                <span class="wy-stat__tile"><Icon name=icon class="wy-ic--sm" /></span>
            </div>
            <div>
                <span class="wy-stat__value wy-cu">{value}</span>
                {(!u.is_empty()).then(|| view! { <span class="wy-stat__unit">{u}</span> })}
            </div>
            {d}
        </article>
    }
}

fn load_layout(layout: RwSignal<Layout>) {
    leptos::task::spawn_local(async move {
        if let Ok(v) = crate::ipc::invoke("secret_get", json!({"key": LAYOUT_KEY})).await {
            if let Some(s) = v.as_str() {
                layout.set(Layout::from_json(s));
            }
        }
    });
}

fn save_layout(l: &Layout) {
    let s = l.to_json();
    leptos::task::spawn_local(async move {
        let _ = crate::ipc::invoke("secret_set", json!({"key": LAYOUT_KEY, "value": s})).await;
    });
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Status {
    Loading,
    Ok,
    Cached,
    Failed,
}

/// Live feed; needs the relay/events table, so any failure just leaves the feed hidden.
fn load_events(feed: RwSignal<Vec<FeedEvent>>) {
    if demo_requested() {
        if let Ok(v) = serde_json::from_str::<Value>(DEMO_EVENTS) {
            feed.set(parse_events(&v, 5));
        }
        return;
    }
    leptos::task::spawn_local(async move {
        if let Ok(v) = crate::ipc::invoke("api_get", json!({"path": EVENTS_PATH})).await {
            feed.set(parse_events(&v["data"], 5));
        }
    });
}

/// White-label brand from the plugin page; any failure keeps the app defaults.
fn load_brand(brand: RwSignal<Option<wpyar_core::brand::Brand>>) {
    if demo_requested() {
        return;
    }
    leptos::task::spawn_local(async move {
        let mut b = match crate::ipc::invoke("api_get", json!({"path": "wpyar/v1/brand"})).await {
            Ok(v) => wpyar_core::brand::Brand::parse(&v["data"]),
            Err(_) => wpyar_core::brand::Brand::parse(&Value::Null),
        };
        // No brand name or logo set: use the site's own title and logo.
        if b.name.is_empty() || b.logo.is_empty() {
            if let Ok(v) = crate::ipc::invoke("api_get", json!({"path": "wpyar/v1/site"})).await {
                b = b.or_site(&v["data"]);
            }
        }
        if !b.is_empty() {
            brand.set(Some(b));
        }
    });
}

pub(crate) fn refresh(
    data: RwSignal<Option<Dashboard>>,
    status: RwSignal<Status>,
    err: RwSignal<String>,
) {
    if demo_requested() {
        if let Ok(v) = serde_json::from_str::<Value>(DEMO) {
            data.set(Some(Dashboard::parse(&v)));
            status.set(Status::Ok);
        }
        return;
    }
    status.set(Status::Loading);
    leptos::task::spawn_local(async move {
        match crate::ipc::invoke("api_get", json!({"path": PATH})).await {
            Ok(v) => {
                data.set(Some(Dashboard::parse(&v["data"])));
                status.set(if v["cached"].as_bool() == Some(true) {
                    Status::Cached
                } else {
                    Status::Ok
                });
            }
            Err(k) => {
                err.set(k);
                status.set(Status::Failed);
            }
        }
    });
}

/// `go(tab)` jumps to another tab (quick actions, feed rows).
#[component]
pub fn Home(lang: RwSignal<Lang>, go: Callback<usize>) -> impl IntoView {
    let data: RwSignal<Option<Dashboard>> = RwSignal::new(None);
    let status = RwSignal::new(Status::Loading);
    let err = RwSignal::new(String::new());
    let feed: RwSignal<Vec<FeedEvent>> = RwSignal::new(Vec::new());
    let layout = RwSignal::new(Layout::default());
    let range = RwSignal::new(1_usize);
    let editing = RwSignal::new(false);
    let brand: RwSignal<Option<wpyar_core::brand::Brand>> = RwSignal::new(None);
    load_brand(brand);
    let pull = RwSignal::new(0_i32);
    let start_y = RwSignal::new(None::<i32>);
    load_layout(layout);
    refresh(data, status, err);
    if let Some(w) = use_context::<crate::shop::Woo>() {
        Effect::new(move |_| {
            if let Some(d) = data.get() {
                w.0.set(d.woo);
            }
        });
    }
    load_events(feed);
    crate::chat::refresh_unread();
    // Back from the background: news that arrived meanwhile shows without a manual pull.
    let wake = window_event_listener(leptos::ev::visibilitychange, move |_| {
        if web_sys::window().and_then(|w| w.document()).is_some_and(|d| !d.hidden()) {
            load_events(feed);
        }
    });
    on_cleanup(move || wake.remove());
    // Entrance motion plays once: after the first data it is switched off for later re-renders.
    let settled = RwSignal::new(false);
    Effect::new(move |prev: Option<bool>| {
        let has = data.with(Option::is_some);
        if has && prev != Some(true) {
            if let Some(w) = web_sys::window() {
                use wasm_bindgen::JsCast;
                let count = wasm_bindgen::closure::Closure::once_into_js(|| {
                    let _ = crate::glue::call("countUp", &[]);
                });
                let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(
                    count.unchecked_ref(),
                    60,
                );
                let cb = wasm_bindgen::closure::Closure::once_into_js(move || settled.set(true));
                let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(
                    cb.unchecked_ref(),
                    1200,
                );
            }
        }
        has
    });

    let tr = move |k: &str| t(lang.get(), k);
    let on_start = move |e: leptos::ev::TouchEvent| {
        // The shell scrolls inside `.wy-scroll`, not the window.
        let at_top = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.query_selector(".wy-scroll").ok().flatten())
            .is_none_or(|el| el.scroll_top() <= 0);
        start_y.set(if at_top {
            e.touches().get(0).map(|t| t.client_y())
        } else {
            None
        });
    };
    let on_move = move |e: leptos::ev::TouchEvent| {
        if let (Some(y0), Some(t0)) = (start_y.get(), e.touches().get(0)) {
            pull.set((t0.client_y() - y0).clamp(0, 90));
        }
    };
    let on_end = move |_| {
        if pull.get() >= 64 {
            refresh(data, status, err);
            load_events(feed);
            crate::chat::refresh_unread();
        }
        pull.set(0);
        start_y.set(None);
    };

    let body = move || {
        let l = lang.get();
        let Some(d) = data.get() else {
            return match status.get() {
                Status::Failed if err.get() == "err.no_plugin" => view! {
                    <section class="wy-error wy-card wy-dash-noplugin">
                        <span class="wy-empty__icon"><Icon name="alert" class="wy-ic--lg" /></span>
                        <h2 class="wy-t-headline">{t(l, "dash.noplugin_title")}</h2>
                        <p>{t(l, "dash.noplugin_text")}</p>
                        <crate::plugin::PluginDownload lang=lang />
                        <button class="wy-btn wy-btn--primary" on:click=move |_| refresh(data, status, err)>
                            <Icon name="refresh" class="wy-ic--sm" />{t(l, "dash.retry")}
                        </button>
                    </section>
                }
                .into_any(),
                Status::Failed => view! {
                    <section class="wy-error wy-card">
                        <span class="wy-empty__icon"><Icon name="alert" class="wy-ic--lg" /></span>
                        <p>{t(l, &err.get())}</p>
                        <button class="wy-btn wy-btn--primary" on:click=move |_| refresh(data, status, err)>
                            <Icon name="refresh" class="wy-ic--sm" />{t(l, "dash.retry")}
                        </button>
                    </section>
                }
                .into_any(),
                _ => widgets_skeleton(t(l, "dash.loading")),
            };
        };
        let cur = d.currency.clone();
        let lay = layout.get();
        let (order, actions) = (lay.visible(), lay.actions);
        order
            .into_iter()
            .filter_map(|id| card(id.as_str(), l, &d, &cur, range, go, &feed.get(), &actions))
            .collect_view()
            .into_any()
    };

    let armed = move || pull.get() >= 64;
    view! {
        <style>{CSS}</style>
        <style>{WIDGET_CSS}</style>
        <div class="wy-dash" class:wy-dash--static=move || settled.get() on:touchstart=on_start on:touchmove=on_move on:touchend=on_end>
            <div class="wy-dash__pull" style=move || format!("block-size:{}px", pull.get() / 2)>
                <span class="wy-pull__ring" class:is-armed=armed style=move || format!("--p:{}", pull.get())></span>
            </div>
            <header class="wy-dash__head">
                {move || brand.get().filter(|b| !b.logo.is_empty()).map(|b| view! {
                    <img class="wy-dash__logo wy-u-e11eb5" src=b.logo alt="" decoding="async" />
                })}
                <h1 class="wy-sr-only">{move || match brand.get() {
                    Some(b) if !b.name.is_empty() => b.name,
                    _ => tr("tab.dashboard"),
                }}</h1>
                <p class="wy-t-footnote wy-muted wy-dash__status">{move || match status.get() {
                    Status::Cached => tr("dash.cached"),
                    Status::Loading => tr("dash.loading"),
                    _ => String::new(),
                }}</p>
                <div class="wy-dash__tools">
                    <button class="wy-pillbtn" type="button" on:click=move |_| editing.set(true)>
                        <Icon name="edit" class="wy-ic--sm" />{move || tr("dash.edit")}
                    </button>
                    {move || {
                        let n = data.get().map_or(0, |d| d.attention());
                        (n > 0).then(|| view! {
                            <button class="wy-pillbtn wy-pillbtn--hot" type="button" aria-label=move || tr("dash.alerts") on:click=move |_| go.run(4)>
                                <Icon name="bell" class="wy-ic--sm" />{move || tr("dash.attention")}
                                <span class="wy-pillbtn__n">{num(lang.get(), &n.to_string())}</span>
                            </button>
                        })
                    }}
                </div>
            </header>
            {body}
            {move || editing.get().then(|| edit_sheet(lang, layout, editing))}
        </div>
    }
}

#[allow(clippy::too_many_arguments)]
fn card(
    id: &str,
    l: Lang,
    d: &Dashboard,
    cur: &str,
    range: RwSignal<usize>,
    go: Callback<usize>,
    feed: &[FeedEvent],
    actions: &[String],
) -> Option<AnyView> {
    let cur = cur.to_owned();
    Some(match id {
        "stats" if d.woo => {
            let (c, p) = d.pair(0);
            let (wc, wp) = d.pair(1);
            view! {
                <div class="wy-grid-2 wy-grid-2--hero">
                    {stat("wallet", t(l, "dash.sales_today"), money(l, c, &cur), String::new(), delta_view(l, c, p))}
                    {stat("trend", t(l, "dash.sales_week"), money(l, wc, &cur), String::new(), delta_view(l, wc, wp))}
                </div>
            }
            .into_any()
        }
        "stats" => view! {
            <div class="wy-grid-2">
                {stat("file", t(l, "dash.published"), num(l, &d.published.to_string()), String::new(), view! { <span class="wy-delta wy-delta--flat">{num(l, &format!("{} {}", d.drafts, t(l, "dash.drafts")))}</span> })}
                {stat("msg", t(l, "dash.comments"), num(l, &d.pending_comments.to_string()), String::new(), view! { <span class="wy-delta wy-delta--flat">{t(l, "dash.pending")}</span> })}
            </div>
        }
        .into_any(),
        "compare" if d.woo => {
            let (a, b) = (d.today, d.yesterday);
            let max = a.max(b);
            let pct = move |v: f64| if max > 0.0 { (v / max * 100.0).round() } else { 0.0 };
            let body = if max <= 0.0 {
                empty_note(t(l, "dash.hours_empty"))
            } else {
                view! {
                    <div class="wy-cmp">
                        <div class="wy-cmp__row">
                            <span class="wy-cmp__lbl">{t(l, "dash.today")}</span>
                            <span class="wy-cmp__bar"><i style=format!("--w:{}%", pct(a))></i></span>
                            <span class="wy-cmp__v wy-cu">{money(l, a, &cur)}</span>
                        </div>
                        <div class="wy-cmp__row is-prev">
                            <span class="wy-cmp__lbl">{t(l, "dash.yesterday")}</span>
                            <span class="wy-cmp__bar"><i style=format!("--w:{}%", pct(b))></i></span>
                            <span class="wy-cmp__v">{money(l, b, &cur)}</span>
                        </div>
                    </div>
                }
                .into_any()
            };
            view! {
                <section class="wy-w">
                    <div class="wy-w__head">
                        <h3 class="wy-w__t">{t(l, "dash.compare")}</h3>
                        {delta_view(l, a, b)}
                    </div>
                    {body}
                </section>
            }
            .into_any()
        }
        "goal" if d.woo && d.goal_percent().is_some() => {
            let p = d.goal_percent().unwrap_or(0);
            let shown = p.min(100);
            view! {
                <section class="wy-w wy-goal">
                    <svg class="wy-goal__ring" viewBox="0 0 64 64" role="img" aria-label=num(l, &format!("{p}%"))>
                        <circle class="wy-goal__track" cx="32" cy="32" r="28" />
                        <circle class="wy-goal__arc" cx="32" cy="32" r="28" pathLength="100" style=format!("--v:{}", 100 - shown) />
                    </svg>
                    <div class="wy-goal__txt">
                        <h3 class="wy-w__t">{t(l, "dash.goal")}</h3>
                        <div class="wy-goal__pct wy-cu">{num(l, &format!("{p}%"))}</div>
                        <div class="wy-t-footnote wy-muted">{format!("{} {}", t(l, "dash.goal_of"), money(l, d.prev_month, &cur))}</div>
                    </div>
                </section>
            }
            .into_any()
        }
        "orders" if d.woo => {
            let shares = d.status_shares();
            let body = if shares.is_empty() {
                empty_note(t(l, "dash.orders_empty"))
            } else {
                let seg = shares
                    .iter()
                    .map(|(k, _, sh)| view! { <i data-s=k.clone() style=format!("--w:{:.1}", sh * 100.0)></i> })
                    .collect_view();
                let legend = shares
                    .iter()
                    .map(|(k, n, _)| {
                        let tr = t(l, &format!("shop.os.{k}"));
                        let label = if tr.starts_with("shop.os.") { k.clone() } else { tr };
                        view! {
                            <li><i class="wy-sw" data-s=k.clone()></i><span>{label}</span><b>{num(l, &n.to_string())}</b></li>
                        }
                    })
                    .collect_view();
                view! {
                    <div class="wy-sbar" role="img" aria-label=t(l, "dash.orders")>{seg}</div>
                    <ul class="wy-legend">{legend}</ul>
                }
                .into_any()
            };
            view! {
                <section class="wy-w">
                    <div class="wy-w__head">
                        <h3 class="wy-w__t">{t(l, "dash.orders")}</h3>
                        <span class="wy-w__meta">{num(l, &format!("{} {} · {} {}", d.open_orders(), t(l, "dash.open"), d.total_orders(), t(l, "dash.total")))}</span>
                    </div>
                    {body}
                </section>
            }
            .into_any()
        }
        "sales" if d.woo => {
            let sel = range;
            view! {
                <section class="wy-w">
                    <div class="wy-w__head">
                        <h3 class="wy-w__t">{t(l, "dash.sales")}</h3>
                        <div class="wy-seg" role="radiogroup">
                            {["dash.day", "dash.week", "dash.month"].into_iter().enumerate().map(|(i, k)| view! {
                                <label class="wy-seg__item">
                                    <input type="radio" name="range" prop:checked=move || sel.get() == i on:change=move |_| sel.set(i) />
                                    <span>{t(l, k)}</span>
                                </label>
                            }).collect_view()}
                        </div>
                    </div>
                    {
                        let d = d.clone();
                        move || {
                            let r = sel.get();
                            let (c, p) = d.pair(r);
                            let plot = if r == 2 {
                                let bars = d.bars(r);
                                let last = bars.len().saturating_sub(1);
                                view! {
                                    <div class="wy-chart__plot" role="img" aria-label=t(l, "dash.sales")>
                                        {bars.into_iter().enumerate().map(|(i, h)| view! {
                                            <div class=if i == last { "wy-bar is-active" } else { "wy-bar" } style=format!("--h:{h}")></div>
                                        }).collect_view()}
                                    </div>
                                }
                                .into_any()
                            } else {
                                let vals = d.line_values(r);
                                if vals.is_empty() {
                                    empty_note(t(l, "dash.sales_empty"))
                                } else {
                                    let labels: Vec<String> = if r == 0 {
                                        (0..vals.len()).map(|h| crate::fmt::num(l, &format!("{h:02}:00"))).collect()
                                    } else {
                                        d.daily.iter().map(|x| crate::fmt::date(l, &x.0)).collect()
                                    };
                                    let cur = d.currency.clone();
                                    let fmt = Callback::new(move |v: f64| money(l, v, &cur));
                                    view! { <crate::chart::LineChart lang=l vals labels fmt from_zero=true aria=t(l, "dash.sales") /> }
                                    .into_any()
                                }
                            };
                            view! {
                                <div class="wy-w__swap">
                                    <div class="wy-w__big">{money(l, c, &d.currency)}</div>
                                    {delta_view(l, c, p)}
                                    {plot}
                                </div>
                            }
                        }
                    }
                </section>
            }
            .into_any()
        }
        "top" if d.woo => {
            let rows = d
                .top
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    view! {
                        <li class="wy-top__row">
                            <span class="wy-top__n">{num(l, &(i + 1).to_string())}</span>
                            <span class="wy-top__name">{p.name.clone()}</span>
                            <span class="wy-top__qty">{num(l, &format!("{} {}", p.qty, t(l, "dash.sold")))}</span>
                            <span class="wy-top__rev">{money(l, p.revenue, &cur)}</span>
                        </li>
                    }
                })
                .collect_view();
            let body = if d.top.is_empty() {
                empty_note(t(l, "dash.top_empty"))
            } else {
                view! { <ol class="wy-top">{rows}</ol> }.into_any()
            };
            view! {
                <section class="wy-w">
                    <div class="wy-w__head"><h3 class="wy-w__t">{t(l, "dash.top")}</h3></div>
                    {body}
                </section>
            }
            .into_any()
        }
        "hours" if d.woo => {
            let lv = d.hour_levels();
            let body = if lv.is_empty() {
                empty_note(t(l, "dash.hours_empty"))
            } else {
                view! {
                    <div class="wy-heat" dir="ltr" role="img" aria-label=t(l, "dash.hours")>
                        {lv.into_iter().enumerate().map(|(i, n)| view! {
                            <i data-l=n.to_string() style=format!("--i:{i}")></i>
                        }).collect_view()}
                    </div>
                    <div class="wy-heat__ax" dir="ltr">
                        <span>{num(l, "0")}</span><span>{num(l, "6")}</span><span>{num(l, "12")}</span><span>{num(l, "18")}</span><span>{num(l, "24")}</span>
                    </div>
                    <div class="wy-heat__key">
                        <span>{t(l, "dash.hour_low")}</span>
                        <span class="wy-heat__scale" dir="ltr"><i data-l="1"></i><i data-l="2"></i><i data-l="3"></i><i data-l="4"></i></span>
                        <span>{t(l, "dash.hour_high")}</span>
                    </div>
                }
                .into_any()
            };
            view! {
                <section class="wy-w">
                    <div class="wy-w__head"><h3 class="wy-w__t">{t(l, "dash.hours")}</h3></div>
                    {body}
                </section>
            }
            .into_any()
        }
        "actions" => {
            let items: Vec<(&str, &str, &str, usize)> = actions
                .iter()
                .filter_map(|id| ACTIONS.iter().find(|a| a.0 == id))
                .filter(|a| crate::shell::app_cfg().tab_visible(a.3))
                .map(|a| (a.0, a.1, a.2, a.3))
                .collect();
            view! {
                <section class="wy-card wy-qa">
                    {items.into_iter().map(|(aid, ic, k, tab)| view! {
                        <button class="wy-qa__item" type="button" on:click=move |_| {
                            if aid == "new_product" { crate::shop::open_new_next(); }
                            go.run(tab)
                        }>
                            <span class="wy-stat__tile"><Icon name=ic /></span>
                            <span>{t(l, k)}</span>
                        </button>
                    }).collect_view()}
                </section>
            }
            .into_any()
        }
        "attention" | "activity" => {
            let rows: Vec<(&str, String, u32, usize)> = if id == "attention" {
                vec![
                    ("msg", t(l, "dash.comments"), d.pending_comments, 4),
                    ("mail", t(l, "dash.forms"), d.new_forms, 4),
                    ("box", t(l, "dash.low_stock"), d.low_stock + d.out_of_stock, 2),
                    ("bag", t(l, "dash.open_orders"), d.open_orders(), 3),
                ]
            } else {
                vec![
                    ("file", t(l, "dash.published"), d.published, 1),
                    ("file", t(l, "dash.drafts"), d.drafts, 1),
                    ("cloud", t(l, "dash.scheduled"), d.scheduled, 1),
                ]
            };
            let title = t(l, if id == "attention" { "dash.attention" } else { "dash.activity" });
            let recent: Vec<(&'static str, String, String, String)> = if id == "activity" {
                feed.iter()
                    .map(|e| {
                        let (ic, k) = match e.kind.as_str() {
                            "order" => ("bag", "dash.ev.order"),
                            "comment" => ("msg", "dash.ev.comment"),
                            "form" => ("mail", "dash.ev.form"),
                            "summary" => ("trend", "dash.ev.summary"),
                            "security" => ("alert", "dash.ev.security"),
                            "work" => ("check", "dash.ev.work"),
                            _ => ("box", "dash.ev.low_stock"),
                        };
                        (ic, t(l, k), e.title.clone(), num(l, &short_time(&e.at)))
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let recent_head = (!recent.is_empty()).then(|| t(l, "dash.recent"));
            view! {
                <section class="wy-list">
                    <div class="wy-t-headline wy-dash__lt">{title}</div>
                    {rows.into_iter().map(|(ic, label, n, tab)| view! {
                        <button class="wy-row" type="button" on:click=move |_| go.run(tab)>
                            <span class="wy-row__icon"><Icon name=ic class="wy-ic--sm" /></span>
                            <span class="wy-row__body"><span class="wy-row__title">{label}</span></span>
                            <span class="wy-row__trail">{num(l, &n.to_string())}</span>
                        </button>
                    }).collect_view()}
                    {recent_head.map(|h| view! { <div class="wy-t-footnote wy-muted wy-dash__lt">{h}</div> })}
                    {recent.into_iter().map(|(ic, kind, title, when)| view! {
                        <div class="wy-row wy-dash__ev">
                            <span class="wy-row__icon"><Icon name=ic class="wy-ic--sm" /></span>
                            <span class="wy-row__body">
                                <span class="wy-row__title">{title}</span>
                                <span class="wy-row__sub wy-t-footnote wy-muted">{kind}</span>
                            </span>
                            <span class="wy-row__trail wy-t-footnote">{when}</span>
                        </div>
                    }).collect_view()}
                </section>
            }
            .into_any()
        }
        "fx" if d.woo => view! { <crate::shopmore::FxCard lang=l go=go /> }.into_any(),
        "work" => view! { <crate::work::WorkCard lang=l go=go /> }.into_any(),
        _ => return None,
    })
}

/// op: 0 = show/hide, -1 / 1 = move.
/// op: 0 = on/off, -1 / 1 = move (quick actions).
fn edit_action(layout: RwSignal<Layout>, id: &str, op: i32) {
    layout.update(|l| match op {
        0 => {
            l.toggle_action(id);
        }
        by => l.shift_action(id, by),
    });
    save_layout(&layout.get_untracked());
}

fn edit(layout: RwSignal<Layout>, id: &str, op: i32) {
    layout.update(|l| match op {
        0 => l.toggle(id),
        by => l.shift(id, by),
    });
    save_layout(&layout.get_untracked());
}

fn edit_sheet(
    lang: RwSignal<Lang>,
    layout: RwSignal<Layout>,
    editing: RwSignal<bool>,
) -> impl IntoView {
    view! {
        <div class="wy-scrim is-open" on:click=move |_| editing.set(false)></div>
        <div class="wy-sheet wy-sheet--auto is-open" role="dialog" aria-label=move || t(lang.get(), "dash.edit")>
            <span class="wy-sheet__grab"></span>
            <div class="wy-sheet__title wy-t-headline">{move || t(lang.get(), "dash.edit")}</div>
            <div class="wy-stack wy-stack--tight">
                {move || {
                    let l = lang.get();
                    let cur = layout.get();
                    cur.order.iter().map(|id| {
                        let shown = !cur.is_hidden(id);
                        let name = t(l, &format!("dash.card.{id}"));
                        let (a, b, c) = (id.clone(), id.clone(), id.clone());
                        view! {
                            <div class="wy-dash__edit">
                                <input class="wy-switch" type="checkbox" role="switch" prop:checked=shown
                                    aria-label=name.clone() on:change=move |_| edit(layout, &a, 0) />
                                <span class="wy-dash__name">{name}</span>
                                <button class="wy-iconbtn" type="button" aria-label=t(l, "dash.up") on:click=move |_| edit(layout, &b, -1)>
                                    <span aria-hidden="true">"↑"</span>
                                </button>
                                <button class="wy-iconbtn" type="button" aria-label=t(l, "dash.down") on:click=move |_| edit(layout, &c, 1)>
                                    <span aria-hidden="true">"↓"</span>
                                </button>
                            </div>
                        }
                    }).collect_view()
                }}
                <div class="wy-sheet__title wy-t-headline">{move || t(lang.get(), "dash.card.actions")}</div>
                <p class="wy-t-footnote wy-muted">{move || t(lang.get(), "dash.actions_hint").replace("{n}", &MAX_ACTIONS.to_string())}</p>
                {move || {
                    let l = lang.get();
                    let cur = layout.get();
                    let full = cur.actions.len() >= MAX_ACTIONS;
                    let mut ids: Vec<&str> = cur.actions.iter().map(String::as_str).collect();
                    let rest: Vec<&str> = ACTIONS.iter().map(|a| a.0).filter(|id| !ids.contains(id)).collect();
                    ids.extend(rest);
                    ids.into_iter().map(|id| {
                        let on = cur.actions.iter().any(|a| a == id);
                        let label = ACTIONS.iter().find(|a| a.0 == id).map_or_else(String::new, |a| t(l, a.2));
                        let (a, b, c) = (id.to_owned(), id.to_owned(), id.to_owned());
                        view! {
                            <div class="wy-dash__edit">
                                <input class="wy-switch" type="checkbox" role="switch" prop:checked=on
                                    prop:disabled=!on && full aria-label=label.clone()
                                    on:change=move |_| edit_action(layout, &a, 0) />
                                <span class="wy-dash__name">{label}</span>
                                {on.then(|| view! {
                                    <button class="wy-iconbtn" type="button" aria-label=t(l, "dash.up") on:click=move |_| edit_action(layout, &b, -1)>
                                        <span aria-hidden="true">"↑"</span>
                                    </button>
                                    <button class="wy-iconbtn" type="button" aria-label=t(l, "dash.down") on:click=move |_| edit_action(layout, &c, 1)>
                                        <span aria-hidden="true">"↓"</span>
                                    </button>
                                })}
                            </div>
                        }
                    }).collect_view()
                }}
                <button class="wy-btn wy-btn--primary" type="button" on:click=move |_| editing.set(false)>
                    <Icon name="check" class="wy-ic--sm" />{move || t(lang.get(), "dash.done_edit")}
                </button>
            </div>
        </div>
    }
}

const WIDGET_CSS: &str = include_str!("widgets.css");

const CSS: &str = ".wy-dash{display:flex;flex-direction:column;gap:12px}.wy-dash__head{display:flex;align-items:center;justify-content:space-between;gap:8px}.wy-dash__head h1{margin:0}.wy-dash__head p{margin:2px 0 0}.wy-dash__tools{display:flex;gap:8px}.wy-dash__pull{display:grid;place-items:center;overflow:hidden;transition:block-size .15s}.wy-dash-orders{display:flex;align-items:center;gap:20px}.wy-dash-orders__txt{display:flex;flex-direction:column;gap:4px;min-inline-size:0}.wy-dash__lt{padding:16px 16px 4px}.wy-dash__edit{display:flex;align-items:center;gap:12px;min-block-size:48px}.wy-dash__name{flex:1;min-inline-size:0}.wy-dash button.wy-row{inline-size:100%;text-align:start}.wy-dash-skel{text-align:center;color:var(--wy-text-2)}";
