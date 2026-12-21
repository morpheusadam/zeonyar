//! More tab, part 2: notifications centre, media library (view + upload) and sites management.
use crate::dashboard::demo_requested;
use crate::icons::Icon;
use crate::lists::{state_view, Shell};
use crate::plugin::PluginDownload;
use leptos::prelude::*;
use serde_json::{json, Value};
use wpyar_core::dashboard::{parse_events, short_time, FeedEvent};
use wpyar_core::i18n::{t, Lang};
use wpyar_core::jalali::persian_digits;
use wpyar_core::media::{dims, media_path, parse_media, MediaItem};
use wpyar_core::sites::{clean_color, clean_icon, COLORS, ICONS};

const DEMO_EVENTS: &str = r#"{"events":[
{"id":6,"type":"security","title":"Many failed sign-ins","created_at":"2026-12-16 09:20:00"},
{"id":5,"type":"summary","title":"Morning summary: 3 orders","created_at":"2026-12-16 09:15:00"},
{"id":4,"type":"order","title":"Order #1042 · £86.00","created_at":"2026-12-16 09:14:00"},
{"id":3,"type":"comment","title":"Ann Lee on Winter boiler tips","created_at":"2026-12-16 08:40:00"},
{"id":2,"type":"form","title":"Contact: Leaking tap","created_at":"2026-12-15 17:02:00"},
{"id":1,"type":"low_stock","title":"Copper pipe 15mm (2 left)","created_at":"2026-12-15 10:30:00"}]}"#;
const DEMO_MEDIA: &str = r##"{"items":[
{"id":1,"title":"boiler","thumb":"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='4' height='3'><rect width='4' height='3' fill='%2394a3b8'/></svg>","url":"","width":1600,"height":1200,"date":"2026-12-16"},
{"id":2,"title":"sink","thumb":"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='4' height='3'><rect width='4' height='3' fill='%2367e8f9'/></svg>","url":"","width":1200,"height":800,"date":"2026-12-15"},
{"id":3,"title":"van","thumb":"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='4' height='3'><rect width='4' height='3' fill='%23fcd34d'/></svg>","url":"","width":1024,"height":768,"date":"2026-12-12"},
{"id":4,"title":"pipe","thumb":"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='4' height='3'><rect width='4' height='3' fill='%23a7f3d0'/></svg>","url":"","width":800,"height":800,"date":"2026-12-10"},
{"id":5,"title":"tap","thumb":"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='4' height='3'><rect width='4' height='3' fill='%23fda4af'/></svg>","url":"","width":900,"height":600,"date":"2026-12-09"},
{"id":6,"title":"tools","thumb":"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='4' height='3'><rect width='4' height='3' fill='%23fdba74'/></svg>","url":"","width":1400,"height":900,"date":"2026-12-01"}],"total":6}"##;
const DEMO_SITES: &str = r##"[
{"site":"https://shop.example.com","name":"Example Shop","active":true,"icon":"globe"},
{"site":"https://blog.example.org","name":"Example Blog","active":false,"icon":"bag"},
{"site":"https://store.example.net","name":"Example Store","active":false,"icon":"cloud"}]"##;

