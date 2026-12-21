//! Chat with the site manager: one thread per site, messages, files and "update" cards the
//! freelancer sends from WordPress. The menu entry is deliberately tiny and self-contained so it
//! can move into any menu: [`menu_tile`] (one tile), [`UnreadBadge`] (reusable counter) and the
//! route id [`MORE_ID`] (`#/more/chat`). Everything else lives in [`Chat`].
use crate::dashboard::demo_requested;
use crate::icons::Icon;
use crate::ipc::Failure;
use leptos::prelude::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use wpyar_core::chat::{self, Delivery, Kind, Message, Pending, Row, Sender, Thread};
use wpyar_core::i18n::{t, Lang};

/// Sub-screen id inside the More tab (route `chat`).
pub const MORE_ID: u8 = 13;

const LIST_ID: &str = "wy-chat-list";
const INPUT_ID: &str = "wy-chat-input";
const POLL_MS: i32 = 5000;
/// The picker reads at most this many bytes (the server limit is 10 MB; the rest is for a clear
/// "too big" message instead of reading a huge file).
const PICK_CAP: f64 = 12.0 * 1024.0 * 1024.0;

const DEMO: &str = r#"{"site_name":"Demo site","unread":0,"messages":[
{"id":1,"sender":"site","author":"Sara","type":"text","title":null,"body":"سلام! پیش‌نمایش سایت آماده است.","file":null,"created_at":"2026-12-18T09:10:00Z","deleted":false,"read":true},
{"id":2,"sender":"app","author":"You","type":"text","title":null,"body":"عالیه، ممنون.","file":null,"created_at":"2026-12-18T09:14:00Z","deleted":false,"read":true},
{"id":3,"sender":"site","author":"Sara","type":"update","title":"منوی سایت عوض شد","body":"صفحه خدمات به منوی اصلی اضافه شد و سرعت صفحه اول بهتر شد.","file":null,"created_at":"2026-12-19T15:30:00Z","deleted":false,"read":true},
{"id":4,"sender":"site","author":"Sara","type":"file","title":null,"body":"","file":{"name":"report.pdf","mime":"application/pdf","size":238400,"url":""},"created_at":"2026-12-19T15:32:00Z","deleted":false,"read":true},
{"id":5,"sender":"app","author":"You","type":"text","title":null,"body":"این پیام حذف شد","file":null,"created_at":"2026-12-19T16:00:00Z","deleted":true,"read":true}]}"#;

thread_local! {
    static UNREAD: ArcRwSignal<u32> = ArcRwSignal::new(0);
    static IMAGES: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static SITE: RefCell<String> = const { RefCell::new(String::new()) };
}

// ---- unread counter + menu entry (the only parts the nav needs) -------------------------------

fn unread() -> ArcRwSignal<u32> {
    UNREAD.with(Clone::clone)
}

/// Ask the site for the unread count (one message, cheap). Any failure keeps the old number, so
/// an old plugin simply shows no badge.
pub fn refresh_unread() {
    if demo_requested() {
        unread().set(2);
        return;
    }
    leptos::task::spawn_local(async move {
        let args = json!({"afterId": 0, "beforeId": null, "limit": 1});
        if let Ok(v) = crate::ipc::invoke("api_chat_page", args).await {
            unread().set(chat::parse_page(&v).unread);
        }
    });
}

/// Small round counter; renders nothing at zero. Reusable anywhere (menu tile, hamburger icon).
#[component]
pub fn UnreadBadge(lang: RwSignal<Lang>) -> impl IntoView {
    let n = unread();
    view! {
        {move || {
            let c = n.get();
            (c > 0).then(|| {
                let l = lang.get();
                let shown = if c > 99 { "99+".to_owned() } else { crate::fmt::num(l, &c.to_string()) };
                let label = format!("{} {}", crate::fmt::num(l, &c.to_string()), t(l, "chat.unread"));
                view! { <span class="wy-chat-badge" role="status" aria-label=label>{shown}</span> }
            })
        }}
    }
}

