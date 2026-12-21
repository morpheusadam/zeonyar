//! Posts tab: search, status filter, list with status pills, load more. Editor = title + plain text, autosave, save/publish.
use crate::dashboard::demo_requested;
use crate::icons::Icon;
use crate::lists::{state_view, Act, Shell, SwipeRow};
use leptos::html::Textarea;
use leptos::prelude::*;
use serde_json::{json, Value};
use wpyar_core::format;
use wpyar_core::i18n::{t, Lang};
use wpyar_core::jalali::persian_digits;
use wpyar_core::pending;
use wpyar_core::posts::{
    draft_from_post, list_path, parse_list, status_key, Draft, PostItem, FILTERS,
};

const DEMO: &str = r#"{"items":[
{"id":12,"title":"Winter boiler checklist","status":"publish","date":"2026-12-10 09:00:00","excerpt":"Five quick checks before the cold arrives.","comment_count":3,"can_edit":true},
{"id":11,"title":"New opening hours","status":"draft","date":"2026-12-09 17:30:00","excerpt":"We now open at 8.","comment_count":0,"can_edit":true},
{"id":10,"title":"Christmas offer","status":"future","date":"2026-12-20 08:00:00","excerpt":"Ten percent off every call-out.","comment_count":0,"can_edit":true}],
"total":3,"pages":1}"#;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Loading,
    Ok,
    Failed,
}

fn load(
    filter: String,
    search: String,
    page: u32,
    items: RwSignal<Vec<PostItem>>,
    pages: RwSignal<u32>,
    status: RwSignal<Status>,
    err: RwSignal<String>,
) {
    if demo_requested() {
        if let Ok(v) = serde_json::from_str::<Value>(DEMO) {
            let p = parse_list(&v);
            items.set(p.items);
            pages.set(p.pages);
            status.set(Status::Ok);
        }
        return;
    }
    status.set(Status::Loading);
    let tk = crate::live::ticket("posts");
    leptos::task::spawn_local(async move {
        let path = list_path(&filter, &search, page);
        let res = crate::ipc::invoke("api_get", json!({ "path": path })).await;
        if !crate::live::is_current("posts", tk) {
            return;
        }
        match res {
            Ok(v) => {
                let p = parse_list(&v["data"]);
                if page <= 1 {
                    items.set(p.items);
                } else {
                    items.update(|l| l.extend(p.items));
                }
                pages.set(p.pages);
                status.set(Status::Ok);
            }
            Err(k) => {
                err.set(k);
                status.set(Status::Failed);
            }
        }
    });
}

use crate::fmt::date as day;

async fn pending_load() -> Vec<String> {
    crate::ipc::invoke("secret_get", json!({"key": pending::KEY}))
        .await
        .ok()
        .and_then(|v| v.as_str().map(pending::parse))
        .unwrap_or_default()
}

async fn pending_edit(f: impl FnOnce(&mut Vec<String>)) {
    let mut l = pending_load().await;
    f(&mut l);
    let _ = crate::ipc::invoke(
        "secret_set",
        json!({"key": pending::KEY, "value": pending::to_json(&l)}),
    )
    .await;
}

fn store_draft(d: &Draft) {
    let (key, json) = (d.key(), d.to_json());
    leptos::task::spawn_local(async move {
        let _ = crate::ipc::invoke("secret_set", json!({"key": key, "value": json})).await;
    });
}