fn num(l: Lang, s: &str) -> String {
    if l == Lang::Fa {
        persian_digits(s)
    } else {
        s.to_owned()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum St {
    Loading,
    Ok,
    Failed,
}

// ---------------------------------------------------------------- notifications

fn load_events(feed: RwSignal<Vec<FeedEvent>>, st: RwSignal<St>, err: RwSignal<String>) {
    if demo_requested() {
        if let Ok(v) = serde_json::from_str::<Value>(DEMO_EVENTS) {
            feed.set(parse_events(&v, 50));
        }
        st.set(St::Ok);
        return;
    }
    st.set(St::Loading);
    leptos::task::spawn_local(async move {
        match crate::ipc::invoke("api_get", json!({"path": "wpyar/v1/events?since=0"})).await {
            Ok(v) => {
                feed.set(parse_events(&v["data"], 50));
                st.set(St::Ok);
            }
            Err(k) => {
                err.set(k);
                st.set(St::Failed);
            }
        }
    });
}

/// Full activity feed: orders, comments, form messages and low stock, newest first.
#[component]
pub fn Notifications(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let feed: RwSignal<Vec<FeedEvent>> = RwSignal::new(Vec::new());
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let prefs = RwSignal::new(wpyar_core::notify::NotifyPrefs::default());
    let active = RwSignal::new(String::new());
    crate::notify::load(prefs);
    crate::notify::load_active(active);
    load_events(feed, st, err);
    let reload = move || load_events(feed, st, err);
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, back, "more.notifs")}
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| reload());
                match st.get() {
                    St::Loading if feed.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "bell", "notif.none", retry),
                    St::Failed if feed.with(Vec::is_empty) => state_view(l, Shell::Failed, &err.get(), "bell", "notif.none", retry),
                    _ if feed.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "bell", "notif.none", retry),
                    _ => view! {
                        <div class="wy-lstack">
                            {feed.get().into_iter().filter(|e| prefs.with(|p| p.allows(&active.get(), &e.kind))).map(|e| {
                                let (ic, k) = match e.kind.as_str() {
                                    "order" => ("bag", "dash.ev.order"),
                                    "comment" => ("msg", "dash.ev.comment"),
                                    "form" => ("mail", "dash.ev.form"),
                                    "summary" => ("trend", "dash.ev.summary"),
                                    "security" => ("alert", "dash.ev.security"),
                                    _ => ("alert", "dash.ev.low_stock"),
                                };
                                view! {
                                    <div class="wy-lcard">
                                        <span class="wy-row__icon"><Icon name=ic class="wy-ic--sm" /></span>
                                        <span class="wy-row__body">
                                            <span class="wy-row__title">{e.title.clone()}</span>
                                            <span class="wy-row__sub wy-t-footnote wy-muted">{format!("{} · {}", t(l, k), num(l, &short_time(&e.at)))}</span>
                                        </span>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any(),
                }
            }}
        </section>
    }
}

// ---------------------------------------------------------------- media library

#[allow(clippy::too_many_arguments)]
fn load_media(
    search: String,
    page: u32,
    items: RwSignal<Vec<MediaItem>>,
    total: RwSignal<u32>,
    st: RwSignal<St>,
    err: RwSignal<String>,
) {
    if demo_requested() {
        let v: Value = serde_json::from_str(DEMO_MEDIA).unwrap_or(Value::Null);
        let p = parse_media(&v);
        total.set(p.total);
        items.set(p.items);
        st.set(St::Ok);
        return;
    }
    st.set(St::Loading);
    let tk = crate::live::ticket("media");
    leptos::task::spawn_local(async move {
        let res = crate::ipc::invoke("api_get", json!({"path": media_path(&search, page)})).await;
        if !crate::live::is_current("media", tk) {
            return;
        }
        match res {
            Ok(v) => {
                let p = parse_media(&v["data"]);
                total.set(p.total);
                if page <= 1 {
                    items.set(p.items);
                } else {
                    items.update(|l| l.extend(p.items));
                }
                st.set(St::Ok);
            }
            Err(k) => {
                err.set(k);
                st.set(St::Failed);
            }
        }
    });
}