/// The "chat" menu item: drop it into the More grid or the hamburger menu.
pub fn menu_tile(lang: RwSignal<Lang>, open: Callback<()>) -> impl IntoView {
    view! {
        <button class="wy-tilegrid__item" type="button" on:click=move |_| open.run(())>
            <span class="wy-tilegrid__tile wy-chat-tile"><Icon name="msg" /><UnreadBadge lang=lang /></span>
            <span>{move || t(lang.get(), "more.chat")}</span>
        </button>
    }
}

// ---- small helpers -----------------------------------------------------------------------------

fn now_iso() -> String {
    String::from(js_sys::Date::new_0().to_iso_string())
}

/// Minutes east of UTC for this device.
fn offset_min() -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    let o = -js_sys::Date::new_0().get_timezone_offset() as i32;
    o
}

async fn sleep(ms: i32) {
    let p = js_sys::Promise::new(&mut |res, _| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&res, ms);
        }
    });
    let _ = JsFuture::from(p).await;
}

fn page_hidden() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .is_some_and(|d| d.hidden())
}

fn list_el() -> Option<web_sys::Element> {
    web_sys::window()?.document()?.get_element_by_id(LIST_ID)
}

fn near_bottom() -> bool {
    match list_el() {
        Some(e) => e.scroll_height() - e.scroll_top() - e.client_height() < 120,
        None => true,
    }
}

fn scroll_end() {
    leptos::task::spawn_local(async {
        sleep(40).await;
        let _ = crate::glue::call("scrollEnd", &[JsValue::from_str(LIST_ID)]);
    });
}

fn live(alive: RwSignal<bool>) -> bool {
    alive.try_get_untracked().unwrap_or(false)
}

/// Text for a failed call: the plugin-too-old hint, else the site's own words, else the key text.
fn fail_text(l: Lang, f: &Failure) -> String {
    if chat::plugin_too_old(&f.key) {
        return t(l, "chat.too_old");
    }
    let fallback = t(l, &f.key);
    chat::error_text(Some(&f.message), &fallback).to_owned()
}

fn day_label(l: Lang, d: &str) -> String {
    let today = chat::shift_local(&now_iso(), offset_min());
    match chat::days_between(d, chat::day_of(&today)) {
        Some(0) => t(l, "dash.today"),
        Some(1) => t(l, "dash.yesterday"),
        _ => crate::fmt::date(l, d),
    }
}

fn site_key(id: i64) -> String {
    SITE.with(|s| format!("{}#{id}", s.borrow()))
}

fn cached(id: i64) -> Option<String> {
    IMAGES.with(|m| m.borrow().get(&site_key(id)).cloned())
}

fn remember(id: i64, url: String) {
    IMAGES.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= 40 {
            m.clear();
        }
        m.insert(site_key(id), url);
    });
}

fn grow(el: &web_sys::HtmlTextAreaElement) {
    let _ = el.set_attribute("style", "height:auto");
    let h = el.scroll_height().min(120);
    let _ = el.set_attribute("style", &format!("height:{h}px"));
}

fn reset_input() {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(INPUT_ID))
    {
        let _ = el.set_attribute("style", "");
    }
}

// ---- screen state ------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum St {
    Loading,
    Ok,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pull {
    First,
    Newer,
    Refresh,
    Older,
}

/// Every signal the chat screen shares between its parts (all `Copy`).
#[derive(Clone, Copy)]
struct Ctx {
    lang: RwSignal<Lang>,
    thread: RwSignal<Thread>,
    st: RwSignal<St>,
    err: RwSignal<String>,
    site: RwSignal<String>,
    note: RwSignal<String>,
    draft: RwSignal<String>,
    no_more: RwSignal<bool>,
    busy_old: RwSignal<bool>,
    read_sent: RwSignal<i64>,
    sheet: RwSignal<Option<i64>>,
    ask: RwSignal<bool>,
    viewer: RwSignal<Option<String>>,
    uploading: RwSignal<Option<String>>,
    alive: RwSignal<bool>,
}

impl Ctx {
    fn l(self) -> Lang {
        self.lang.get_untracked()
    }

    /// Short message above the composer, gone after 4 s.
    fn flash(self, text: String) {
        let _ = self.note.try_set(text.clone());
        leptos::task::spawn_local(async move {
            sleep(4000).await;
            if live(self.alive) && self.note.get_untracked() == text {
                self.note.set(String::new());
            }
        });
    }

