//! Project screen (read-only): checklists, the done-work timeline and invoices, kept fresh by a
//! cheap summary poll every 5 s. The freelancer edits everything in WP admin.
use crate::fmt::{date, money_as, num};
use crate::icons::Icon;
use crate::lists::{state_view, Shell};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wasm_bindgen::JsValue;
use wpyar_core::i18n::{t, Lang};
use wpyar_core::work as w;

/// Sub-screen id of the Project/Work view inside the More tab (`#/more/work`); matches the
/// hamburger menu slot in `menu.rs` and `route.rs` (12 products, 13 chat, 14 work).
pub const MORE_ID: u8 = 14;

const DEMO_SUMMARY: &str = r#"{"checklists":{"total_items":6,"done_items":4},"invoices":{"unpaid_count":1,"unpaid_total":1500,"currency":"USD"},"rev":"demo"}"#;
const DEMO_LISTS: &str = r#"{"checklists":[
{"id":1,"title":"Website launch","items":[
{"id":11,"title":"Design approved","note":"","done":true,"done_at":"2026-12-19T09:30:00Z"},
{"id":12,"title":"Pages written","note":"Home, About, Contact","done":true,"done_at":"2026-12-19T15:10:00Z"},
{"id":13,"title":"Contact form tested","note":"","done":true,"done_at":"2026-12-20T08:05:00Z"},
{"id":14,"title":"Go live","note":"","done":false}]},
{"id":2,"title":"SEO basics","items":[
{"id":21,"title":"Titles and descriptions","note":"","done":true,"done_at":"2026-12-20T10:40:00Z"},
{"id":22,"title":"Sitemap submitted","note":"","done":false}]}]}"#;
const DEMO_TIMELINE: &str = r#"{"items":[
{"id":21,"title":"Titles and descriptions","checklist":"SEO basics","done_at":"2026-12-20T10:40:00Z"},
{"id":13,"title":"Contact form tested","checklist":"Website launch","done_at":"2026-12-20T08:05:00Z"},
{"id":12,"title":"Pages written","checklist":"Website launch","done_at":"2026-12-19T15:10:00Z"},
{"id":11,"title":"Design approved","checklist":"Website launch","done_at":"2026-12-19T09:30:00Z"}]}"#;
const DEMO_INVOICES: &str = r#"{"invoices":[
{"id":1,"number":"INV-0002","title":"Website build, part 2","status":"sent","currency":"USD","total":1500,"issued_at":"2026-12-18","due_at":"2026-12-30"},
{"id":2,"number":"INV-0001","title":"Website build, part 1","status":"paid","currency":"USD","total":1200,"issued_at":"2026-12-01","due_at":"2026-12-10"}]}"#;