/// Image grid with search, paging, a detail card and phone-photo upload.
#[component]
pub fn Media(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let items: RwSignal<Vec<MediaItem>> = RwSignal::new(Vec::new());
    let total = RwSignal::new(0_u32);
    let page = RwSignal::new(1_u32);
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let search = RwSignal::new(String::new());
    let sel: RwSignal<Option<MediaItem>> = RwSignal::new(None);
    let uploading = RwSignal::new(false);
    let msg = RwSignal::new(String::new());
    let reload = move || {
        page.set(1);
        load_media(search.get_untracked(), 1, items, total, st, err);
    };
    reload();
    let more = move |_| {
        let n = page.get_untracked() + 1;
        page.set(n);
        load_media(search.get_untracked(), n, items, total, st, err);
    };
    let upload = move |_| {
        if uploading.get_untracked() || demo_requested() {
            return;
        }
        let Ok(p) = crate::photo::open_picker() else {
            return;
        };
        uploading.set(true);
        msg.set(String::new());
        leptos::task::spawn_local(async move {
            let res = async {
                let Some((name, data)) = crate::photo::finish(p).await? else {
                    return Ok(());
                };
                let v = crate::ipc::invoke(
                    "api_upload",
                    json!({"filename": name, "mime": "image/jpeg", "data": data}),
                )
                .await?;
                let row = json!({"items": [v], "total": 1});
                if let Some(m) = parse_media(&row).items.into_iter().next() {
                    items.update(|l| l.insert(0, m));
                    total.update(|n| *n += 1);
                }
                Ok::<(), String>(())
            }
            .await;
            if let Err(k) = res {
                msg.set(k);
            }
            uploading.set(false);
        });
    };
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, back, "more.media")}
            <div class="wy-u-e0e9ec">
                <input
                    class="wy-input wy-u-b514ac"

                    type="search"
                    placeholder=move || t(lang.get(), "media.search")
                    prop:value=move || search.get()
                    on:input=move |ev| { search.set(event_target_value(&ev)); crate::live::after_quiet("media.q", reload); }
                    on:change=move |_| reload()
                />
                <button class="wy-btn wy-btn--primary" on:click=upload disabled=move || uploading.get()>
                    <Icon name="plus" class="wy-ic--sm" />
                    {move || t(lang.get(), if uploading.get() { "media.uploading" } else { "media.upload" })}
                </button>
            </div>
            {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-field__hint" role="alert">{t(lang.get(), &m)}</p> }) }}
            {move || sel.get().map(|m| {
                let l = lang.get();
                let d = dims(&m);
                let meta = [m.date.get(..10).unwrap_or_default().to_owned(), d].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
                let big = if m.url.is_empty() { m.thumb.clone() } else { m.url.clone() };
                view! {
                    <section class="wy-card wy-u-aaa413">
                        <img class="wy-u-b02a07" src=big.clone() alt=m.title.clone() loading="lazy" decoding="async" />
                        <div class="wy-t-headline">{m.title.clone()}</div>
                        <div class="wy-t-footnote wy-muted">{num(l, &meta)}</div>
                        <div class="wy-u-9c6869">
                            <a class="wy-btn wy-btn--sm wy-btn--tinted" href=big target="_blank" rel="noopener">{t(l, "media.open")}</a>
                            <button class="wy-btn wy-btn--sm" on:click=move |_| sel.set(None)>{t(l, "media.close")}</button>
                        </div>
                    </section>
                }
            })}
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| reload());
                match st.get() {
                    St::Loading if items.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "image", "media.none", retry),
                    St::Failed if items.with(Vec::is_empty) => state_view(l, Shell::Failed, &err.get(), "image", "media.none", retry),
                    _ if items.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "image", "media.none", retry),
                    _ => view! {
                        <div class="wy-u-cc4ee2">
                            {items.get().into_iter().map(|m| {
                                let m2 = m.clone();
                                view! {
                                    <button class="wy-u-327c0c"
                                        type="button"
                                        aria-label=m.title.clone()

                                        on:click=move |_| sel.set(Some(m2.clone()))
                                    >
                                        <img class="wy-u-fc4f3d" src=m.thumb.clone() alt=m.title.clone() loading="lazy" decoding="async" />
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

// ---------------------------------------------------------------- sites management

#[derive(Clone, PartialEq, Eq, Debug)]
struct SiteInfo {
    site: String,
    name: String,
    active: bool,
    color: String,
    icon: String,
    logo: String,
}

fn parse_sites(v: &Value) -> Vec<SiteInfo> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|s| SiteInfo {
                    site: s["site"].as_str().unwrap_or_default().to_owned(),
                    name: s["name"].as_str().unwrap_or_default().to_owned(),
                    active: s["active"].as_bool().unwrap_or(false),
                    color: clean_color(s["color"].as_str().unwrap_or_default()).to_owned(),
                    icon: clean_icon(s["icon"].as_str().unwrap_or_default()).to_owned(),
                    logo: s["logo"].as_str().unwrap_or_default().to_owned(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn host(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}

fn load_sites(list: RwSignal<Vec<SiteInfo>>) {
    if demo_requested() {
        let v: Value = serde_json::from_str(DEMO_SITES).unwrap_or(Value::Null);
        list.set(parse_sites(&v));
        return;
    }
    leptos::task::spawn_local(async move {
        if let Ok(v) = crate::ipc::invoke("sites", json!({})).await {
            list.set(parse_sites(&v));
        }
    });
}

/// Saved sites: rename, colour, icon, remove; "add" opens the pairing (QR) screen.
#[component]
pub fn Sites(lang: RwSignal<Lang>, back: Callback<()>, add: Callback<()>) -> impl IntoView {
    let list: RwSignal<Vec<SiteInfo>> = RwSignal::new(Vec::new());
    let edit: RwSignal<Option<String>> = RwSignal::new(None);
    crate::nav::guard(move || edit.get().is_some(), move || edit.set(None));
    let name = RwSignal::new(String::new());
    let color = RwSignal::new(String::new());
    let icon = RwSignal::new(String::new());
    let logo = RwSignal::new(String::new());
    let logo_dirty = RwSignal::new(false);
    let sure = RwSignal::new(false);
    let msg = RwSignal::new(String::new());
    load_sites(list);
    let open = move |s: SiteInfo| {
        name.set(s.name.clone());
        color.set(s.color.clone());
        icon.set(s.icon.clone());
        logo.set(s.logo.clone());
        logo_dirty.set(false);
        sure.set(false);
        msg.set(String::new());
        edit.set(Some(s.site));
    };
    let save = move |site: String| {
        if demo_requested() {
            list.update(|l| {
                if let Some(s) = l.iter_mut().find(|s| s.site == site) {
                    s.name = name.get_untracked();
                    s.color = color.get_untracked();
                    s.icon = icon.get_untracked();
                    s.logo = logo.get_untracked();
                }
            });
            edit.set(None);
            return;
        }
        let (n, c, i) = (
            name.get_untracked(),
            color.get_untracked(),
            icon.get_untracked(),
        );
        let (lg, dirty) = (logo.get_untracked(), logo_dirty.get_untracked());
        leptos::task::spawn_local(async move {
            let r = crate::ipc::invoke(
                "site_update",
                json!({"site": site, "name": n, "color": c, "icon": i}),
            )
            .await;
            let r = match r {
                Ok(_) if dirty => {
                    crate::ipc::invoke("site_logo", json!({"site": site, "data": lg})).await
                }
                r => r,
            };
            match r {
                Ok(_) => {
                    load_sites(list);
                    edit.set(None);
                }
                Err(k) => msg.set(k),
            }
        });
    };
    // The picker must open inside the tap; the picture comes back as a 192px data URL.
    let pick_logo = move |_| {
        let Ok(p) = crate::glue::call_promise("logoPick", &[]) else {
            msg.set("err.unknown".to_owned());
            return;
        };
        leptos::task::spawn_local(async move {
            match wasm_bindgen_futures::JsFuture::from(p).await {
                Ok(v) => {
                    let d = v.as_string().unwrap_or_default();
                    if !d.is_empty() {
                        logo.set(d);
                        logo_dirty.set(true);
                    }
                }
                Err(e) => msg.set(e.as_string().unwrap_or_else(|| "err.unknown".to_owned())),
            }
        });
    };
    let remove = move |site: String| {
        if !sure.get_untracked() {
            sure.set(true);
            return;
        }
        if demo_requested() {
            list.update(|l| l.retain(|s| s.site != site));
            edit.set(None);
            return;
        }
        leptos::task::spawn_local(async move {
            let _ = crate::ipc::invoke("site_remove", json!({"site": site})).await;
            let left = crate::ipc::invoke("session", json!({}))
                .await
                .map(|v| !v.is_null())
                .unwrap_or(false);
            edit.set(None);
            if left {
                load_sites(list);
            } else {
                add.run(());
            }
        });
    };
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, back, "more.sites")}
            {move || {
                let l = lang.get();
                let Some(cur) = edit.get() else {
                    return view! {
                        <div class="wy-list wy-card">
                            {list.get().into_iter().map(|s| {
                                let s2 = s.clone();
                                let title = if s.name.is_empty() { host(&s.site) } else { s.name.clone() };
                                let style = format!("color:{}", s.color);
                                view! {
                                    <div class="wy-row" on:click=move |_| open(s2.clone())>
                                        {match crate::logo::effective(&s.site, &s.logo) {
                                            Some(src) => view! { <span class="wy-row__icon"><crate::logo::SiteAvatar name=s.name.clone() site=s.site.clone() src=src /></span> }.into_any(),
                                            None => view! { <span class="wy-row__icon" style=style><Icon name=ICONS.iter().find(|x| **x == s.icon).copied().unwrap_or("globe") class="wy-ic--sm" /></span> }.into_any(),
                                        }}
                                        <span class="wy-row__body">
                                            <span class="wy-row__title">{title}</span>
                                            <span class="wy-row__sub wy-t-footnote wy-muted">{host(&s.site)}</span>
                                        </span>
                                        {s.active.then(|| view! { <span class="wy-pill wy-pill--success">{t(l, "sites.current")}</span> })}
                                        <span class="wy-row__trail"><Icon name="chev" class="wy-ic--sm" /></span>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                        <button class="wy-btn wy-btn--primary wy-btn--block" on:click=move |_| add.run(())>
                            <Icon name="plus" class="wy-ic--sm" />{t(l, "sites.addqr")}
                        </button>
                        <PluginDownload lang=lang />
                    }.into_any();
                };
                let cur2 = cur.clone();
                let cur3 = cur.clone();
                let cur4 = cur.clone();
                view! {
                    <section class="wy-card wy-u-11ca72">
                        <div class="wy-t-footnote wy-muted">{host(&cur)}</div>
                        <label class="wy-field">
                            <span class="wy-field__label">{t(l, "sites.name")}</span>
                            <input class="wy-input" type="text" prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                        </label>
                        <div class="wy-field">
                            <span class="wy-field__label">{t(l, "sites.logo")}</span>
                            <div class="wy-u-4ad06f">
                                {move || {
                                    let lg = logo.get();
                                    let src = crate::logo::effective(&cur4, &lg).unwrap_or_default();
                                    view! { <crate::logo::SiteAvatar name=name.get() site=cur4.clone() src=src /> }
                                }}
                                <button class="wy-btn wy-btn--sm wy-btn--tinted" type="button" on:click=pick_logo>{t(l, "sites.logo.change")}</button>
                                {move || (!logo.get().is_empty()).then(|| view! {
                                    <button class="wy-btn wy-btn--sm wy-btn--tinted" type="button" on:click=move |_| { logo.set(String::new()); logo_dirty.set(true); }>{t(lang.get(), "sites.logo.reset")}</button>
                                })}
                            </div>
                            <p class="wy-t-footnote wy-muted">{t(l, "sites.local")}</p>
                        </div>
                        <div class="wy-field">
                            <span class="wy-field__label">{t(l, "sites.color")}</span>
                            <div class="wy-u-4ad06f">
                                {COLORS.iter().map(|c| {
                                    let c = (*c).to_owned();
                                    let c2 = c.clone();
                                    let c3 = c.clone();
                                    view! {
                                        <button
                                            type="button"
                                            aria-label=c.clone()
                                            aria-pressed=move || (color.get().eq_ignore_ascii_case(&c3)).to_string()
                                            style=move || format!("inline-size:36px;block-size:36px;border-radius:50%;border:3px solid {};background:{}", if color.get().eq_ignore_ascii_case(&c2) { "var(--wy-text)" } else { "transparent" }, c2)
                                            on:click=move |_| color.set(c.clone())
                                        ></button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                        <div class="wy-field">
                            <span class="wy-field__label">{t(l, "sites.icon")}</span>
                            <div class="wy-u-4ad06f">
                                {ICONS.iter().map(|i| {
                                    let i2: &'static str = i;
                                    view! {
                                        <button
                                            type="button"
                                            aria-label=i2
                                            class="wy-chip"
                                            aria-pressed=move || (icon.get() == i2).to_string()
                                            on:click=move |_| icon.set(i2.to_owned())
                                        ><Icon name=i2 class="wy-ic--sm" /></button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                        <div class="wy-u-e0e9ec">
                            <a class="wy-btn wy-btn--sm wy-btn--tinted" href=cur.clone() target="_blank" rel="noopener">{t(l, "sites.open")}</a>
                            <a class="wy-btn wy-btn--sm wy-btn--tinted" href=format!("{}/wp-admin/", cur.trim_end_matches('/')) target="_blank" rel="noopener">{t(l, "sites.openadmin")}</a>
                            <button class="wy-btn wy-btn--sm wy-btn--tinted" type="button" on:click=move |_| add.run(())>{t(l, "sites.repair")}</button>
                        </div>
                        <p class="wy-t-footnote wy-muted">{t(l, "sites.repair.hint")}</p>
                        {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-field__hint" role="alert">{t(lang.get(), &m)}</p> }) }}
                        <button class="wy-btn wy-btn--primary wy-btn--block" on:click=move |_| save(cur2.clone())>{t(l, "sites.save")}</button>
                        <button class="wy-btn wy-btn--danger wy-btn--block" on:click=move |_| remove(cur3.clone())>
                            {move || t(lang.get(), if sure.get() { "sites.remove.sure" } else { "sites.remove" })}
                        </button>
                        <button class="wy-btn wy-btn--plain" on:click=move |_| edit.set(None)>{t(l, "media.close")}</button>
                    </section>
                }.into_any()
            }}
        </section>
    }
}