    async fn pull(self, mode: Pull) {
        let (after, before) = match mode {
            Pull::First | Pull::Refresh => (0, None),
            Pull::Newer => (self.thread.with_untracked(Thread::newest_id), None),
            Pull::Older => (0, self.thread.with_untracked(Thread::oldest_id)),
        };
        let was_bottom = near_bottom();
        let (prev_h, prev_top) = list_el().map_or((0, 0), |e| (e.scroll_height(), e.scroll_top()));
        let res = if demo_requested() {
            serde_json::from_str::<Value>(DEMO).map_err(|_| Failure {
                key: "err.unknown".to_owned(),
                message: String::new(),
            })
        } else {
            let args = json!({"afterId": after, "beforeId": before, "limit": chat::PAGE});
            crate::ipc::invoke_full("api_chat_page", args).await
        };
        if !live(self.alive) {
            return;
        }
        match res {
            Ok(v) => {
                let page = chat::parse_page(&v);
                let before_len = self.thread.with_untracked(|t| t.messages().len());
                if mode == Pull::First {
                    SITE.with(|s| s.borrow_mut().clone_from(&page.site_name));
                    self.site.set(page.site_name.clone());
                    self.no_more.set(page.messages.len() < chat::PAGE as usize);
                    if page.unread == 0 {
                        self.read_sent.set(
                            page.messages
                                .iter()
                                .rev()
                                .find(|m| m.sender == Sender::Site)
                                .map_or(0, |m| m.id),
                        );
                    }
                } else if mode == Pull::Older && page.messages.len() < chat::PAGE as usize {
                    self.no_more.set(true);
                }
                self.thread.update(|t| t.merge(page.messages));
                self.st.set(St::Ok);
                let grew = self.thread.with_untracked(|t| t.messages().len()) > before_len;
                match mode {
                    Pull::First => scroll_end(),
                    Pull::Older => {
                        sleep(40).await;
                        if let Some(e) = list_el() {
                            e.set_scroll_top(e.scroll_height() - prev_h + prev_top);
                        }
                    }
                    Pull::Newer | Pull::Refresh => {
                        if grew && was_bottom {
                            scroll_end();
                        }
                    }
                }
                self.mark_read();
            }
            Err(f) => {
                if mode == Pull::First || self.thread.with_untracked(Thread::is_empty) {
                    self.err.set(fail_text(self.l(), &f));
                    self.st.set(St::Failed);
                } else if mode == Pull::Older {
                    self.flash(fail_text(self.l(), &f));
                }
            }
        }
    }

    /// Tell the site everything from it was seen (only when something new arrived).
    fn mark_read(self) {
        let last = self.thread.with_untracked(Thread::last_site_id);
        if last <= self.read_sent.get_untracked() {
            return;
        }
        if demo_requested() {
            self.read_sent.set(last);
            return;
        }
        leptos::task::spawn_local(async move {
            if crate::ipc::invoke_full("api_chat_read", json!({"lastId": last}))
                .await
                .is_ok()
                && live(self.alive)
            {
                self.read_sent.set(last);
                unread().set(0);
            }
        });
    }

    fn load_older(self) {
        if self.st.get_untracked() != St::Ok
            || self.no_more.get_untracked()
            || self.busy_old.get_untracked()
        {
            return;
        }
        self.busy_old.set(true);
        leptos::task::spawn_local(async move {
            self.pull(Pull::Older).await;
            let _ = self.busy_old.try_set(false);
        });
    }
}

async fn deliver(c: Ctx, local: u64, text: String) {
    let res = if demo_requested() {
        Ok(
            json!({"id": 1000 + local, "sender": "app", "author": "You", "type": "text",
            "title": null, "body": text, "file": null, "created_at": now_iso(),
            "deleted": false, "read": false}),
        )
    } else {
        crate::ipc::invoke_full("api_chat_send", json!({"text": text})).await
    };
    if !live(c.alive) {
        return;
    }
    match res.map(|v| chat::parse_message(&v)) {
        Ok(Some(m)) => c.thread.update(|t| t.confirm(local, m)),
        Ok(None) => {
            let msg = t(c.l(), "err.unknown");
            c.thread.update(|t| t.fail(local, &msg));
        }
        Err(f) => {
            let msg = fail_text(c.l(), &f);
            c.thread.update(|t| t.fail(local, &msg));
        }
    }
}