/// Editor for one post (`id` 0 = new). Every keystroke is autosaved locally; a failed save keeps
/// the draft and shows the plain-language reason.
#[component]
fn PostEditor(lang: RwSignal<Lang>, id: u64, done: Callback<bool>) -> impl IntoView {
    let draft = RwSignal::new(Draft {
        id,
        status: "draft".to_owned(),
        ..Draft::default()
    });
    let msg = RwSignal::new(String::new());
    let ready = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let area = NodeRef::<Textarea>::new();
    let caret = RwSignal::new(0usize);
    let fmt = move |kind: &'static str| {
        let Some(el) = area.get_untracked() else {
            return;
        };
        let s = el.selection_start().ok().flatten().unwrap_or(0) as usize;
        let e = el.selection_end().ok().flatten().unwrap_or(0) as usize;
        let (text, ns, ne) = draft.with_untracked(|d| format::apply(&d.text, s, e, kind));
        draft.update(|d| d.text = text.clone());
        store_draft(&draft.get_untracked());
        el.set_value(&text);
        let _ = el.focus();
        let _ = el.set_selection_range(ns as u32, ne as u32);
        caret.set(ns);
    };
    let pressed =
        move |kind: &'static str| draft.with(|d| format::active(&d.text, caret.get(), kind));
    let cats = RwSignal::new(Vec::<wpyar_core::posts::Term>::new());
    let media = RwSignal::new(Vec::<wpyar_core::posts::MediaItem>::new());
    let picking = RwSignal::new(false);
    let uploading = RwSignal::new(false);
    let preview = RwSignal::new(false);
    let listening = RwSignal::new(false);
    let voice_ok = crate::voice::available();
    let dictate = move |_| {
        if listening.get_untracked() {
            return;
        }
        let Ok(p) = crate::voice::start(lang.get_untracked().code()) else {
            return;
        };
        listening.set(true);
        leptos::task::spawn_local(async move {
            match crate::voice::finish(p).await {
                Ok(s) if !s.is_empty() => {
                    draft.update(|d| {
                        if !d.text.is_empty() && !d.text.ends_with(['\n', ' ']) {
                            d.text.push(' ');
                        }
                        d.text.push_str(&s);
                    });
                    store_draft(&draft.get_untracked());
                }
                Ok(_) => {}
                Err(k) => msg.set(k),
            }
            listening.set(false);
        });
    };
    let add_photo = move |_| {
        if uploading.get_untracked() {
            return;
        }
        let Ok(p) = crate::photo::open_picker() else {
            return;
        };
        uploading.set(true);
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
                if let Some(m) = wpyar_core::posts::parse_media(&json!([v]))
                    .into_iter()
                    .next()
                {
                    draft.update(|d| d.featured = m.id);
                    store_draft(&draft.get_untracked());
                    media.update(|l| l.insert(0, m));
                    picking.set(false);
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
    let open_picker = move |_| {
        picking.set(true);
        if media.with_untracked(Vec::is_empty) && !demo_requested() {
            leptos::task::spawn_local(async move {
                match crate::ipc::invoke("api_get", json!({"path": "/wpyar/v1/media?per_page=40"}))
                    .await
                {
                    Ok(v) => media.set(wpyar_core::posts::parse_media(&v["data"])),
                    Err(k) => msg.set(k),
                }
            });
        }
    };
    if !demo_requested() {
        leptos::task::spawn_local(async move {
            if let Ok(v) =
                crate::ipc::invoke("api_get", json!({"path": "/wpyar/v1/categories"})).await
            {
                cats.set(wpyar_core::posts::parse_terms(&v["data"]));
            }
        });
    }
    let key = draft.get_untracked().key();
    leptos::task::spawn_local(async move {
        let saved = crate::ipc::invoke("secret_get", json!({ "key": key }))
            .await
            .ok()
            .and_then(|v| v.as_str().map(Draft::from_json))
            .filter(|d| !d.is_blank());
        if let Some(d) = saved {
            draft.set(Draft { id, ..d });
            msg.set("edit.restored".to_owned());
        } else if id > 0 && !demo_requested() {
            match crate::ipc::invoke("api_get", json!({"path": format!("/wpyar/v1/posts/{id}")}))
                .await
            {
                Ok(v) => draft.set(draft_from_post(&v["data"])),
                Err(k) => msg.set(k),
            }
        }
        ready.set(true);
    });
    let save = move |status: &'static str| {
        if busy.get_untracked() || draft.with_untracked(Draft::is_blank) {
            return;
        }
        draft.update(|d| {
            if !(status == "publish" && d.status == "future" && !d.schedule.is_empty()) {
                status.clone_into(&mut d.status);
            }
        });
        let d = draft.get_untracked();
        store_draft(&d);
        if demo_requested() {
            done.run(true);
            return;
        }
        busy.set(true);
        msg.set("edit.saving".to_owned());
        leptos::task::spawn_local(async move {
            let (method, path) = d.save_target();
            let args = json!({"method": method, "path": path, "body": d.save_body()});
            match crate::ipc::invoke("api_send", args).await {
                Ok(_) => {
                    let _ = crate::ipc::invoke("secret_remove", json!({"key": d.key()})).await;
                    pending_edit(|l| pending::remove(l, &d.key())).await;
                    done.run(true);
                }
                Err(k) if pending::is_retryable(&k) => {
                    pending_edit(|l| pending::add(l, &d.key())).await;
                    msg.set("edit.queued".to_owned());
                }
                Err(k) => msg.set(k),
            }
            busy.set(false);
        });
    };
    view! {
        <section class="wy-editor">
            <button class="wy-btn wy-btn--plain" on:click=move |_| done.run(false)>
                <Icon name="chevl" class="wy-ic--sm" />{move || t(lang.get(), "edit.back")}
            </button>
            {move || (!ready.get()).then(|| view! { <p class="wy-muted">{t(lang.get(), "edit.loading")}</p> })}
            <label class="wy-field">
                <span class="wy-field__box">
                    <input
                        type="text"
                        enterkeyhint="next"
                        placeholder=move || t(lang.get(), "edit.title")
                        prop:value=move || draft.with(|d| d.title.clone())
                        on:input=move |e| {
                            draft.update(|d| d.title = event_target_value(&e));
                            store_draft(&draft.get_untracked());
                        }
                    />
                </span>
            </label>
            {move || draft.with(|d| d.body_locked).then(|| view! {
                <p class="wy-t-footnote wy-muted">{t(lang.get(), "edit.locked")}</p>
            })}
            <div class="wy-toolbar" role="toolbar" aria-label=move || t(lang.get(), "edit.format")>
                {[("bold", "bold", "edit.bold"), ("heading", "heading", "edit.heading"), ("ul", "ul", "edit.ul"), ("ol", "ol", "edit.ol"), ("link", "link", "edit.link")]
                    .into_iter()
                    .map(|(k, g, l)| view! {
                        <button
                            type="button"
                            class="wy-tb"
                            aria-label=move || t(lang.get(), l)
                            aria-pressed=move || pressed(k).to_string()
                            prop:disabled=move || draft.with(|d| d.body_locked)
                            on:click=move |_| fmt(k)
                        ><Icon name=g/></button>
                    })
                    .collect_view()}
                {voice_ok.then(|| view! {
                    <button
                        type="button"
                        class="wy-tb"
                        aria-label=move || t(lang.get(), "edit.voice")
                        aria-pressed=move || listening.get().to_string()
                        prop:disabled=move || draft.with(|d| d.body_locked)
                        on:click=dictate
                    ><Icon name="mic"/></button>
                })}
                <button
                    type="button"
                    class="wy-tb"
                    aria-label=move || t(lang.get(), "edit.preview")
                    aria-pressed=move || preview.get().to_string()
                    on:click=move |_| preview.update(|p| *p = !*p)
                ><Icon name="preview"/></button>
            </div>
            {move || preview.get().then(|| view! {
                <article
                    class="wy-preview"
                    dir=if lang.get().rtl() { "rtl" } else { "ltr" }
                    aria-label=t(lang.get(), "edit.preview")
                    inner_html=draft.with(|d| {
                        let h = wpyar_core::posts::preview_html(&d.text);
                        let title = d.title.trim();
                        if title.is_empty() { h } else { format!("<h1>{}</h1>{h}", title.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")) }
                    })
                ></article>
            })}
            <textarea
                node_ref=area
                class="wy-textarea"
                hidden=move || preview.get()
                rows="12"
                disabled=move || draft.with(|d| d.body_locked)
                placeholder=move || t(lang.get(), "edit.text")
                prop:value=move || draft.with(|d| d.text.clone())
                on:input=move |e| {
                    draft.update(|d| d.text = event_target_value(&e));
                    store_draft(&draft.get_untracked());
                }
                on:keyup=move |_| {
                    if let Some(el) = area.get_untracked() {
                        caret.set(el.selection_start().ok().flatten().unwrap_or(0) as usize);
                    }
                }
                on:click=move |_| {
                    if let Some(el) = area.get_untracked() {
                        caret.set(el.selection_start().ok().flatten().unwrap_or(0) as usize);
                    }
                }
            ></textarea>
            {move || (!cats.with(Vec::is_empty)).then(|| view! {
                <label class="wy-field">
                    <span class="wy-t-footnote wy-muted">{t(lang.get(), "edit.category")}</span>
                    <span class="wy-field__box">
                        <select
                            prop:value=move || draft.with(|d| d.category.to_string())
                            on:change=move |e| {
                                draft.update(|d| d.category = event_target_value(&e).parse().unwrap_or(0));
                                store_draft(&draft.get_untracked());
                            }
                        >
                            <option value="0">{t(lang.get(), "edit.nocat")}</option>
                            {cats.get().into_iter().map(|c| view! { <option value=c.id.to_string()>{c.name}</option> }).collect_view()}
                        </select>
                    </span>
                </label>
            })}
            <div class="wy-field">
                <span class="wy-t-footnote wy-muted">{move || t(lang.get(), "edit.featured")}</span>
                <div class="wy-featured">
                    {move || {
                        let id = draft.with(|d| d.featured);
                        let thumb = media.with(|m| m.iter().find(|x| x.id == id).map(|x| x.thumb.clone()));
                        (id > 0).then(|| match thumb {
                            Some(u) => view! { <img class="wy-featured__img" src=u alt="" loading="lazy" decoding="async" /> }.into_any(),
                            None => view! { <span class="wy-featured__img wy-featured__ph">{persian_digits(&format!("#{id}"))}</span> }.into_any(),
                        })
                    }}
                    <button class="wy-btn wy-btn--glass" on:click=open_picker>
                        {move || t(lang.get(), if draft.with(|d| d.featured) > 0 { "edit.featured.change" } else { "edit.featured.choose" })}
                    </button>
                    {move || (draft.with(|d| d.featured) > 0).then(|| view! {
                        <button class="wy-btn wy-btn--glass" on:click=move |_| {
                            draft.update(|d| d.featured = 0);
                            store_draft(&draft.get_untracked());
                        }>{t(lang.get(), "edit.featured.remove")}</button>
                    })}
                </div>
                {move || picking.get().then(|| view! {
                    <button class="wy-btn wy-btn--glass" disabled=move || uploading.get() on:click=add_photo>
                        {move || t(lang.get(), if uploading.get() { "edit.photo.busy" } else { "edit.photo.add" })}
                    </button>
                    <div class="wy-media-grid" role="listbox">
                        {move || media.with(Vec::is_empty).then(|| view! { <p class="wy-t-footnote wy-muted">{t(lang.get(), "edit.featured.empty")}</p> })}
                        {move || media.get().into_iter().map(|m| {
                            let id = m.id;
                            view! {
                                <button class="wy-media-grid__item" role="option" aria-label=m.title.clone()
                                    on:click=move |_| {
                                        draft.update(|d| d.featured = id);
                                        store_draft(&draft.get_untracked());
                                        picking.set(false);
                                    }>
                                    <img src=m.thumb alt="" loading="lazy" decoding="async" />
                                </button>
                            }
                        }).collect_view()}
                    </div>
                })}
            </div>
            <label class="wy-field">
                <span class="wy-t-footnote wy-muted">{move || t(lang.get(), "edit.schedule")}</span>
                <span class="wy-field__box">
                    <input
                        type="datetime-local"
                        prop:value=move || draft.with(|d| d.schedule.chars().take(16).collect::<String>().replace(' ', "T"))
                        on:change=move |e| {
                            let v = event_target_value(&e);
                            draft.update(|d| {
                                if v.is_empty() {
                                    d.schedule.clear();
                                    if d.status == "future" { d.status = "draft".to_owned(); }
                                } else {
                                    d.schedule = format!("{v}:00");
                                    d.status = "future".to_owned();
                                }
                            });
                            store_draft(&draft.get_untracked());
                        }
                    />
                </span>
            </label>
            {move || {
                let k = msg.get();
                (!k.is_empty()).then(|| view! { <p class="wy-t-footnote" role="status">{t(lang.get(), &k)}</p> })
            }}
            <div class="wy-editor__actions wy-savebar">
                <button class="wy-btn wy-btn--glass" prop:disabled=move || busy.get() on:click=move |_| save("draft")>
                    {move || t(lang.get(), "edit.draft")}
                </button>
                <button class="wy-btn wy-btn--primary" prop:disabled=move || busy.get() on:click=move |_| save("publish")>
                    {move || t(lang.get(), "edit.publish")}
                </button>
            </div>
        </section>
    }
}

#[component]
pub fn Posts(lang: RwSignal<Lang>) -> impl IntoView {
    // `#edit=0` opens the editor on a new post (golden screenshots).
    let start = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .and_then(|h| {
            h.trim_start_matches('#')
                .split('&')
                .find_map(|p| p.strip_prefix("edit=").and_then(|v| v.parse::<u64>().ok()))
        });
    let editing: RwSignal<Option<u64>> = RwSignal::new(start);
    crate::nav::guard(move || editing.get().is_some(), move || editing.set(None));
    let refresh = RwSignal::new(0_u32);
    view! {
        {move || match editing.get() {
            Some(id) => view! {
                <PostEditor lang=lang id=id done=Callback::new(move |saved| {
                    editing.set(None);
                    if saved { refresh.update(|n| *n += 1); }
                }) />
            }.into_any(),
            None => {
                let _ = refresh.get();
                view! { <PostList lang=lang editing=editing /> }.into_any()
            }
        }}
    }
}

#[component]
fn PostList(lang: RwSignal<Lang>, editing: RwSignal<Option<u64>>) -> impl IntoView {
    let items: RwSignal<Vec<PostItem>> = RwSignal::new(Vec::new());
    let pages = RwSignal::new(0_u32);
    let page = RwSignal::new(1_u32);
    let status = RwSignal::new(Status::Loading);
    let err = RwSignal::new(String::new());
    let filter = RwSignal::new(0_usize);
    let query = RwSignal::new(String::new());
    let reload = move || {
        page.set(1);
        load(
            FILTERS[filter.get_untracked()].0.to_owned(),
            query.get_untracked(),
            1,
            items,
            pages,
            status,
            err,
        );
    };
    reload();
    let waiting = RwSignal::new(0_usize);
    let sending = RwSignal::new(false);
    if !demo_requested() {
        leptos::task::spawn_local(async move { waiting.set(pending_load().await.len()) });
    }
    let send_pending = move |_| {
        if sending.get_untracked() {
            return;
        }
        sending.set(true);
        leptos::task::spawn_local(async move {
            for key in pending_load().await {
                let saved = crate::ipc::invoke("secret_get", json!({ "key": key }))
                    .await
                    .ok()
                    .and_then(|v| v.as_str().map(Draft::from_json));
                let Some(d) = saved.filter(|d| !d.is_blank()) else {
                    pending_edit(|l| pending::remove(l, &key)).await;
                    continue;
                };
                let (method, path) = d.save_target();
                let args = json!({"method": method, "path": path, "body": d.save_body()});
                match crate::ipc::invoke("api_send", args).await {
                    Ok(_) => {
                        let _ = crate::ipc::invoke("secret_remove", json!({ "key": key })).await;
                        pending_edit(|l| pending::remove(l, &key)).await;
                    }
                    Err(k) if pending::is_retryable(&k) => break,
                    Err(_) => {}
                }
            }
            waiting.set(pending_load().await.len());
            sending.set(false);
            reload();
        });
    };
    let more = move |_| {
        let n = page.get_untracked() + 1;
        page.set(n);
        load(
            FILTERS[filter.get_untracked()].0.to_owned(),
            query.get_untracked(),
            n,
            items,
            pages,
            status,
            err,
        );
    };
    view! {
        <section class="wy-posts">
            <button class="wy-btn wy-btn--primary" style=move || crate::shell::hide_if(!crate::shell::app_cfg().can_write("posts")) on:click=move |_| editing.set(Some(0))>
                <Icon name="plus" class="wy-ic--sm" />{move || t(lang.get(), "posts.new")}
            </button>
            {move || (waiting.get() > 0).then(|| {
                let l = lang.get();
                let n = if l == Lang::Fa { persian_digits(&waiting.get().to_string()) } else { waiting.get().to_string() };
                view! {
                    <section class="wy-banner wy-card">
                        <span>{n}" "{t(l, "posts.pending")}</span>
                        <button class="wy-btn wy-btn--primary" prop:disabled=move || sending.get() on:click=send_pending>
                            {move || t(lang.get(), if sending.get() { "posts.pending.sending" } else { "posts.pending.send" })}
                        </button>
                    </section>
                }
            })}
            <label class="wy-search wy-glass">
                <Icon name="search" class="wy-ic--sm" />
                <input
                    type="search"
                    enterkeyhint="search"
                    placeholder=move || t(lang.get(), "posts.search")
                    prop:value=move || query.get()
                    on:input=move |e| { query.set(event_target_value(&e)); crate::live::after_quiet("posts.q", reload); }
                    on:keydown=move |e| { if e.key() == "Enter" { reload(); } }
                />
            </label>
            <div class="wy-seg" role="radiogroup">
                {FILTERS.iter().enumerate().map(|(i, (id, _))| {
                    let key = format!("posts.f.{id}");
                    view! {
                        <label class="wy-seg__item">
                            <input type="radio" name="pfilter" prop:checked=move || filter.get() == i
                                on:change=move |_| { filter.set(i); reload(); } />
                            <span>{move || t(lang.get(), &key)}</span>
                        </label>
                    }
                }).collect_view()}
            </div>
            {move || (status.get() == Status::Loading && items.with(|v| !v.is_empty())).then(|| view! { <div class="wy-loadbar" role="progressbar" aria-busy="true"></div> })}
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| reload());
                match status.get() {
                    Status::Loading if items.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "inbox", "posts.none", retry),
                    Status::Failed if items.with(Vec::is_empty) => state_view(l, Shell::Failed, &err.get(), "inbox", "posts.none", retry),
                    _ if items.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "inbox", "posts.none", retry),
                    _ => view! {
                        <div class="wy-lstack">
                            {items.get().into_iter().map(|p| {
                                let pid = p.id;
                                let title = if p.title.is_empty() { t(l, "posts.untitled") } else { p.title.clone() };
                                let st = p.status.clone();
                                let (ico, tone) = match st.as_str() {
                                    "publish" => ("check", "var(--wy-success)"),
                                    "future" => ("bell", "var(--wy-amber)"),
                                    _ => ("edit", "var(--wy-text-3)"),
                                };
                                let sub_status = t(l, status_key(&p.status));
                                let sub_day = day(l, &p.date);
                                let mut acts = vec![Act {
                                    icon: "trash",
                                    label: t(l, "swipe.trash"),
                                    tone: "danger",
                                    run: Callback::new(move |()| {
                                        leptos::task::spawn_local(async move {
                                            let args = json!({"method": "DELETE", "path": format!("wpyar/v1/posts/{pid}"), "body": json!({})});
                                            if crate::ipc::invoke("api_send", args).await.is_ok() {
                                                items.update(|v| v.retain(|x| x.id != pid));
                                            }
                                        });
                                    }),
                                }];
                                if p.status != "publish" {
                                    acts.push(Act {
                                        icon: "upload",
                                        label: t(l, "swipe.publish"),
                                        tone: "success",
                                        run: Callback::new(move |()| {
                                            leptos::task::spawn_local(async move {
                                                let args = json!({"method": "PUT", "path": format!("wpyar/v1/posts/{pid}"), "body": json!({"status": "publish"})});
                                                if crate::ipc::invoke("api_send", args).await.is_ok() {
                                                    items.update(|v| {
                                                        if let Some(x) = v.iter_mut().find(|x| x.id == pid) {
                                                            x.status = "publish".to_owned();
                                                        }
                                                    });
                                                }
                                            });
                                        }),
                                    });
                                }
                                view! {
                                    <SwipeRow actions=acts on_tap=Callback::new(move |()| editing.set(Some(pid)))>
                                        <span class="wy-row__icon" style=format!("--c:{tone}")><Icon name=ico class="wy-ic--sm" /></span>
                                        <span class="wy-row__body">
                                            <span class="wy-row__title" dir="auto">{title}</span>
                                            <span class="wy-row__sub wy-t-footnote wy-muted">{sub_status}" · "<bdi dir="ltr">{sub_day}</bdi></span>
                                        </span>
                                        <span class="wy-row__trail wy-t-footnote">{(p.comments > 0).then(|| crate::fmt::num(l, &p.comments.to_string()))}</span>
                                    </SwipeRow>
                                }
                            }).collect_view()}
                        </div>
                        {(page.get() < pages.get()).then(|| view! {
                            <button class="wy-btn" on:click=more>{t(l, "posts.more")}</button>
                        })}
                    }.into_any(),
                }
            }}
        </section>
    }
}
