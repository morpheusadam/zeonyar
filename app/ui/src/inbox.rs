//! More tab: menu + comments moderation + form messages inbox.
use crate::dashboard::demo_requested;
use crate::icons::Icon;
use crate::lists::{state_view, Act, Shell, SwipeRow};
use leptos::prelude::*;
use serde_json::{json, Value};
use wpyar_core::i18n::{t, Lang};
use wpyar_core::inbox::{self, CommentItem, MessageItem, COMMENT_FILTERS};

const DEMO_COMMENTS: &str = r#"{"items":[
{"id":11,"post_title":"Winter boiler tips","author":"Ann Lee","email":"ann@example.com","content":"Great article, thank you! Does this also work for combi boilers?","date":"2026-12-16 09:12:00","status":"hold"},
{"id":12,"post_title":"Blocked drain guide","author":"Sam Brown","email":"sam@example.com","content":"Buy cheap watches here http://spam.example","date":"2026-12-15 17:40:00","status":"hold"},
{"id":13,"post_title":"Blocked drain guide","author":"Mia Clark","email":"mia@example.com","content":"Called them last week, fixed in an hour.","date":"2026-12-15 11:05:00","status":"hold"}],"total":3}"#;
const DEMO_MESSAGES: &str = r#"{"items":[
{"id":"flamingo:21","source":"flamingo","form":"Contact","subject":"Leaking tap","name":"Joe Hall","email":"joe@example.com","excerpt":"Hi, my kitchen tap has been dripping since Monday. Can someone come this week?","date":"2026-12-16T08:30:00","read":false},
{"id":"wpforms:7","source":"wpforms","form":"Quote","subject":"","name":"Eve Adams","email":"eve@example.com","excerpt":"Please send a quote for a new bathroom sink and fitting.","date":"2026-12-15T14:10:00","read":true}],"total":2}"#;

fn flag(key: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .is_some_and(|h| h.contains(key))
}

use crate::fmt::date as day;

fn demo(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn tone(status: &str) -> &'static str {
    match inbox::comment_tone(status) {
        "ok" => "wy-pill--success",
        "warn" => "wy-pill--warning",
        "bad" => "wy-pill--danger",
        _ => "wy-pill--neutral",
    }
}

#[derive(Clone, Copy, PartialEq)]
enum St {
    Loading,
    Ok,
    Failed,
}