fn send(c: Ctx) {
    let text = c.draft.get_untracked();
    let Some(local) = c
        .thread
        .try_update(|t| t.add_pending(&text, &now_iso()))
        .flatten()
    else {
        return;
    };
    c.draft.set(String::new());
    reset_input();
    scroll_end();
    let text = text.trim().to_owned();
    leptos::task::spawn_local(deliver(c, local, text));
}

fn retry(c: Ctx, local: u64) {
    if let Some(text) = c.thread.try_update(|t| t.retry(local)).flatten() {
        leptos::task::spawn_local(deliver(c, local, text));
    }
}

fn attach(c: Ctx) {
    if c.uploading.get_untracked().is_some() {
        return;
    }
    // The picker must open inside the tap, so the call is made here and awaited afterwards.
    let Ok(p) = crate::glue::call_promise("filePick", &[JsValue::from_f64(PICK_CAP)]) else {
        c.flash(t(c.l(), "chat.err.pick"));
        return;
    };
    leptos::task::spawn_local(async move {
        let Ok(v) = JsFuture::from(p).await else {
            c.flash(t(c.l(), "chat.err.pick"));
            return;
        };
        let Some(s) = v.as_string().filter(|s| !s.is_empty()) else {
            return;
        };
        let Ok(info) = serde_json::from_str::<Value>(&s) else {
            c.flash(t(c.l(), "chat.err.pick"));
            return;
        };
        if let Some(k) = chat::upload_problem(info["size"].as_u64().unwrap_or(0)) {
            c.flash(t(c.l(), k));
            return;
        }
        let data = info["b64"].as_str().unwrap_or("").to_owned();
        if data.is_empty() {
            c.flash(t(c.l(), "chat.err.pick"));
            return;
        }
        let name = info["name"].as_str().unwrap_or("file").to_owned();
        let mime = info["mime"]
            .as_str()
            .filter(|m| !m.is_empty())
            .unwrap_or("application/octet-stream")
            .to_owned();
        let caption = c.draft.get_untracked().trim().to_owned();
        c.uploading.set(Some(name.clone()));
        scroll_end();
        let res = if demo_requested() {
            Ok(
                json!({"id": 2000, "sender": "app", "author": "You", "type": "file",
                "title": null, "body": caption, "created_at": now_iso(), "deleted": false,
                "read": false, "file": {"name": name, "mime": mime, "size": 1024, "url": ""}}),
            )
        } else {
            crate::ipc::invoke_full(
                "api_chat_upload",
                json!({"filename": name, "mime": mime, "data": data, "caption": caption}),
            )
            .await
        };
        if !live(c.alive) {
            return;
        }
        c.uploading.set(None);
        match res {
            Ok(v) => match chat::parse_message(&v) {
                Some(m) => {
                    c.thread.update(|t| t.merge(vec![m]));
                    if !caption.is_empty() {
                        c.draft.set(String::new());
                        reset_input();
                    }
                    scroll_end();
                }
                None => c.flash(t(c.l(), "err.unknown")),
            },
            Err(f) => c.flash(fail_text(c.l(), &f)),
        }
    });
}

fn open_file(c: Ctx, id: i64, name: String, mime: String) {
    if demo_requested() {
        c.flash(t(c.l(), "chat.saved"));
        return;
    }
    leptos::task::spawn_local(async move {
        let args = json!({"id": id, "save": true, "name": name});
        match crate::ipc::invoke_full("api_chat_file", args).await {
            Ok(v) => {
                let b64 = v["b64"].as_str().unwrap_or("").to_owned();
                let shared = match crate::glue::call_promise(
                    "shareFile",
                    &[
                        JsValue::from_str(&b64),
                        JsValue::from_str(&name),
                        JsValue::from_str(&mime),
                    ],
                ) {
                    Ok(p) => JsFuture::from(p)
                        .await
                        .ok()
                        .and_then(|r| r.as_string())
                        .is_some_and(|s| s == "shared"),
                    Err(_) => false,
                };
                if live(c.alive) && !shared {
                    let key = if v["path"].is_string() {
                        "chat.saved"
                    } else {
                        "chat.open_fail"
                    };
                    c.flash(t(c.l(), key));
                }
            }
            Err(f) => {
                if live(c.alive) {
                    c.flash(fail_text(c.l(), &f));
                }
            }
        }
    });
}