fn demo(src: &str) -> Value {
    serde_json::from_str(src).unwrap_or(Value::Null)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum St {
    Loading,
    Ok,
    Failed,
}

/// All the signals one Project screen shares with its loader.
#[derive(Clone, Copy)]
struct Sig {
    st: RwSignal<St>,
    err: RwSignal<String>,
    lists: RwSignal<Vec<w::Checklist>>,
    done: RwSignal<Vec<w::Done>>,
    invs: RwSignal<Vec<w::InvoiceRow>>,
    /// Items ticked since the previous refresh (they fade in once).
    fresh: RwSignal<Vec<u64>>,
    open: RwSignal<Vec<u64>>,
    key: RwSignal<String>,
    loaded: RwSignal<bool>,
    alive: RwSignal<()>,
}

async fn fetch(path: &str) -> Result<Value, String> {
    crate::ipc::invoke("api_get", json!({ "path": path }))
        .await
        .map(|v| v["data"].clone())
}

async fn sleep(ms: i32) {
    let p = js_sys::Promise::new(&mut |res, _| {
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&res, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}

fn page_hidden() -> bool {
    web_sys::window()
        .and_then(|win| win.document())
        .is_some_and(|d| d.hidden())
}

/// The error key shown for a failed load (a 404 means the site plugin is too old).
fn err_key(e: &str) -> String {
    if e == "err.no_plugin" {
        "work.noplugin".to_owned()
    } else {
        e.to_owned()
    }
}

type Loaded = (String, Vec<w::Checklist>, Vec<w::Done>, Vec<w::InvoiceRow>);

/// Fetch the summary and, when something changed (or `force`), the three lists.
async fn refresh(s: Sig, force: bool) {
    let tk = crate::live::ticket("work");
    let res: Result<Option<Loaded>, String> = async {
        let sm = w::parse_summary(&fetch(w::PATH_SUMMARY).await?);
        let key = format!(
            "{}|{}|{}|{}|{}",
            sm.rev, sm.done_items, sm.total_items, sm.unpaid_count, sm.unpaid_total
        );
        if !force && s.loaded.get_untracked() && s.key.get_untracked() == key {
            return Ok(None);
        }
        let lists = w::parse_checklists(&fetch(w::PATH_CHECKLISTS).await?);
        let done = w::parse_timeline(&fetch(w::PATH_TIMELINE).await?);
        let invs = w::parse_invoices(&fetch(w::PATH_INVOICES).await?);
        Ok(Some((key, lists, done, invs)))
    }
    .await;
    if s.alive.try_get_untracked().is_none() || !crate::live::is_current("work", tk) {
        return;
    }
    match res {
        Ok(None) => {}
        Ok(Some((key, lists, done, invs))) => apply(s, key, lists, done, invs),
        Err(e) => {
            // A failed poll keeps what is on screen; only a first load shows the error.
            if !s.loaded.get_untracked() {
                s.err.set(err_key(&e));
                s.st.set(St::Failed);
            }
        }
    }
}

fn apply(
    s: Sig,
    key: String,
    lists: Vec<w::Checklist>,
    done: Vec<w::Done>,
    invs: Vec<w::InvoiceRow>,
) {
    if s.loaded.get_untracked() {
        let fresh = w::newly_done(&s.lists.get_untracked(), &lists);
        if !fresh.is_empty() {
            s.fresh.set(fresh);
            let sg = s;
            spawn_local(async move {
                sleep(3000).await;
                if sg.alive.try_get_untracked().is_some() {
                    sg.fresh.set(Vec::new());
                }
            });
        }
    } else {
        s.open
            .set(lists.first().map(|c| vec![c.id]).unwrap_or_default());
    }
    s.lists.set(lists);
    s.done.set(done);
    s.invs.set(invs);
    s.key.set(key);
    s.loaded.set(true);
    s.st.set(St::Ok);
}

/// `YYYY-MM-DDTHH:MM:00` of a UTC ISO time, in the phone's local time zone.
fn local_iso(iso: &str) -> String {
    let d = js_sys::Date::new(&JsValue::from_str(iso));
    if d.get_time().is_nan() {
        return iso.to_owned();
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:00",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date(),
        d.get_hours(),
        d.get_minutes()
    )
}

fn ymd_at(ms: f64) -> String {
    let d = js_sys::Date::new(&JsValue::from_f64(ms));
    format!(
        "{:04}-{:02}-{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    )
}

fn day_label(l: Lang, day: &str) -> String {
    let now = js_sys::Date::now();
    if day == ymd_at(now) {
        t(l, "work.today").to_string()
    } else if day == ymd_at(now - 86_400_000.0) {
        t(l, "work.yesterday").to_string()
    } else {
        date(l, day)
    }
}

fn progress_text(l: Lang, done: u32, total: u32) -> String {
    t(l, "work.progress")
        .replace("{done}", &num(l, &done.to_string()))
        .replace("{total}", &num(l, &total.to_string()))
}

fn qty_text(l: Lang, q: f64) -> String {
    num(l, &format!("{q}"))
}

fn lists_view(l: Lang, s: Sig, retry: Callback<()>) -> AnyView {
    let lists = s.lists.get();
    if lists.is_empty() {
        return state_view(l, Shell::Empty, "", "check", "work.empty.lists", retry);
    }
    view! {
        <div class="wk-stack">
            {lists.into_iter().map(|c| {
                let id = c.id;
                let pct = c.percent();
                let open = s.open;
                let fresh = s.fresh;
                view! {
                    <section class="wk-card" class:is-open=move || open.get().contains(&id)>
                        <button
                            class="wk-head"
                            type="button"
                            aria-expanded=move || open.get().contains(&id).to_string()
                            on:click=move |_| open.update(|o| {
                                if let Some(i) = o.iter().position(|x| *x == id) {
                                    o.remove(i);
                                } else {
                                    o.push(id);
                                }
                            })
                        >
                            <span class="wk-caret" aria-hidden="true"></span>
                            <span class="wk-head__txt">
                                <span class="wk-title">{c.title.clone()}</span>
                                <span class="wk-sub">{progress_text(l, c.done, c.total)}</span>
                            </span>
                            <span class="wk-pct wy-cu">{num(l, &format!("{pct}%"))}</span>
                        </button>
                        <div class="wk-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow=pct.to_string()>
                            <i style=format!("--w:{pct}%")></i>
                        </div>
                        <ul class="wk-items">
                            {if c.items.is_empty() {
                                view! { <li class="wk-none">{t(l, "work.items_none")}</li> }.into_any()
                            } else {
                                c.items.iter().map(|it| {
                                    let iid = it.id;
                                    let done = it.done;
                                    view! {
                                        <li class="wk-item" class:is-done=done class:is-fresh=move || fresh.get().contains(&iid)>
                                            <span class="wk-box" role="checkbox" aria-checked=done.to_string() aria-readonly="true">
                                                {done.then(|| view! { <Icon name="check" class="wy-ic--sm" /> })}
                                            </span>
                                            <span class="wk-item__txt">
                                                <span class="wk-item__t">{it.title.clone()}</span>
                                                {(!it.note.is_empty()).then(|| view! { <span class="wk-item__n">{it.note.clone()}</span> })}
                                            </span>
                                            {it.done_at.as_ref().map(|d| {
                                                let loc = local_iso(d);
                                                let day: String = loc.chars().take(10).collect();
                                                view! { <span class="wk-item__d">{format!("{} {}", date(l, &day), num(l, &w::clock(&loc)))}</span> }
                                            })}
                                        </li>
                                    }
                                }).collect_view().into_any()
                            }}
                        </ul>
                    </section>
                }
            }).collect_view()}
        </div>
    }
    .into_any()
}

fn timeline_view(l: Lang, s: Sig, retry: Callback<()>) -> AnyView {
    let items: Vec<w::Done> = s
        .done
        .get()
        .into_iter()
        .map(|mut d| {
            d.done_at = local_iso(&d.done_at);
            d
        })
        .collect();
    if items.is_empty() {
        return state_view(l, Shell::Empty, "", "check", "work.empty.done", retry);
    }
    view! {
        <div class="wk-stack">
            {w::group_by_day(&items).into_iter().map(|(day, list)| view! {
                <section class="wk-day">
                    <h3 class="wk-day__h">{day_label(l, &day)}</h3>
                    <ol class="wk-tl">
                        {list.into_iter().map(|d| view! {
                            <li class="wk-tl__i">
                                <span class="wk-tl__dot" aria-hidden="true"></span>
                                <span class="wk-tl__txt">
                                    <span class="wk-tl__t">{d.title.clone()}</span>
                                    <span class="wk-tl__s">{d.checklist.clone()}</span>
                                </span>
                                <span class="wk-tl__time wy-cu">{num(l, &w::clock(&d.done_at))}</span>
                            </li>
                        }).collect_view()}
                    </ol>
                </section>
            }).collect_view()}
        </div>
    }
    .into_any()
}

fn invoices_view(l: Lang, s: Sig, retry: Callback<()>, pick: Callback<w::InvoiceRow>) -> AnyView {
    let rows = s.invs.get();
    if rows.is_empty() {
        return state_view(l, Shell::Empty, "", "wallet", "work.empty.invoices", retry);
    }
    view! {
        <div class="wk-stack">
            {rows.into_iter().map(|r| {
                let row = r.clone();
                let tone = w::status_tone(&r.status);
                view! {
                    <button class="wk-inv" type="button" on:click=move |_| pick.run(row.clone())>
                        <span class="wk-inv__main">
                            <span class="wk-inv__no wy-cu">{num(l, &r.number)}</span>
                            <span class="wk-inv__t">{r.title.clone()}</span>
                            {r.due_at.as_ref().map(|d| view! {
                                <span class="wk-inv__d">{format!("{} {}", t(l, "work.due"), date(l, d))}</span>
                            })}
                        </span>
                        <span class="wk-inv__side">
                            <span class="wk-inv__amt wy-cu">{money_as(l, r.total, &r.currency)}</span>
                            <span class=format!("wy-pill wy-pill--lg wy-pill--{tone}")>{t(l, w::status_key(&r.status))}</span>
                        </span>
                    </button>
                }
            }).collect_view()}
        </div>
    }
    .into_any()
}

fn sheet_body(l: Lang, d: &w::InvoiceDetail) -> AnyView {
    let cur = d.head.currency.clone();
    let tone = w::status_tone(&d.head.status);
    let sub = d.subtotal();
    let rows = d
        .lines
        .iter()
        .map(|ln| {
            view! {
                <tr>
                    <td>{ln.desc.clone()}</td>
                    <td class="wy-cu">{qty_text(l, ln.qty)}</td>
                    <td class="wy-cu">{money_as(l, ln.price, &cur)}</td>
                    <td class="wy-cu">{money_as(l, ln.amount, &cur)}</td>
                </tr>
            }
        })
        .collect_view();
    let paid = d.paid_at.as_ref().map(|p| {
        let day: String = local_iso(p).chars().take(10).collect();
        view! { <div><dt>{t(l, "work.paid_on")}</dt><dd>{date(l, &day)}</dd></div> }
    });
    view! {
        <div class="wk-sheet__top">
            <div class="wk-sheet__who">
                {(!d.site_name.is_empty()).then(|| view! { <span class="wk-sheet__site">{d.site_name.clone()}</span> })}
                <span class="wk-inv__no wy-cu">{num(l, &d.head.number)}</span>
            </div>
            <span class=format!("wy-pill wy-pill--lg wy-pill--{tone}")>{t(l, w::status_key(&d.head.status))}</span>
        </div>
        <dl class="wk-meta">
            {d.head.issued_at.as_ref().map(|x| view! { <div><dt>{t(l, "work.issued")}</dt><dd>{date(l, x)}</dd></div> })}
            {d.head.due_at.as_ref().map(|x| view! { <div><dt>{t(l, "work.due")}</dt><dd>{date(l, x)}</dd></div> })}
            {paid}
        </dl>
        <div class="wk-tblw">
            <table class="wk-tbl">
                <thead>
                    <tr>
                        <th>{t(l, "work.line.desc")}</th>
                        <th>{t(l, "work.line.qty")}</th>
                        <th>{t(l, "work.line.price")}</th>
                        <th>{t(l, "work.line.amount")}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
        <dl class="wk-tot">
            <div><dt>{t(l, "work.subtotal")}</dt><dd class="wy-cu">{money_as(l, sub, &cur)}</dd></div>
            {(d.discount > 0.0).then(|| view! {
                <div><dt>{t(l, "work.discount")}</dt><dd class="wy-cu">{format!("-{}", money_as(l, d.discount, &cur))}</dd></div>
            })}
            {(d.tax_percent > 0.0).then(|| view! {
                <div><dt>{format!("{} ({})", t(l, "work.tax"), num(l, &format!("{}%", d.tax_percent)))}</dt><dd class="wy-cu">{money_as(l, d.tax(), &cur)}</dd></div>
            })}
            <div class="wk-tot__sum"><dt>{t(l, "work.total")}</dt><dd class="wy-cu">{money_as(l, d.head.total, &cur)}</dd></div>
        </dl>
        {(!d.note.is_empty()).then(|| view! {
            <div class="wk-note">
                <div class="wk-note__h">{t(l, "work.note")}</div>
                <p>{d.note.clone()}</p>
            </div>
        })}
    }
    .into_any()
}

/// Demo detail for a row (no network in demo mode).
fn demo_detail(row: &w::InvoiceRow) -> w::InvoiceDetail {
    w::parse_invoice(&json!({
        "id": row.id, "number": row.number, "title": row.title, "status": row.status,
        "currency": row.currency, "total": row.total,
        "issued_at": row.issued_at, "due_at": row.due_at,
        "items": [{"desc": row.title, "qty": 1, "price": row.total}],
        "site": {"name": "Demo Studio"}
    }))
}

/// The Project screen: «چک‌لیست‌ها | کارهای انجام‌شده | فاکتورها».
#[component]
pub fn Work(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let s = Sig {
        st: RwSignal::new(St::Loading),
        err: RwSignal::new(String::new()),
        lists: RwSignal::new(Vec::new()),
        done: RwSignal::new(Vec::new()),
        invs: RwSignal::new(Vec::new()),
        fresh: RwSignal::new(Vec::new()),
        open: RwSignal::new(Vec::new()),
        key: RwSignal::new(String::new()),
        loaded: RwSignal::new(false),
        alive: RwSignal::new(()),
    };
    let tab = RwSignal::new(0_u8);
    let sel: RwSignal<Option<w::InvoiceRow>> = RwSignal::new(None);
    let detail: RwSignal<Option<Result<w::InvoiceDetail, String>>> = RwSignal::new(None);
    let is_demo = crate::dashboard::demo_requested();

    if is_demo {
        apply(
            s,
            String::new(),
            w::parse_checklists(&demo(DEMO_LISTS)),
            w::parse_timeline(&demo(DEMO_TIMELINE)),
            w::parse_invoices(&demo(DEMO_INVOICES)),
        );
    } else {
        spawn_local(refresh(s, true));
        spawn_local(async move {
            let ms = i32::try_from(w::POLL_MS).unwrap_or(5000);
            loop {
                sleep(ms).await;
                if s.alive.try_get_untracked().is_none() {
                    break;
                }
                if !page_hidden() {
                    refresh(s, false).await;
                }
            }
        });
    }

    let retry = Callback::new(move |()| {
        s.st.set(St::Loading);
        spawn_local(refresh(s, true));
    });
    let pick = Callback::new(move |row: w::InvoiceRow| {
        let id = row.id;
        if is_demo {
            detail.set(Some(Ok(demo_detail(&row))));
        } else {
            detail.set(None);
            let tk = crate::live::ticket("work-inv");
            spawn_local(async move {
                let r = fetch(&w::invoice_path(id))
                    .await
                    .map(|v| w::parse_invoice(&v));
                if s.alive.try_get_untracked().is_some() && crate::live::is_current("work-inv", tk)
                {
                    detail.set(Some(r));
                }
            });
        }
        sel.set(Some(row));
    });
    let close = move || sel.set(None);
    crate::nav::guard(move || sel.get().is_some(), close);

    let tab_btn = move |i: u8, key: &'static str| {
        view! {
            <label class="wy-seg__item">
                <input type="radio" name="wk-tab" prop:checked=move || tab.get() == i on:change=move |_| tab.set(i) />
                <span>{move || t(lang.get(), key)}</span>
            </label>
        }
    };

    view! {
        <style>{include_str!("work.css")}</style>
        {crate::components::subhead(lang, back, "work.title")}
        <div class="wy-seg wk-seg" role="radiogroup" aria-label=move || t(lang.get(), "work.title")>
            {tab_btn(0, "work.seg.lists")}
            {tab_btn(1, "work.seg.done")}
            {tab_btn(2, "work.seg.invoices")}
        </div>
        <div class="wk-body">
            {move || {
                let l = lang.get();
                match s.st.get() {
                    St::Loading => state_view(l, Shell::Loading, "", "check", "", retry),
                    St::Failed => state_view(l, Shell::Failed, &s.err.get(), "check", "", retry),
                    St::Ok => match tab.get() {
                        0 => lists_view(l, s, retry),
                        1 => timeline_view(l, s, retry),
                        _ => invoices_view(l, s, retry, pick),
                    },
                }
            }}
        </div>
        {move || sel.get().map(|row| {
            let l = lang.get();
            view! {
                <div class="wy-scrim is-open" on:click=move |_| sel.set(None)></div>
                <div class="wy-sheet wy-sheet--auto is-open wk-sheet" role="dialog" aria-label=format!("{} {}", t(l, "work.invoice"), row.number)>
                    <span class="wy-sheet__grab"></span>
                    <div class="wy-sheet__title wy-t-headline">{row.title.clone()}</div>
                    {move || match detail.get() {
                        None => view! {
                            <div class="wy-lstack" role="status" aria-busy="true">
                                <span class="wy-skel wy-skel--line"></span>
                                <span class="wy-skel wy-skel--line"></span>
                            </div>
                        }.into_any(),
                        Some(Err(e)) => view! { <p class="wk-err" role="alert">{t(lang.get(), &err_key(&e))}</p> }.into_any(),
                        Some(Ok(d)) => sheet_body(lang.get(), &d),
                    }}
                    <button class="wy-btn wy-btn--glass wk-close" type="button" on:click=move |_| sel.set(None)>{t(l, "work.close")}</button>
                </div>
            }
        })}
    }
}

/// Dashboard card: progress ring of the checklists plus the unpaid invoices total. Hidden until
/// the site has any project data.
#[component]
pub fn WorkCard(lang: Lang, go: Callback<usize>) -> impl IntoView {
    let sum: RwSignal<Option<w::Summary>> = RwSignal::new(None);
    if crate::dashboard::demo_requested() {
        sum.set(Some(w::parse_summary(&demo(DEMO_SUMMARY))));
    } else {
        spawn_local(async move {
            if let Ok(v) = fetch(w::PATH_SUMMARY).await {
                let _ = sum.try_set(Some(w::parse_summary(&v)));
            }
        });
    }
    let l = lang;
    let more = use_context::<crate::route::MoreView>();
    view! {
        <style>{include_str!("work.css")}</style>
        {move || sum.get().filter(|x| x.total_items > 0 || x.unpaid_count > 0).map(|x| {
            let p = x.percent();
            let unpaid = (x.unpaid_count > 0).then(|| view! {
                <span class="wk-widget__u">
                    {format!("{} ", t(l, "work.unpaid"))}
                    <b class="wy-cu">{money_as(l, x.unpaid_total, &x.currency)}</b>
                </span>
            });
            view! {
                <button
                    class="wy-w wy-goal wk-widget"
                    type="button"
                    on:click=move |_| {
                        if let Some(m) = &more {
                            m.0.set(12);
                        }
                        go.run(4);
                    }
                >
                    <svg class="wy-goal__ring" viewBox="0 0 64 64" role="img" aria-label=num(l, &format!("{p}%"))>
                        <circle class="wy-goal__track" cx="32" cy="32" r="28" />
                        <circle class="wy-goal__arc" cx="32" cy="32" r="28" pathLength="100" style=format!("--v:{}", 100 - p) />
                    </svg>
                    <span class="wy-goal__txt">
                        <span class="wy-w__t">{t(l, "dash.card.work")}</span>
                        <span class="wy-goal__pct wy-cu">{num(l, &format!("{p}%"))}</span>
                        <span class="wy-t-footnote wy-muted">{progress_text(l, x.done_items, x.total_items)}</span>
                        {unpaid}
                    </span>
                </button>
            }
        })}
    }
}