/// More tab root: menu -> comments / messages / chat (sub-screen id `chat::MORE_ID`).
#[component]
pub fn More(lang: RwSignal<Lang>, add: Callback<()>) -> impl IntoView {
    let view_id =
        use_context::<crate::route::MoreView>().map_or_else(|| RwSignal::new(0_u8), |m| m.0);
    if let Some(n) = (1_u8..=14).find(|n| flag(&format!("sel={n}"))) {
        view_id.set(n);
    }
    // Android back: notify settings -> settings, any other sub-screen -> the menu.
    crate::nav::guard(
        move || view_id.get() != 0,
        move || view_id.set(if view_id.get_untracked() == 7 { 6 } else { 0 }),
    );
    view! {
        {move || match view_id.get() {
            1 => view! { <Comments lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            2 => view! { <Messages lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            3 => view! { <crate::manage::Notifications lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            4 => view! { <crate::manage::Media lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            6 => view! { <crate::settings::SettingsScreen lang=lang back=Callback::new(move |()| view_id.set(0)) notify=Callback::new(move |()| view_id.set(7)) /> }.into_any(),
            7 => view! { <crate::notify::NotifySettings lang=lang back=Callback::new(move |()| view_id.set(6)) /> }.into_any(),
            8 => view! { <crate::pages::PluginPages lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            9 => view! { <crate::shopmore::Customers lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            10 => view! { <crate::shopmore::Coupons lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            11 => view! { <crate::shopmore::Reports lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            15 => view! { <crate::shopmore::Fx lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            13 => view! { <crate::chat::Chat lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            crate::work::MORE_ID => view! { <crate::work::Work lang=lang back=Callback::new(move |()| view_id.set(0)) /> }.into_any(),
            12 => view! { <crate::shop::Products lang=lang /> }.into_any(),
            5 => view! { <crate::manage::Sites lang=lang back=Callback::new(move |()| view_id.set(0)) add=add /> }.into_any(),
            _ => view! {
                <section class="wy-posts">
                    <h2 class="wy-t-title3">{move || t(lang.get(), "tab.more")}</h2>
                    <div class="wy-tilegrid">
                        <button class="wy-tilegrid__item" style=move || crate::shell::hide_if(!crate::shell::app_cfg().can_see("comments")) on:click=move |_| view_id.set(1)>
                            <span class="wy-tilegrid__tile"><Icon name="msg" /></span>
                            <span>{move || t(lang.get(), "more.comments")}</span>
                        </button>
                        <button class="wy-tilegrid__item" style=move || crate::shell::hide_if(!crate::shell::app_cfg().can_see("forms")) on:click=move |_| view_id.set(2)>
                            <span class="wy-tilegrid__tile"><Icon name="inbox" /></span>
                            <span>{move || t(lang.get(), "more.messages")}</span>
                        </button>
                        <button class="wy-tilegrid__item" on:click=move |_| view_id.set(3)>
                            <span class="wy-tilegrid__tile"><Icon name="bell" /></span>
                            <span>{move || t(lang.get(), "more.notifs")}</span>
                        </button>
                        <button class="wy-tilegrid__item" style=move || crate::shell::hide_if(!crate::shell::app_cfg().can_see("media")) on:click=move |_| view_id.set(4)>
                            <span class="wy-tilegrid__tile"><Icon name="image" /></span>
                            <span>{move || t(lang.get(), "more.media")}</span>
                        </button>
                        <button class="wy-tilegrid__item" style=move || crate::shell::hide_if(!demo_requested() && crate::shell::app_cfg().plugin_pages().is_empty()) on:click=move |_| view_id.set(8)>
                            <span class="wy-tilegrid__tile"><Icon name="menu" /></span>
                            <span>{move || t(lang.get(), "more.plugins")}</span>
                        </button>
                        <button class="wy-tilegrid__item" style=move || crate::shell::hide_if(!demo_requested() && !use_context::<crate::shop::Woo>().is_some_and(|w| w.0.get())) on:click=move |_| view_id.set(12)>
                            <span class="wy-tilegrid__tile"><Icon name="box" /></span>
                            <span>{move || t(lang.get(), "tab.products")}</span>
                        </button>
                        <button class="wy-tilegrid__item" style=move || crate::shell::hide_if(!demo_requested() && !use_context::<crate::shop::Woo>().is_some_and(|w| w.0.get())) on:click=move |_| view_id.set(9)>
                            <span class="wy-tilegrid__tile"><Icon name="user" /></span>
                            <span>{move || t(lang.get(), "more.customers")}</span>
                        </button>
                        <button class="wy-tilegrid__item" style=move || crate::shell::hide_if(!demo_requested() && !use_context::<crate::shop::Woo>().is_some_and(|w| w.0.get())) on:click=move |_| view_id.set(10)>
                            <span class="wy-tilegrid__tile"><Icon name="tag" /></span>
                            <span>{move || t(lang.get(), "more.coupons")}</span>
                        </button>
                        <button class="wy-tilegrid__item" style=move || crate::shell::hide_if(!demo_requested() && !use_context::<crate::shop::Woo>().is_some_and(|w| w.0.get())) on:click=move |_| view_id.set(11)>
                            <span class="wy-tilegrid__tile"><Icon name="chart" /></span>
                            <span>{move || t(lang.get(), "more.reports")}</span>
                        </button>
                        <button class="wy-tilegrid__item" style=move || crate::shell::hide_if(!demo_requested() && !use_context::<crate::shop::Woo>().is_some_and(|w| w.0.get())) on:click=move |_| view_id.set(15)>
                            <span class="wy-tilegrid__tile"><Icon name="wallet" /></span>
                            <span>{move || t(lang.get(), "more.fx")}</span>
                        </button>
                        {crate::chat::menu_tile(lang, Callback::new(move |()| view_id.set(crate::chat::MORE_ID)))}
                        <button class="wy-tilegrid__item" on:click=move |_| view_id.set(crate::work::MORE_ID)>
                            <span class="wy-tilegrid__tile"><Icon name="check" /></span>
                            <span>{move || t(lang.get(), "more.work")}</span>
                        </button>
                        <button class="wy-tilegrid__item" on:click=move |_| view_id.set(5)>
                            <span class="wy-tilegrid__tile"><Icon name="globe" /></span>
                            <span>{move || t(lang.get(), "more.sites")}</span>
                        </button>
                        <button class="wy-tilegrid__item" on:click=move |_| view_id.set(6)>
                            <span class="wy-tilegrid__tile"><Icon name="gear" /></span>
                            <span>{move || t(lang.get(), "more.settings")}</span>
                        </button>
                    </div>
                </section>
            }.into_any(),
        }}
    }
}

fn load_comments(
    filter: usize,
    page: u32,
    items: RwSignal<Vec<CommentItem>>,
    total: RwSignal<u32>,
    st: RwSignal<St>,
    err: RwSignal<String>,
) {
    if demo_requested() {
        let p = inbox::parse_comments(&demo(DEMO_COMMENTS));
        total.set(p.total);
        items.set(p.items);
        st.set(St::Ok);
        return;
    }
    st.set(St::Loading);
    leptos::task::spawn_local(async move {
        let path = inbox::comments_path(COMMENT_FILTERS[filter].0, page);
        match crate::ipc::invoke("api_get", json!({ "path": path })).await {
            Ok(v) => {
                let p = inbox::parse_comments(&v["data"]);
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

#[component]
fn Comments(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let items: RwSignal<Vec<CommentItem>> = RwSignal::new(Vec::new());
    let total = RwSignal::new(0_u32);
    let page = RwSignal::new(1_u32);
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let filter = RwSignal::new(0_usize);
    let msg = RwSignal::new(String::new());
    let reply_to: RwSignal<Option<u64>> = RwSignal::new(None);
    let reply_text = RwSignal::new(String::new());
    let reload = move || {
        page.set(1);
        load_comments(filter.get_untracked(), 1, items, total, st, err);
    };
    reload();
    let more = move |_| {
        let n = page.get_untracked() + 1;
        page.set(n);
        load_comments(filter.get_untracked(), n, items, total, st, err);
    };
    // Moderate: on success the row leaves this filter's list.
    let act = move |id: u64, action: &'static str| {
        let Some((path, body)) = inbox::comment_action(id, action) else {
            return;
        };
        if demo_requested() {
            items.update(|l| l.retain(|c| c.id != id));
            return;
        }
        msg.set(String::new());
        leptos::task::spawn_local(async move {
            let args = json!({"method": "POST", "path": path, "body": body});
            match crate::ipc::invoke("api_send", args).await {
                Ok(_) => {
                    items.update(|l| l.retain(|c| c.id != id));
                    total.update(|n| *n = n.saturating_sub(1));
                }
                Err(k) => msg.set(k),
            }
        });
    };
    let send_reply = move |id: u64| {
        let Some((path, body)) = inbox::reply_request(id, &reply_text.get_untracked()) else {
            msg.set("inbox.reply.empty".into());
            return;
        };
        if demo_requested() {
            reply_to.set(None);
            return;
        }
        leptos::task::spawn_local(async move {
            let args = json!({"method": "POST", "path": path, "body": body});
            match crate::ipc::invoke("api_send", args).await {
                Ok(_) => {
                    reply_text.set(String::new());
                    reply_to.set(None);
                    msg.set(String::new());
                    // Replying also approves a held comment: drop it from the held list.
                    if filter.get_untracked() == 0 {
                        items.update(|l| l.retain(|c| c.id != id));
                    }
                }
                Err(k) => msg.set(k),
            }
        });
    };
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, Callback::new(move |()| back.run(())), "more.comments")}
            <div class="wy-pill-row">
                {COMMENT_FILTERS.iter().enumerate().map(|(i, (id, _))| {
                    let key = format!("inbox.cf.{id}");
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
            {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-field__hint" role="alert">{t(lang.get(), &m)}</p> }) }}
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| reload());
                match st.get() {
                    St::Loading if items.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "msg", "inbox.none.c", retry),
                    St::Failed if items.with(Vec::is_empty) => state_view(l, Shell::Failed, &err.get(), "msg", "inbox.none.c", retry),
                    _ if items.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "msg", "inbox.none.c", retry),
                    _ => view! {
                        <div class="wy-lstack">
                        {items.get().into_iter().map(|c| {
                            let id = c.id;
                            let status = c.status.clone();
                            let when = day(l, &c.date);
                            let mut acts = Vec::new();
                            for (a, icon, key, tone_) in [("approve", "check", "swipe.approve", "success"), ("spam", "ban", "swipe.spam", "danger")] {
                                if inbox::actions_for(&status).contains(&a) {
                                    acts.push(Act { icon, label: t(l, key), tone: tone_, run: Callback::new(move |()| act(id, a)) });
                                }
                            }
                            view! {
                                <SwipeRow actions=acts on_tap=Callback::new(move |()| {})>
                                <div class="wy-lbody wy-u-cb19fa">
                                    <div class="wy-u-da4033">
                                        <strong dir="auto">{c.author.clone()}</strong>
                                        <span class=format!("wy-pill {}", tone(&c.status))>{t(l, &format!("inbox.cs.{}", c.status))}</span>
                                    </div>
                                    <span class="wy-t-footnote wy-muted">{when}" · "<bdi>{c.post_title.clone()}</bdi></span>
                                    <p dir="auto">{c.content.clone()}</p>
                                    <div class="wy-u-180d23">
                                        {inbox::actions_for(&status).iter().map(|a| {
                                            let a = *a;
                                            let cls = if a == "approve" { "wy-btn wy-btn--sm wy-btn--primary" } else if a == "trash" { "wy-btn wy-btn--sm wy-btn--danger" } else { "wy-btn wy-btn--sm wy-btn--glass" };
                                            view! { <button class=cls on:click=move |_| act(id, a)>{t(l, &format!("inbox.a.{a}"))}</button> }
                                        }).collect_view()}
                                        {(status != "spam" && status != "trash").then(|| view! {
                                            <button class="wy-btn wy-btn--sm wy-btn--tinted" on:click=move |_| {
                                                reply_text.set(String::new());
                                                reply_to.set(if reply_to.get_untracked() == Some(id) { None } else { Some(id) });
                                            }>{t(l, "inbox.a.reply")}</button>
                                        })}
                                    </div>
                                    {move || (reply_to.get() == Some(id)).then(|| view! {
                                        <label class="wy-field">
                                            <textarea class="wy-textarea" rows="3"
                                                placeholder=t(lang.get(), "inbox.reply.ph")
                                                prop:value=move || reply_text.get()
                                                on:input=move |e| reply_text.set(event_target_value(&e))></textarea>
                                        </label>
                                        <button class="wy-btn wy-btn--primary" on:click=move |_| send_reply(id)>{t(lang.get(), "inbox.reply.send")}</button>
                                    })}
                                </div>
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

fn load_messages(
    page: u32,
    items: RwSignal<Vec<MessageItem>>,
    total: RwSignal<u32>,
    st: RwSignal<St>,
    err: RwSignal<String>,
) {
    if demo_requested() {
        let p = inbox::parse_messages(&demo(DEMO_MESSAGES));
        total.set(p.total);
        items.set(p.items);
        st.set(St::Ok);
        return;
    }
    st.set(St::Loading);
    leptos::task::spawn_local(async move {
        match crate::ipc::invoke("api_get", json!({ "path": inbox::messages_path(page) })).await {
            Ok(v) => {
                let p = inbox::parse_messages(&v["data"]);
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

#[component]
fn Messages(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let items: RwSignal<Vec<MessageItem>> = RwSignal::new(Vec::new());
    let total = RwSignal::new(0_u32);
    let page = RwSignal::new(1_u32);
    let st = RwSignal::new(St::Loading);
    let err = RwSignal::new(String::new());
    let open: RwSignal<Option<String>> = RwSignal::new(None);
    let reload = move || {
        page.set(1);
        load_messages(1, items, total, st, err);
    };
    reload();
    let more = move |_| {
        let n = page.get_untracked() + 1;
        page.set(n);
        load_messages(n, items, total, st, err);
    };
    // Opening a row expands it and marks it read (best effort, local flag flips at once).
    let toggle = move |id: String| {
        if open.get_untracked().as_deref() == Some(id.as_str()) {
            open.set(None);
            return;
        }
        open.set(Some(id.clone()));
        let unread = items.with_untracked(|l| l.iter().any(|m| m.id == id && !m.read));
        if !unread {
            return;
        }
        items.update(|l| {
            if let Some(m) = l.iter_mut().find(|m| m.id == id) {
                m.read = true;
            }
        });
        if demo_requested() {
            return;
        }
        if let Some(path) = inbox::message_read_path(&id) {
            leptos::task::spawn_local(async move {
                let _ = crate::ipc::invoke(
                    "api_send",
                    json!({"method": "POST", "path": path, "body": {}}),
                )
                .await;
            });
        }
    };
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, Callback::new(move |()| back.run(())), "more.messages")}
            {move || {
                let l = lang.get();
                let retry = Callback::new(move |()| reload());
                match st.get() {
                    St::Loading if items.with(Vec::is_empty) => state_view(l, Shell::Loading, "", "inbox", "inbox.none.m", retry),
                    St::Failed if items.with(Vec::is_empty) => state_view(l, Shell::Failed, &err.get(), "inbox", "inbox.none.m", retry),
                    _ if items.with(Vec::is_empty) => state_view(l, Shell::Empty, "", "inbox", "inbox.none.m", retry),
                    _ => view! {
                        <div class="wy-lstack">
                            {items.get().into_iter().map(|m| {
                                let id = m.id.clone();
                                let id2 = m.id.clone();
                                let title = if m.name.is_empty() { m.email.clone() } else { m.name.clone() };
                                let sub = format!("{} · {}", day(l, &m.date), if m.subject.is_empty() { m.form.clone() } else { m.subject.clone() });
                                let weight = if m.read { "font-weight:400" } else { "font-weight:700" };
                                let mail = format!("mailto:{}", m.email);
                                let excerpt = m.excerpt.clone();
                                let email = m.email.clone();
                                view! {
                                    <div class="wy-lcard wy-u-901210" on:click=move |_| toggle(id.clone())>
                                        <span class="wy-row__icon"><Icon name="mail" class="wy-ic--sm" /></span>
                                        <span class="wy-row__body">
                                            <span class="wy-row__title" style=weight>{title}</span>
                                            <span class="wy-row__sub wy-t-footnote wy-muted">{sub}</span>
                                        </span>
                                        {(!m.read).then(|| view! { <span class="wy-pill wy-pill--info">{t(l, "inbox.new")}</span> })}
                                        {move || (open.get().as_deref() == Some(id2.as_str())).then(|| view! {
                                            <div class="wy-u-9aba21">
                                                <p>{excerpt.clone()}</p>
                                                {(!email.is_empty()).then(|| view! {
                                                    <a class="wy-btn wy-btn--sm wy-btn--tinted" href=mail.clone()>{t(l, "inbox.a.email")}</a>
                                                })}
                                            </div>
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

/// Settings tab: app settings with the notification settings one level down.
#[component]
pub fn SettingsTab(lang: RwSignal<Lang>, go: Callback<usize>) -> impl IntoView {
    let sub = RwSignal::new(0_u8);
    crate::nav::guard(move || sub.get() != 0, move || sub.set(0));
    view! {
        {move || if sub.get() == 1 {
            view! { <crate::notify::NotifySettings lang=lang back=Callback::new(move |()| sub.set(0)) /> }.into_any()
        } else {
            view! { <crate::settings::SettingsScreen lang=lang back=Callback::new(move |()| go.run(0)) notify=Callback::new(move |()| sub.set(1)) /> }.into_any()
        }}
    }
}