fn copy_message(c: Ctx, id: i64) {
    let text = c
        .thread
        .with_untracked(|t| t.find(id).cloned())
        .map(|m| match m.title.filter(|s| !s.is_empty()) {
            Some(title) => format!("{title}\n{}", m.body),
            None => m.body,
        })
        .unwrap_or_default();
    let _ = crate::glue::call("copyText", &[JsValue::from_str(&text), JsValue::NULL]);
    c.sheet.set(None);
    c.flash(t(c.l(), "chat.copied"));
}

fn delete_message(c: Ctx, id: i64) {
    leptos::task::spawn_local(async move {
        let res = if demo_requested() {
            Ok(json!({"deleted": true, "id": id}))
        } else {
            crate::ipc::invoke_full("api_chat_delete", json!({"id": id})).await
        };
        if !live(c.alive) {
            return;
        }
        c.sheet.set(None);
        c.ask.set(false);
        match res {
            Ok(_) => c.thread.update(|t| t.mark_deleted(id)),
            Err(f) => c.flash(fail_text(c.l(), &f)),
        }
    });
}

// ---- rows --------------------------------------------------------------------------------------

fn row_key(r: &Row) -> String {
    match r {
        Row::Day(d) => format!("d{d}"),
        Row::Msg(m) => format!("m{}:{}:{}", m.id, m.deleted, m.read),
        Row::Pending(p) => format!("p{}:{}", p.local, matches!(p.state, Delivery::Failed(_))),
    }
}

fn row_view(r: Row, c: Ctx) -> AnyView {
    let off = offset_min();
    match r {
        Row::Day(d) => view! {
            <div class="wy-chat__day"><span>{move || day_label(c.lang.get(), &d)}</span></div>
        }
        .into_any(),
        Row::Msg(m) => msg_view(m, c, off),
        Row::Pending(p) => pending_view(p, c, off),
    }
}

fn clock(l: Lang, iso: &str, off: i32) -> String {
    crate::fmt::num(l, chat::clock_of(&chat::shift_local(iso, off)))
}

fn msg_view(m: Message, c: Ctx, off: i32) -> AnyView {
    let lang = c.lang;
    let own = m.sender == Sender::App;
    let update = m.kind == Kind::Update && !m.deleted;
    let class = format!(
        "wy-cb {}{}{}",
        if own { "wy-cb--own" } else { "wy-cb--site" },
        if m.deleted { " is-deleted" } else { "" },
        if update { " wy-cb--update" } else { "" }
    );
    let mid = (!m.deleted).then(|| m.id.to_string());
    let created = m.created_at.clone();
    let time = move || clock(lang.get(), &created, off);
    let author = (!own && !m.author.is_empty() && !m.deleted).then(|| m.author.clone());
    let read = m.read;
    let tick = (own && !m.deleted).then(|| {
        view! {
            <span class="wy-cb__tick" class:is-read=read title=move || if read { t(lang.get(), "chat.read") } else { String::new() }>
                <Icon name="check" class="wy-ic--sm" />
                {read.then(|| view! { <Icon name="check" class="wy-ic--sm" /> })}
            </span>
        }
    });
    let body: AnyView = if m.deleted {
        view! { <p class="wy-cb__gone">{move || t(lang.get(), "chat.deleted")}</p> }.into_any()
    } else {
        let caption = (!m.body.is_empty()).then(|| m.body.clone());
        match (m.kind, m.file.clone()) {
            (Kind::Image, Some(f)) => view! {
                <Thumb c=c id=m.id name=f.name.clone() />
                {caption.map(|b| view! { <p class="wy-cb__t">{b}</p> })}
            }
            .into_any(),
            (Kind::File, Some(f)) => {
                let (id, name, mime) = (m.id, f.name.clone(), f.mime.clone());
                let size = f.size;
                let label = f.name;
                view! {
                    <button class="wy-cb__file" type="button" on:click=move |_| open_file(c, id, name.clone(), mime.clone())>
                        <span class="wy-cb__fileic"><Icon name="file" /></span>
                        <span class="wy-cb__filetx">
                            <span class="wy-cb__fname">{label}</span>
                            <span class="wy-cb__fsize wy-t-caption">
                                {move || {
                                    let l = lang.get();
                                    format!("{} · {}", crate::fmt::num(l, &chat::human_size(size, l == Lang::Fa)), t(l, "chat.download"))
                                }}
                            </span>
                        </span>
                    </button>
                    {caption.map(|b| view! { <p class="wy-cb__t">{b}</p> })}
                }
                .into_any()
            }
            (Kind::Update, _) => {
                let title = m.title.clone().filter(|s| !s.is_empty());
                view! {
                    <span class="wy-cb__tag">{move || t(lang.get(), "chat.update")}</span>
                    {title.map(|s| view! { <strong class="wy-cb__title">{s}</strong> })}
                    <p class="wy-cb__t">{m.body.clone()}</p>
                }
                .into_any()
            }
            _ => view! { <p class="wy-cb__t">{m.body.clone()}</p> }.into_any(),
        }
    };
    view! {
        <div class=class data-mid=mid>
            {author.map(|a| view! { <span class="wy-cb__author">{a}</span> })}
            {body}
            <span class="wy-cb__meta"><span class="wy-num">{time}</span>{tick}</span>
        </div>
    }
    .into_any()
}

fn pending_view(p: Pending, c: Ctx, off: i32) -> AnyView {
    let lang = c.lang;
    let local = p.local;
    let created = p.created_at.clone();
    let time = move || clock(lang.get(), &created, off);
    let failed = match &p.state {
        Delivery::Failed(e) => Some(e.clone()),
        Delivery::Sending => None,
    };
    let sending = failed.is_none();
    view! {
        <div class="wy-cb wy-cb--own" class:is-sending=sending class:is-failed=!sending>
            <p class="wy-cb__t">{p.text}</p>
            <span class="wy-cb__meta">
                <span class="wy-num">{time}</span>
                {sending.then(|| view! { <span class="wy-spinner" role="status"></span> })}
            </span>
            {failed.map(|e| view! {
                <p class="wy-cb__err" role="alert">{move || t(lang.get(), "chat.failed")}": "{e}</p>
                <span class="wy-cb__acts">
                    <button class="wy-btn wy-btn--sm wy-btn--tinted" type="button" on:click=move |_| retry(c, local)>{move || t(lang.get(), "retry")}</button>
                    <button class="wy-btn wy-btn--sm" type="button" on:click=move |_| c.thread.update(|t| t.discard(local))>{move || t(lang.get(), "chat.discard")}</button>
                </span>
            })}
        </div>
    }
    .into_any()
}

/// Image attachment: fetched through the authenticated native call, cached per site.
#[component]
fn Thumb(c: Ctx, id: i64, name: String) -> impl IntoView {
    let src: RwSignal<Option<String>> = RwSignal::new(cached(id));
    let bad = RwSignal::new(false);
    let load = move || {
        if src.get_untracked().is_some() {
            return;
        }
        bad.set(false);
        leptos::task::spawn_local(async move {
            let args = json!({"id": id, "save": false, "name": ""});
            match crate::ipc::invoke_full("api_chat_file", args).await {
                Ok(v) => {
                    let mime = v["mime"].as_str().unwrap_or("image/jpeg");
                    let url = format!("data:{mime};base64,{}", v["b64"].as_str().unwrap_or(""));
                    remember(id, url.clone());
                    let _ = src.try_set(Some(url));
                }
                Err(_) => {
                    let _ = bad.try_set(true);
                }
            }
        });
    };
    load();
    let alt = name.clone();
    view! {
        <button class="wy-cb__img" type="button" aria-label=name on:click=move |_| {
            if let Some(u) = src.get_untracked() {
                c.viewer.set(Some(u));
            } else if bad.get_untracked() {
                load();
            }
        }>
            {move || match src.get() {
                Some(u) => view! { <img src=u alt=alt.clone() decoding="async" /> }.into_any(),
                None if bad.get() => view! { <span class="wy-cb__imgbad"><Icon name="image" /></span> }.into_any(),
                None => view! { <span class="wy-skel wy-cb__imgskel"></span> }.into_any(),
            }}
        </button>
    }
}

fn sheet_view(id: i64, own: bool, c: Ctx) -> impl IntoView {
    let lang = c.lang;
    view! {
        <crate::components::Sheet title=t(lang.get_untracked(), "chat.title")>
            <div class="wy-sheet__actions">
                <button class="wy-btn" type="button" on:click=move |_| copy_message(c, id)>
                    {move || t(lang.get(), "chat.copy")}
                </button>
                {own.then(|| view! {
                    {move || if c.ask.get() {
                        view! {
                            <p class="wy-chat__ask">{move || t(lang.get(), "chat.delete.ask")}</p>
                            <button class="wy-btn wy-chat__danger" type="button" on:click=move |_| delete_message(c, id)>
                                {move || t(lang.get(), "chat.delete.yes")}
                            </button>
                        }.into_any()
                    } else {
                        view! {
                            <button class="wy-btn wy-chat__danger" type="button" on:click=move |_| c.ask.set(true)>
                                <Icon name="trash" class="wy-ic--sm" />{move || t(lang.get(), "chat.delete")}
                            </button>
                        }.into_any()
                    }}
                })}
                <button class="wy-btn" type="button" on:click=move |_| { c.ask.set(false); c.sheet.set(None); }>
                    {move || t(lang.get(), "shop.cancel")}
                </button>
            </div>
        </crate::components::Sheet>
    }
}

// ---- the screen --------------------------------------------------------------------------------

#[component]
pub fn Chat(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let c = Ctx {
        lang,
        thread: RwSignal::new(Thread::new()),
        st: RwSignal::new(St::Loading),
        err: RwSignal::new(String::new()),
        site: RwSignal::new(String::new()),
        note: RwSignal::new(String::new()),
        draft: RwSignal::new(String::new()),
        no_more: RwSignal::new(true),
        busy_old: RwSignal::new(false),
        read_sent: RwSignal::new(0),
        sheet: RwSignal::new(None),
        ask: RwSignal::new(false),
        viewer: RwSignal::new(None),
        uploading: RwSignal::new(None),
        alive: RwSignal::new(true),
    };
    on_cleanup(move || {
        let _ = c.alive.try_set(false);
    });
    crate::nav::guard(move || c.viewer.get().is_some(), move || c.viewer.set(None));
    crate::nav::guard(
        move || c.sheet.get().is_some(),
        move || {
            c.ask.set(false);
            c.sheet.set(None);
        },
    );

    let first = move || {
        c.st.set(St::Loading);
        leptos::task::spawn_local(c.pull(Pull::First));
    };
    first();

    // Poll while mounted and visible; every 4th round refreshes the whole latest page.
    leptos::task::spawn_local(async move {
        let mut tick = 0_u32;
        loop {
            sleep(POLL_MS).await;
            if !live(c.alive) {
                break;
            }
            if page_hidden() || c.st.get_untracked() != St::Ok {
                continue;
            }
            tick += 1;
            let mode = if chat::poll_is_refresh(tick) {
                Pull::Refresh
            } else {
                Pull::Newer
            };
            c.pull(mode).await;
        }
    });

    // Long press on a bubble opens the action sheet.
    leptos::task::spawn_local(async move {
        sleep(80).await;
        if !live(c.alive) {
            return;
        }
        let cb = Closure::<dyn Fn(JsValue)>::new(move |v: JsValue| {
            if !live(c.alive) {
                return;
            }
            if let Some(id) = v.as_string().and_then(|s| s.parse::<i64>().ok()) {
                c.ask.set(false);
                c.sheet.set(Some(id));
            }
        });
        let _ = crate::glue::call(
            "bindHold",
            &[JsValue::from_str(LIST_ID), cb.as_ref().clone()],
        );
        cb.forget();
    });

    let empty = Memo::new(move |_| c.thread.with(Thread::is_empty));
    let rows = move || c.thread.with(|t| t.rows(offset_min()));
    let selected = Memo::new(move |_| {
        c.sheet.get().and_then(|id| {
            c.thread.with(|t| {
                t.find(id)
                    .map(|m| (m.id, m.sender == Sender::App && !m.deleted))
            })
        })
    });

    view! {
        <section class="wy-chat">
            {crate::components::subhead(lang, Callback::new(move |()| back.run(())), "chat.title")}
            {move || {
                let s = c.site.get();
                (!s.is_empty()).then(|| view! { <p class="wy-chat__site wy-t-footnote wy-muted">{s}</p> })
            }}
            <div id=LIST_ID class="wy-chat__list" role="log" aria-live="polite" on:scroll=move |ev| {
                if event_target::<web_sys::Element>(&ev).scroll_top() < 48 {
                    c.load_older();
                }
            }>
                {move || match c.st.get() {
                    St::Loading => view! {
                        <div class="wy-chat__skel" role="status" aria-busy="true">
                            <span class="wy-skel wy-chat__skline"></span>
                            <span class="wy-skel wy-chat__skline wy-chat__skline--own"></span>
                            <span class="wy-skel wy-chat__skline"></span>
                        </div>
                    }.into_any(),
                    St::Failed => view! {
                        <section class="wy-error wy-card" role="alert">
                            <span class="wy-empty__icon"><Icon name="alert" class="wy-ic--lg" /></span>
                            <p>{move || c.err.get()}</p>
                            <button class="wy-btn wy-btn--primary" type="button" on:click=move |_| first()>
                                <Icon name="refresh" class="wy-ic--sm" />{move || t(lang.get(), "dash.retry")}
                            </button>
                        </section>
                    }.into_any(),
                    St::Ok => view! {
                        {move || empty.get().then(|| view! {
                            <div class="wy-chat__empty">
                                <span class="wy-empty__icon"><Icon name="msg" class="wy-ic--lg" /></span>
                                <h3 class="wy-t-headline">{move || t(lang.get(), "chat.empty.title")}</h3>
                                <p class="wy-muted">{move || t(lang.get(), "chat.empty.body")}</p>
                            </div>
                        })}
                        {move || (!c.no_more.get()).then(|| view! {
                            <button class="wy-btn wy-btn--sm wy-btn--tinted wy-chat__older" type="button" on:click=move |_| c.load_older()>
                                {move || if c.busy_old.get() {
                                    view! { <span class="wy-spinner"></span> }.into_any()
                                } else {
                                    view! { <span>{move || t(lang.get(), "chat.older")}</span> }.into_any()
                                }}
                            </button>
                        })}
                        <For each=rows key=row_key children=move |r| row_view(r, c) />
                    }.into_any(),
                }}
            </div>
            {move || {
                let n = c.note.get();
                (!n.is_empty()).then(|| view! { <p class="wy-chat__note" role="status">{n}</p> })
            }}
            {move || c.uploading.get().map(|n| view! {
                <div class="wy-chat__up" role="status">
                    <span class="wy-spinner"></span>
                    <span>{move || t(lang.get(), "chat.uploading")}</span>
                    <span class="wy-chat__upname">{n}</span>
                </div>
            })}
            <form class="wy-chat__composer" on:submit=move |ev| { ev.prevent_default(); send(c); }>
                <button class="wy-iconbtn" type="button" aria-label=move || t(lang.get(), "chat.attach")
                    disabled=move || c.uploading.get().is_some() on:click=move |_| attach(c)>
                    <Icon name="plus" />
                </button>
                <textarea id=INPUT_ID class="wy-chat__input" rows="1" dir="auto"
                    placeholder=move || t(lang.get(), "chat.placeholder")
                    prop:value=move || c.draft.get()
                    on:input=move |ev| {
                        let el = event_target::<web_sys::HtmlTextAreaElement>(&ev);
                        c.draft.set(el.value());
                        grow(&el);
                    }></textarea>
                <button class="wy-btn wy-btn--primary wy-chat__send" type="submit"
                    disabled=move || c.draft.get().trim().is_empty()>
                    {move || t(lang.get(), "chat.send")}
                </button>
            </form>
            {move || selected.get().map(|(id, own)| sheet_view(id, own, c))}
            {move || c.viewer.get().map(|u| view! {
                <div class="wy-chat__viewer" role="dialog" aria-modal="true" on:click=move |_| c.viewer.set(None)>
                    <button class="wy-iconbtn wy-chat__vx" type="button" aria-label=move || t(lang.get(), "media.close")>
                        <Icon name="x" />
                    </button>
                    <img src=u alt="" />
                </div>
            })}
        </section>
    }
}
