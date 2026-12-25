//! More > Settings > Notifications: per-site event types, quiet hours and sound.
//! Saved as one JSON (`notify::KEY`); the notifications centre and the push receiver read it.
use crate::dashboard::demo_requested;
use crate::icons::Icon;
use crate::ipc::invoke;
use crate::settings::{choice, section, toggle};
use leptos::prelude::*;
use serde_json::{json, Value};
use wpyar_core::i18n::{t, Lang};
use wpyar_core::notify::{self, NotifyPrefs};
use wpyar_core::notify_settings::{
    self as nxs, add_months, add_rule, days_until, detect_body, expiry_body, item_body,
    offset_chips, remove_rule, rules_body, toggle_offset, valid_date, Line, Remote, Rule,
};

const DEMO_SITES: [(&str, &str); 2] = [
    ("https://shop.example.com", "Example Shop"),
    ("https://blog.example.org", "Example Blog"),
];

/// Marks the post-pairing notification step as seen (shown or skipped), so it never repeats.
const ONB_KEY: &str = "app.notify_onb";

/// Push sites, tokens and prefs to the background worker (no-op on desktop).
pub async fn sync(lang: Lang) {
    let _ = invoke("notify_sync", json!({ "lang": lang.code() })).await;
}

/// Prefs must be stored BEFORE the sync: the worker reads them from the secret store.
fn save(p: &NotifyPrefs, lang: Lang) {
    let value = p.to_json();
    leptos::task::spawn_local(async move {
        let _ = invoke("secret_set", json!({ "key": notify::KEY, "value": value })).await;
        sync(lang).await;
    });
}

/// Load saved prefs into `p` (demo mode keeps the defaults so goldens are stable).
pub fn load(p: RwSignal<NotifyPrefs>) {
    if demo_requested() {
        return;
    }
    leptos::task::spawn_local(async move {
        if let Ok(v) = invoke("secret_get", json!({ "key": notify::KEY })).await {
            if let Some(text) = v.as_str() {
                let _ = p.try_set(NotifyPrefs::from_json(text));
            }
        }
    });
}

fn type_label(kind: &str) -> &'static str {
    match kind {
        "order" => "nset.type.order",
        "comment" => "nset.type.comment",
        "form" => "nset.type.form",
        "summary" => "nset.type.summary",
        "security" => "nset.type.security",
        "expiry" => "nset.type.expiry",
        "reminder" => "nset.type.reminder",
        "chat_message" => "nset.type.chat",
        "work" => "nset.type.work",
        _ => "nset.type.low_stock",
    }
}

fn time_row(
    lang: RwSignal<Lang>,
    key: &'static str,
    get: impl Fn() -> u16 + Copy + Send + Sync + 'static,
    set: impl Fn(u16) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <label class="wy-row wy-row-flex wy-u-daae84">
            <span class="wy-row__title">{move || t(lang.get(), key)}</span>
            <input type="time" dir="ltr" class="wy-time" prop:value=move || notify::hhmm(get())
                aria-label=move || t(lang.get(), key)
                on:change=move |ev| {
                    if let Some(m) = notify::parse_hhmm(&event_target_value(&ev)) {
                        set(m);
                    }
                } />
        </label>
    }
}

/// `(site url, display name)` of every paired site.
fn load_sites(list: RwSignal<Vec<(String, String)>>) {
    if demo_requested() {
        list.set(
            DEMO_SITES
                .iter()
                .map(|(u, n)| ((*u).into(), (*n).into()))
                .collect(),
        );
        return;
    }
    leptos::task::spawn_local(async move {
        if let Ok(v) = invoke("sites", json!({})).await {
            let rows = v.as_array().map(Vec::as_slice).unwrap_or_default();
            let _ = list.try_set(
                rows.iter()
                    .map(|s: &Value| {
                        (
                            s["site"].as_str().unwrap_or_default().to_owned(),
                            s["name"].as_str().unwrap_or_default().to_owned(),
                        )
                    })
                    .collect(),
            );
        }
    });
}

/// URL of the active site ("" until loaded or in demo mode).
pub fn load_active(active: RwSignal<String>) {
    if demo_requested() {
        active.set(DEMO_SITES[0].0.to_owned());
        return;
    }
    leptos::task::spawn_local(async move {
        if let Ok(v) = invoke("sites", json!({})).await {
            let rows = v.as_array().map(Vec::as_slice).unwrap_or_default();
            if let Some(s) = rows.iter().find(|s| s["active"].as_bool() == Some(true)) {
                let _ = active.try_set(s["site"].as_str().unwrap_or_default().to_owned());
            }
        }
    });
}

/// Play the chosen sound once (Web Audio) and buzz when the device can; `silent` plays nothing.
fn preview_sound(sound: &str) {
    let tones = match sound {
        "silent" => return,
        "chime" => "[[660,0],[990,0.16]]",
        _ => "[[880,0]]",
    };
    if let Ok(arr) = js_sys::JSON::parse(tones) {
        let _ = crate::glue::call("tone", &[arr]);
    }
}

const CSS: &str = ".nx-form{display:grid;gap:12px;padding:var(--wy-s-4)}.nx-chips{display:flex;flex-wrap:wrap;gap:8px}.nx-err{color:var(--wy-danger-text)}.wy-time{font:inherit;color:var(--wy-text);background:var(--wy-fill-inset);border:1px solid var(--wy-sep);border-radius:10px;padding:8px 10px;min-block-size:44px}\
.nx-cards{display:grid;gap:10px;margin-block:var(--wy-s-3)}\
.nx-card{all:unset;box-sizing:border-box;display:flex;align-items:center;gap:14px;inline-size:100%;min-block-size:76px;padding:12px 14px;border-radius:16px;background:var(--wy-fill-inset);border:1px solid var(--wy-sep);border-inline-start:4px solid var(--wy-sep);cursor:pointer;color:var(--wy-text)}\
.nx-card:focus-visible{outline:2px solid var(--wy-primary);outline-offset:2px}\
.nx-card.is-ok{border-inline-start-color:var(--wy-success)}.nx-card.is-warn{border-inline-start-color:var(--wy-warning)}.nx-card.is-crit{border-inline-start-color:var(--wy-danger)}.nx-card.is-empty{border-style:dashed}\
.nx-ring{position:relative;flex:none;inline-size:60px;block-size:60px;display:grid;place-items:center}\
.nx-ring svg{position:absolute;inset:0;transform:rotate(-90deg)}.nx-ring circle{fill:none;stroke-width:5}\
.nx-trk{stroke:var(--wy-sep)}.nx-val{stroke:var(--wy-text-2);stroke-linecap:round}\
.is-ok .nx-val{stroke:var(--wy-success)}.is-warn .nx-val{stroke:var(--wy-warning)}.is-crit .nx-val{stroke:var(--wy-danger)}\
.nx-ring b{position:relative;font-size:16px;font-variant-numeric:tabular-nums}\
.nx-cardtxt{display:flex;flex-direction:column;gap:2px;min-inline-size:0;flex:1}\
.nx-badge{flex:none;align-self:flex-start;padding:2px 10px;border-radius:99px;font-size:12px;font-weight:700;background:var(--wy-fill-inset);color:var(--wy-text-2)}\
.is-ok .nx-badge{background:var(--wy-success-bg);color:var(--wy-success-text)}.is-warn .nx-badge{background:var(--wy-warning-bg);color:var(--wy-warning-text)}.is-crit .nx-badge{background:var(--wy-danger-bg);color:var(--wy-danger-text)}\
.nx-presets{display:flex;flex-wrap:wrap;gap:8px}\
.nx-sheet{display:grid;gap:12px;padding-block-end:var(--wy-s-3)}.nx-sheet .wy-btn{min-block-size:44px}\
.nx-actions{display:flex;gap:8px;flex-wrap:wrap}.nx-actions .wy-btn{flex:1}\
@media (prefers-reduced-motion:no-preference){.nx-val{transition:stroke-dashoffset .4s ease}}";

#[component]
pub fn NotifySettings(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let p = RwSignal::new(NotifyPrefs::default());
    let tested = RwSignal::new(false);
    let sites: RwSignal<Vec<(String, String)>> = RwSignal::new(Vec::new());
    let phone = RwSignal::new(Phone::default());
    load(p);
    load_sites(sites);
    let refresh = move || {
        if demo_requested() {
            return;
        }
        leptos::task::spawn_local(async move {
            let ph = phone_status().await;
            let _ = phone.try_set(ph);
        });
    };
    refresh();
    // Coming back from the phone's own settings screen: show the new permission state.
    let _ = window_event_listener(leptos::ev::visibilitychange, move |_| refresh());
    let edit = move |f: &dyn Fn(&mut NotifyPrefs)| {
        p.update(|x| f(x));
        save(&p.get_untracked(), lang.get_untracked());
    };
    let set_master = move |v: bool| {
        edit(&|x| x.enabled = v);
        if v {
            leptos::task::spawn_local(async move {
                let ph = ask_permission().await;
                let _ = phone.try_set(ph);
            });
        }
    };
    view! {
        <section class="wy-posts">
            <style>{CSS}</style>
            {crate::components::subhead(lang, back, "more.notifs")}

            {move || phone.get().supported.then(|| view! {
                <div class="wy-list wy-card">
                    {toggle(lang, "nset.master", move || p.get().enabled, set_master)}
                    <div class="wy-row wy-row-flex wy-u-daae84">
                        <span class="wy-row__title">{t(lang.get(), "nset.perm")}</span>
                        <span class="wy-t-footnote wy-muted">{t(lang.get(), perm_key(phone.get()))}</span>
                    </div>
                    {(!phone.get().granted).then(|| view! {
                        <div class="nx-form">
                            <button class="wy-btn wy-btn--tinted wy-btn--block" type="button"
                                on:click=move |_| {
                                    if phone.get_untracked().denied {
                                        open_phone("app");
                                    } else {
                                        leptos::task::spawn_local(async move {
                                            let ph = ask_permission().await;
                                            let _ = phone.try_set(ph);
                                        });
                                    }
                                }>
                                {move || t(lang.get(), if phone.get().denied { "nset.perm.open" } else { "nset.perm.allow" })}
                            </button>
                        </div>
                    })}
                </div>
                <p class="wy-t-footnote wy-muted">{move || t(lang.get(), "nset.master_hint")}</p>
                {move || {
                    let ph = phone.get();
                    let stale = ph.last_run > 0.0 && js_sys::Date::now() - ph.last_run > 7_200_000.0;
                    (p.get().enabled && (ph.xiaomi || stale)).then(|| view! {
                        {section(lang, "nset.bg.title")}
                        <div class="wy-list wy-card nx-form">
                            <p class="wy-t-footnote wy-muted">{t(lang.get(), if stale { "nset.bg.stale" } else { "nset.bg.hint" })}</p>
                            <button class="wy-btn wy-btn--tinted wy-btn--block" type="button" on:click=move |_| open_phone("autostart")>
                                {t(lang.get(), "nset.bg.autostart")}
                            </button>
                            <button class="wy-btn wy-btn--tinted wy-btn--block" type="button" on:click=move |_| open_phone("battery")>
                                {t(lang.get(), "nset.bg.battery")}
                            </button>
                        </div>
                    })
                }}
            })}

            {section(lang, "nset.sound")}
            <div class="wy-list wy-card">
                {choice(lang, "nsound",
                    vec![("default", "nset.sound.default"), ("chime", "nset.sound.chime"), ("silent", "nset.sound.silent")],
                    move || p.get().sound,
                    move |v| edit(&|x| x.sound.clone_from(&v)))}
            </div>
            <button class="wy-btn wy-btn--tinted wy-btn--block" type="button"
                on:click=move |_| { preview_sound(&p.get_untracked().sound); tested.set(true); }>
                <Icon name="bell" class="wy-ic--sm" />{move || t(lang.get(), "nset.test")}
            </button>
            {move || tested.get().then(|| view! {
                <div class="wy-list wy-card" role="status">
                    <div class="wy-row">
                        <span class="wy-row__icon"><Icon name="bell" class="wy-ic--sm" /></span>
                        <span class="wy-row__body">
                            <span class="wy-row__title">{t(lang.get(), "nset.test.title")}</span>
                            <span class="wy-row__sub wy-t-footnote wy-muted">{t(lang.get(), "nset.test.body")}</span>
                        </span>
                    </div>
                </div>
            })}

            {section(lang, "nset.quiet")}
            <div class="wy-list wy-card">
                {toggle(lang, "nset.quiet_on", move || p.get().quiet, move |v| edit(&|x| x.quiet = v))}
                {move || p.get().quiet.then(|| view! {
                    {time_row(lang, "nset.from", move || p.get().quiet_from, move |m| edit(&|x| x.quiet_from = m))}
                    {time_row(lang, "nset.to", move || p.get().quiet_to, move |m| edit(&|x| x.quiet_to = m))}
                })}
            </div>
            <p class="wy-t-footnote wy-muted">{move || t(lang.get(), "nset.quiet_hint")}</p>

            {move || sites.get().into_iter().map(|(url, name)| {
                let title = if name.is_empty() { url.clone() } else { name };
                let initial = title.trim_start_matches("https://").trim_start_matches("http://").chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                view! {
                    <h3 class="wy-section-title wy-site-head"><span class="wy-avatar wy-avatar--letter wy-avatar--sm">{initial}</span><bdi>{title}</bdi></h3>
                    <div class="wy-list wy-card">
                        {notify::TYPES.iter().map(|kind| {
                            let kind: &'static str = kind;
                            let (u1, u2) = (url.clone(), url.clone());
                            view! {
                                <label class="wy-row wy-row-flex wy-u-daae84">
                                    <span class="wy-row__title">{move || t(lang.get(), type_label(kind))}</span>
                                    <input class="wy-switch" type="checkbox" role="switch"
                                        prop:checked=move || p.get().allows(&u1, kind)
                                        on:change=move |ev| {
                                            let on = event_target_checked(&ev);
                                            edit(&|x| x.set_type(&u2, kind, on));
                                        } />
                                </label>
                            }
                        }).collect_view()}
                    </div>
                }
            }).collect_view()}

            {(!demo_requested()).then(|| view! { <ExpiryEditor lang=lang /> })}
            {(!demo_requested()).then(|| view! { <SchedEditor lang=lang /> })}
        </section>
    }
}

/// What the phone side reports (`notify_status`); all false/0 on desktop or before it loads.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Phone {
    pub supported: bool,
    pub granted: bool,
    pub denied: bool,
    pub xiaomi: bool,
    pub last_run: f64,
}

impl Phone {
    fn from_json(v: &Value) -> Self {
        let perm = v["permission"].as_str().unwrap_or("prompt");
        Self {
            supported: v["supported"].as_bool() == Some(true),
            granted: perm == "granted",
            denied: perm == "denied",
            xiaomi: v["xiaomi"].as_bool() == Some(true),
            last_run: v["lastRun"].as_f64().unwrap_or(0.0),
        }
    }
}

fn perm_key(ph: Phone) -> &'static str {
    if ph.granted {
        "nset.perm.granted"
    } else if ph.denied {
        "nset.perm.denied"
    } else {
        "nset.perm.unknown"
    }
}

pub async fn phone_status() -> Phone {
    match invoke("notify_status", json!({})).await {
        Ok(v) => Phone::from_json(&v),
        Err(_) => Phone::default(),
    }
}

pub async fn ask_permission() -> Phone {
    let _ = invoke("notify_permission", json!({})).await;
    phone_status().await
}

fn open_phone(kind: &'static str) {
    leptos::task::spawn_local(async move {
        let _ = invoke("notify_open", json!({ "kind": kind })).await;
    });
}

/// True when the post-pairing notification step should be offered: not demo, never seen, and
/// this build can actually deliver notifications.
pub async fn should_offer() -> bool {
    if demo_requested() {
        return false;
    }
    if let Ok(v) = invoke("secret_get", json!({ "key": ONB_KEY })).await {
        if v.as_str().is_some() {
            return false;
        }
    }
    phone_status().await.supported
}

/// Once per install: ask the phone for permission and switch background notifications on.
/// They used to start off behind a skippable step, so most phones never got any.
pub async fn auto_enable() {
    const AUTO_KEY: &str = "app.notify_auto";
    if demo_requested() {
        return;
    }
    if let Ok(v) = invoke("secret_get", json!({ "key": AUTO_KEY })).await {
        if v.as_str().is_some() {
            return;
        }
    }
    if !phone_status().await.supported {
        return;
    }
    let ph = ask_permission().await;
    let mut p = invoke("secret_get", json!({ "key": notify::KEY }))
        .await
        .ok()
        .and_then(|v| v.as_str().map(NotifyPrefs::from_json))
        .unwrap_or_default();
    if ph.granted && !p.enabled {
        p.enabled = true;
        let _ = invoke("secret_set", json!({ "key": notify::KEY, "value": p.to_json() })).await;
    }
    let _ = invoke("secret_set", json!({ "key": AUTO_KEY, "value": "1" })).await;
}

async fn mark_offered() {
    let _ = invoke("secret_set", json!({ "key": ONB_KEY, "value": "1" })).await;
}

/// Signals of the expiry editor. All `Copy`; async callbacks must use `try_set`.
#[derive(Clone, Copy)]
struct Ed {
    shown: RwSignal<bool>,
    remote: RwSignal<Option<Remote>>,
    enabled: RwSignal<bool>,
    offsets: RwSignal<Vec<u32>>,
    name: RwSignal<String>,
    ddate: RwSignal<String>,
    hdate: RwSignal<String>,
    rules: RwSignal<Vec<Rule>>,
    msg: RwSignal<Option<(String, bool)>>,
    busy: RwSignal<bool>,
    nr_title: RwSignal<String>,
    nr_date: RwSignal<String>,
    nr_rep: RwSignal<String>,
    sk: RwSignal<Option<&'static str>>,
    sdate: RwSignal<String>,
    sprov: RwSignal<String>,
    slink: RwSignal<String>,
}

impl Ed {
    fn new() -> Self {
        Self {
            shown: RwSignal::new(false),
            remote: RwSignal::new(None),
            enabled: RwSignal::new(true),
            offsets: RwSignal::new(vec![30, 7, 1]),
            name: RwSignal::new(String::new()),
            ddate: RwSignal::new(String::new()),
            hdate: RwSignal::new(String::new()),
            rules: RwSignal::new(Vec::new()),
            msg: RwSignal::new(None),
            busy: RwSignal::new(false),
            nr_title: RwSignal::new(String::new()),
            nr_date: RwSignal::new(String::new()),
            nr_rep: RwSignal::new("none".to_owned()),
            sk: RwSignal::new(None),
            sdate: RwSignal::new(String::new()),
            sprov: RwSignal::new(String::new()),
            slink: RwSignal::new(String::new()),
        }
    }

    fn apply(self, r: Remote) {
        let _ = self.enabled.try_set(r.enabled);
        let _ = self.offsets.try_set(r.offsets.clone());
        let _ = self.name.try_set(r.domain_name.clone());
        let _ = self.ddate.try_set(r.domain_date.clone());
        let _ = self.hdate.try_set(r.hosting_date.clone());
        let _ = self.rules.try_set(r.rules.clone());
        let _ = self.remote.try_set(Some(r));
        let _ = self.shown.try_set(true);
    }

    /// Fetch the plugin's settings. Old plugin, 403 or any error leaves the section hidden.
    fn load(self) {
        if demo_requested() {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(v) = invoke("api_get", json!({ "path": nxs::PATH })).await {
                if let Some(r) = nxs::parse(&v["data"]) {
                    self.apply(r);
                }
            }
        });
    }

    /// PUT a partial body; the reply is the new settings. `clear_new` empties the add form.
    fn put(self, body: Value, clear_new: bool) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.msg.set(None);
        leptos::task::spawn_local(async move {
            let args = json!({ "method": "PUT", "path": nxs::PATH, "body": body });
            match invoke("api_send", args).await {
                Ok(v) => {
                    if let Some(r) = nxs::parse(&v) {
                        self.apply(r);
                    }
                    if clear_new {
                        let _ = self.nr_title.try_set(String::new());
                        let _ = self.nr_date.try_set(String::new());
                        let _ = self.nr_rep.try_set("none".to_owned());
                    }
                    let _ = self.msg.try_set(Some(("nx.saved".to_owned(), true)));
                }
                Err(k) => {
                    let _ = self.msg.try_set(Some((k, false)));
                    // Undo the optimistic repaint with what the site really holds.
                    self.load();
                }
            }
            let _ = self.busy.try_set(false);
        });
    }

    /// Open the editor sheet for one dated item.
    fn open_item(self, key: &'static str, l: &Line) {
        self.sdate.set(l.date.clone());
        self.sprov.set(l.provider.clone());
        self.slink.set(l.link.clone());
        self.msg.set(None);
        self.sk.set(Some(key));
    }

    /// Optimistic save: repaint the card at once, close the sheet, then PUT.
    fn save_item(self, key: &'static str) {
        if self.busy.get_untracked() {
            return;
        }
        let (date, prov, link) = (
            self.sdate.get_untracked(),
            self.sprov.get_untracked(),
            self.slink.get_untracked(),
        );
        match item_body(key, &date, &prov, &link) {
            Ok(body) => {
                let today = today_iso();
                self.remote.update(|r| {
                    if let Some(r) = r {
                        let l = match key {
                            "domain" => &mut r.domain,
                            "hosting" => &mut r.hosting,
                            "ssl" => &mut r.ssl,
                            _ => &mut r.support,
                        };
                        l.date = date.trim().to_owned();
                        l.provider = prov.trim().to_owned();
                        l.link = link.trim().to_owned();
                        l.days_left = days_until(&today, &l.date);
                        l.source = if l.date.is_empty() { "none" } else { "manual" }.to_owned();
                    }
                });
                self.sk.set(None);
                self.put(body, false);
            }
            Err(k) => self.msg.set(Some((k.to_owned(), false))),
        }
    }

    fn detect(self) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.msg.set(None);
        let name = self.name.get_untracked();
        leptos::task::spawn_local(async move {
            let args = json!({ "method": "POST", "path": nxs::DETECT_PATH, "body": detect_body("domain", &name) });
            match invoke("api_send", args).await {
                Ok(v) => {
                    let date: String = v["date"]
                        .as_str()
                        .unwrap_or_default()
                        .chars()
                        .take(10)
                        .collect();
                    if v["ok"].as_bool() == Some(true) && valid_date(&date) {
                        let _ = self.sdate.try_set(date);
                        let _ = self.msg.try_set(Some(("nx.detect_ok".to_owned(), true)));
                    } else {
                        let _ = self.msg.try_set(Some(("nx.detect_none".to_owned(), false)));
                    }
                }
                Err(k) => {
                    let _ = self.msg.try_set(Some((k, false)));
                }
            }
            let _ = self.busy.try_set(false);
        });
    }
}

fn days_text(lang: Lang, l: &Line) -> String {
    match l.days_left {
        None => t(lang, "nx.src.none"),
        Some(0) => t(lang, "nx.days_today"),
        Some(n) if n > 0 => {
            t(lang, "nx.days_left").replace("{n}", &crate::fmt::num(lang, &n.to_string()))
        }
        Some(n) => t(lang, "nx.expired").replace("{n}", &crate::fmt::num(lang, &(-n).to_string())),
    }
}

fn offset_label(lang: Lang, n: u32) -> String {
    match n {
        0 => t(lang, "nx.off.0"),
        1 => t(lang, "nx.off.1"),
        _ => t(lang, "nx.off.n").replace("{n}", &crate::fmt::num(lang, &n.to_string())),
    }
}

fn host_of(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}

fn msg_view(lang: RwSignal<Lang>, ed: Ed) -> impl IntoView {
    move || {
        ed.msg.get().map(|(k, ok)| {
            view! {
                <p class="wy-t-footnote" class:wy-muted=ok class:nx-err=!ok role="status">{t(lang.get(), &k)}</p>
            }
        })
    }
}

/// Today as `YYYY-MM-DD` (device clock).
fn today_iso() -> String {
    let d = js_sys::Date::new_0();
    format!(
        "{:04}-{:02}-{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    )
}

/// Ring circumference for r=26.
const RING: f64 = 163.36;

/// One expiry card: countdown ring, days left, status badge. Tapping opens the editor sheet.
fn expiry_card(lang: Lang, ed: Ed, key: &'static str, l: Line) -> impl IntoView {
    let (lvl, off) = match l.days_left {
        None => ("empty", RING),
        Some(n) if n < 0 => ("crit", 0.0),
        Some(n) => (
            if n <= 30 { "warn" } else { "ok" },
            RING * (1.0 - (f64::from(i32::try_from(n).unwrap_or(365)) / 365.0).min(1.0)),
        ),
    };
    let num = l.days_left.map_or_else(
        || "+".to_owned(),
        |n| crate::fmt::num(lang, &n.abs().to_string()),
    );
    let badge = t(
        lang,
        match lvl {
            "ok" => "nx.card.ok",
            "warn" => "nx.card.soon",
            "crit" => "nx.card.over",
            _ => "nx.card.unset",
        },
    );
    let sub = if l.date.is_empty() {
        t(lang, "nx.card.add")
    } else {
        crate::fmt::date(lang, &l.date)
    };
    let days = if l.days_left.is_some() {
        days_text(lang, &l)
    } else {
        String::new()
    };
    let prov = l.provider.clone();
    let aria = format!(
        "{}: {}, {}",
        t(lang, &format!("nx.status.{key}")),
        sub,
        badge
    );
    let l2 = l.clone();
    view! {
        <button type="button" class=format!("nx-card is-{lvl}") aria-label=aria aria-haspopup="dialog"
            on:click=move |_| ed.open_item(key, &l2)>
            <span class="nx-ring" aria-hidden="true">
                <svg viewBox="0 0 60 60"><circle class="nx-trk" cx="30" cy="30" r="26"></circle>
                    <circle class="nx-val" cx="30" cy="30" r="26" stroke-dasharray=RING.to_string() stroke-dashoffset=format!("{off:.2}")></circle></svg>
                <b>{num}</b>
            </span>
            <span class="nx-cardtxt">
                <span class="wy-row__title">{t(lang, &format!("nx.status.{key}"))}</span>
                <span class="wy-t-footnote wy-muted" dir="auto">{sub}</span>
                <span class="wy-t-footnote wy-muted">{days}</span>
                {(!prov.is_empty()).then(|| view! { <span class="wy-t-footnote wy-muted" dir="auto">{prov}</span> })}
            </span>
            <span class="nx-badge">{badge}</span>
        </button>
    }
}

/// Bottom sheet that edits one dated item: date, Jalali readout, presets, provider, link.
fn item_sheet(lang: RwSignal<Lang>, ed: Ed) -> impl IntoView {
    move || {
        ed.sk.get().map(|key| {
            let close = move |_| ed.sk.set(None);
            let preset = move |months: u32, from_today: bool| {
                move |_| {
                    let today = today_iso();
                    let cur = ed.sdate.get_untracked();
                    let base = if !from_today && valid_date(&cur) && days_until(&today, &cur).is_some_and(|d| d > 0) {
                        cur
                    } else {
                        today
                    };
                    if let Some(d) = add_months(&base, months) {
                        ed.sdate.set(d);
                    }
                }
            };
            view! {
                <div class="wy-scrim is-open" on:click=close></div>
                <div class="wy-sheet wy-sheet--auto is-open" role="dialog" aria-modal="true"
                    aria-label=move || t(lang.get(), &format!("nx.status.{key}"))
                    on:keydown=move |ev| if ev.key() == "Escape" { ed.sk.set(None) }>
                    <span class="wy-sheet__grab"></span>
                    <div class="wy-sheet__title wy-t-headline">{move || t(lang.get(), &format!("nx.status.{key}"))}</div>
                    <div class="nx-sheet">
                        <label class="wy-field">
                            <span class="wy-field__label">{move || t(lang.get(), "nx.card.date")}</span>
                            <input class="wy-input" type="date" dir="ltr" autofocus
                                aria-describedby="nx-jal"
                                prop:value=move || ed.sdate.get()
                                on:input=move |ev| ed.sdate.set(event_target_value(&ev)) />
                        </label>
                        <p class="wy-t-footnote wy-muted" id="nx-jal" aria-live="polite">
                            {move || { let d = ed.sdate.get(); if valid_date(&d) { crate::fmt::date(lang.get(), &d) } else { String::new() } }}
                        </p>
                        <div class="nx-presets" role="group" aria-label=move || t(lang.get(), "nx.card.quick")>
                            <button type="button" class="wy-chip" on:click=preset(1, false)>{move || t(lang.get(), "nx.card.p1m")}</button>
                            <button type="button" class="wy-chip" on:click=preset(6, false)>{move || t(lang.get(), "nx.card.p6m")}</button>
                            <button type="button" class="wy-chip" on:click=preset(12, false)>{move || t(lang.get(), "nx.card.p1y")}</button>
                            <button type="button" class="wy-chip" on:click=preset(12, true)>{move || t(lang.get(), "nx.card.renewed")}</button>
                        </div>
                        {(key == "domain").then(|| view! {
                            <button class="wy-btn wy-btn--glass wy-btn--sm" type="button"
                                prop:disabled=move || ed.busy.get() || ed.name.get().trim().is_empty()
                                on:click=move |_| ed.detect()>
                                {move || t(lang.get(), "nx.detect")}
                            </button>
                        })}
                        <label class="wy-field">
                            <span class="wy-field__label">{move || t(lang.get(), "nx.card.provider")}</span>
                            <input class="wy-input" type="text" maxlength="80" autocomplete="off"
                                prop:value=move || ed.sprov.get()
                                on:input=move |ev| ed.sprov.set(event_target_value(&ev)) />
                        </label>
                        <label class="wy-field">
                            <span class="wy-field__label">{move || t(lang.get(), "nx.card.link")}</span>
                            <input class="wy-input" type="url" dir="ltr" autocapitalize="none" autocomplete="off"
                                placeholder="https://" aria-describedby="nx-sheet-err"
                                prop:value=move || ed.slink.get()
                                on:input=move |ev| ed.slink.set(event_target_value(&ev)) />
                        </label>
                        <div id="nx-sheet-err">{msg_view(lang, ed)}</div>
                        <div class="nx-actions">
                            <button class="wy-btn wy-btn--glass" type="button" on:click=close>{move || t(lang.get(), "nx.card.cancel")}</button>
                            <button class="wy-btn wy-btn--glass" type="button"
                                on:click=move |_| { ed.sdate.set(String::new()); ed.save_item(key); }>
                                {move || t(lang.get(), "nx.card.clear")}
                            </button>
                            <button class="wy-btn wy-btn--primary" type="button"
                                prop:disabled=move || ed.busy.get() on:click=move |_| ed.save_item(key)>
                                {move || t(lang.get(), "nx.save")}
                            </button>
                        </div>
                    </div>
                </div>
            }
        })
    }
}

/// Domain / hosting / SSL / support dates and custom reminders of the active site. Hidden entirely when
/// the plugin has no settings endpoint (older plugin) or the user is not an admin.
#[component]
fn ExpiryEditor(lang: RwSignal<Lang>) -> impl IntoView {
    let ed = Ed::new();
    let active = RwSignal::new(String::new());
    load_active(active);
    ed.load();
    let save_exp = move |_| match expiry_body(
        ed.enabled.get_untracked(),
        &ed.offsets.get_untracked(),
        &ed.name.get_untracked(),
        &ed.ddate.get_untracked(),
        &ed.hdate.get_untracked(),
    ) {
        Ok(b) => ed.put(b, false),
        Err(k) => ed.msg.set(Some((k.to_owned(), false))),
    };
    let add = move |_| match add_rule(
        &ed.rules.get_untracked(),
        &ed.nr_title.get_untracked(),
        &ed.nr_date.get_untracked(),
        &ed.nr_rep.get_untracked(),
    ) {
        Ok(list) => ed.put(rules_body(&list), true),
        Err(k) => ed.msg.set(Some((k.to_owned(), false))),
    };
    view! {
        {move || ed.shown.get().then(|| view! {
            <h3 class="wy-section-title wy-site-head">{move || t(lang.get(), "nx.title")}" "<bdi>{move || host_of(&active.get())}</bdi></h3>
            <p class="wy-t-footnote wy-muted">{move || t(lang.get(), "nx.hint")}</p>

            {section(lang, "nx.status")}
            <div class="nx-cards">
                {move || ed.remote.get().map(|r| {
                    let l = lang.get();
                    view! {
                        {expiry_card(l, ed, "domain", r.domain)}
                        {expiry_card(l, ed, "hosting", r.hosting)}
                        {expiry_card(l, ed, "ssl", r.ssl)}
                        {expiry_card(l, ed, "support", r.support)}
                    }
                })}
            </div>
            {msg_view(lang, ed)}
            {item_sheet(lang, ed)}

            <div class="wy-list wy-card">
                {toggle(lang, "nx.enabled", move || ed.enabled.get(), move |v| ed.enabled.set(v))}
                <div class="nx-form">
                    <label class="wy-field">
                        <span class="wy-field__label">{move || t(lang.get(), "nx.domain")}</span>
                        <input class="wy-input" type="text" dir="ltr" autocapitalize="none" autocomplete="off"
                            placeholder="example.com"
                            prop:value=move || ed.name.get()
                            on:input=move |ev| ed.name.set(event_target_value(&ev)) />
                    </label>
                    <span class="wy-field__label">{move || t(lang.get(), "nx.offsets")}</span>
                    <div class="nx-chips">
                        {move || offset_chips(&ed.offsets.get()).into_iter().map(|n| view! {
                            <button type="button" class="wy-chip"
                                class:is-on=move || ed.offsets.get().contains(&n)
                                aria-pressed=move || ed.offsets.get().contains(&n).to_string()
                                on:click=move |_| ed.offsets.update(|o| *o = toggle_offset(o, n))>
                                {move || offset_label(lang.get(), n)}
                            </button>
                        }).collect_view()}
                    </div>
                    {msg_view(lang, ed)}
                    <button class="wy-btn wy-btn--primary wy-btn--block" type="button"
                        prop:disabled=move || ed.busy.get() on:click=save_exp>
                        {move || t(lang.get(), "nx.save")}
                    </button>
                </div>
            </div>

            {section(lang, "nx.rules")}
            <div class="wy-list wy-card">
                {move || {
                    let list = ed.rules.get();
                    if list.is_empty() {
                        view! { <p class="wy-t-footnote wy-muted nx-form">{t(lang.get(), "nx.rules_none")}</p> }.into_any()
                    } else {
                        list.into_iter().enumerate().map(|(i, r)| {
                            let sub = format!(
                                "{} · {}",
                                crate::fmt::num(lang.get(), &r.date),
                                t(lang.get(), match r.repeat.as_str() { "monthly" => "nx.rep.monthly", "yearly" => "nx.rep.yearly", _ => "nx.rep.none" }),
                            );
                            view! {
                                <div class="wy-row wy-row-flex wy-u-daae84">
                                    <span class="wy-row__body">
                                        <span class="wy-row__title" dir="auto">{r.title}</span>
                                        <span class="wy-row__sub wy-t-footnote wy-muted">{sub}</span>
                                    </span>
                                    <button class="wy-iconbtn" type="button" aria-label=move || t(lang.get(), "nx.rule_del")
                                        prop:disabled=move || ed.busy.get()
                                        on:click=move |_| {
                                            let next = remove_rule(&ed.rules.get_untracked(), i);
                                            ed.put(rules_body(&next), false);
                                        }>
                                        <Icon name="trash" class="wy-ic--sm" />
                                    </button>
                                </div>
                            }
                        }).collect_view().into_any()
                    }
                }}
                <div class="nx-form">
                    <label class="wy-field">
                        <span class="wy-field__label">{move || t(lang.get(), "nx.rule_title")}</span>
                        <input class="wy-input" type="text" maxlength="80"
                            prop:value=move || ed.nr_title.get()
                            on:input=move |ev| ed.nr_title.set(event_target_value(&ev)) />
                    </label>
                    <label class="wy-field">
                        <span class="wy-field__label">{move || t(lang.get(), "nx.rule_date")}</span>
                        <input class="wy-input" type="date" dir="ltr"
                            prop:value=move || ed.nr_date.get()
                            on:input=move |ev| ed.nr_date.set(event_target_value(&ev)) />
                    </label>
                    {choice(lang, "nxrep",
                        vec![("none", "nx.rep.none"), ("monthly", "nx.rep.monthly"), ("yearly", "nx.rep.yearly")],
                        move || ed.nr_rep.get(),
                        move |v| ed.nr_rep.set(v))}
                    <button class="wy-btn wy-btn--tinted wy-btn--block" type="button"
                        prop:disabled=move || ed.busy.get() on:click=add>
                        <Icon name="plus" class="wy-ic--sm" />{move || t(lang.get(), "nx.rule_add")}
                    </button>
                </div>
            </div>
        })}
    }
}

/// One scheduled notification as the plugin lists it.
#[derive(Clone)]
struct SchedItem {
    id: u64,
    title: String,
    when: String,
    repeat: String,
    status: String,
}

const SCHED_PATH: &str = "/wpyar/v1/scheduled";

fn sched_load(items: RwSignal<Vec<SchedItem>>, shown: RwSignal<bool>) {
    leptos::task::spawn_local(async move {
        if let Ok(v) = invoke("api_get", json!({ "path": SCHED_PATH })).await {
            if let Some(a) = v["data"]["items"].as_array() {
                let list = a
                    .iter()
                    .map(|r| SchedItem {
                        id: r["id"].as_u64().unwrap_or_default(),
                        title: r["title"].as_str().unwrap_or_default().to_owned(),
                        when: r["when"].as_str().unwrap_or_default().replace('T', " "),
                        repeat: r["repeat"].as_str().unwrap_or("none").to_owned(),
                        status: r["status"].as_str().unwrap_or_default().to_owned(),
                    })
                    .collect();
                let _ = items.try_set(list);
                let _ = shown.try_set(true);
            }
        }
    });
}

/// Timed reminders: the phone asks the site to push a message at a chosen time. Hidden when the
/// plugin has no `scheduled` endpoint (older plugin) or the user is not an admin.
#[component]
fn SchedEditor(lang: RwSignal<Lang>) -> impl IntoView {
    let items = RwSignal::new(Vec::<SchedItem>::new());
    let shown = RwSignal::new(false);
    let title = RwSignal::new(String::new());
    let body = RwSignal::new(String::new());
    let when = RwSignal::new(String::new());
    let rep = RwSignal::new("none".to_owned());
    let busy = RwSignal::new(false);
    let msg = RwSignal::new(None::<(String, bool)>);
    if !demo_requested() {
        sched_load(items, shown);
    }
    let add = move |_| {
        let t = title.get_untracked().trim().to_owned();
        let w = when.get_untracked();
        if t.is_empty() || w.len() < 16 {
            msg.set(Some(("nx.sched.invalid".to_owned(), false)));
            return;
        }
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        msg.set(None);
        let args = json!({
            "method": "POST",
            "path": SCHED_PATH,
            "body": {
                "title": t,
                "message": body.get_untracked(),
                "when": w,
                "repeat": rep.get_untracked(),
            }
        });
        leptos::task::spawn_local(async move {
            match invoke("api_send", args).await {
                Ok(_) => {
                    let _ = title.try_set(String::new());
                    let _ = body.try_set(String::new());
                    let _ = when.try_set(String::new());
                    let _ = rep.try_set("none".to_owned());
                    let _ = msg.try_set(Some(("nx.sched.added".to_owned(), true)));
                    sched_load(items, shown);
                }
                Err(k) => {
                    let _ = msg.try_set(Some((k, false)));
                }
            }
            let _ = busy.try_set(false);
        });
    };
    let cancel = move |id: u64| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        let args = json!({ "method": "DELETE", "path": format!("{SCHED_PATH}/{id}") });
        leptos::task::spawn_local(async move {
            let _ = invoke("api_send", args).await;
            sched_load(items, shown);
            let _ = busy.try_set(false);
        });
    };
    view! {
        {move || shown.get().then(|| view! {
            {section(lang, "nx.sched.title")}
            <p class="wy-t-footnote wy-muted">{move || t(lang.get(), "nx.sched.hint")}</p>
            <div class="wy-list wy-card">
                {move || {
                    let list = items.get();
                    if list.is_empty() {
                        view! { <p class="wy-t-footnote wy-muted nx-form">{t(lang.get(), "nx.sched.none")}</p> }.into_any()
                    } else {
                        list.into_iter().map(|r| {
                            let st = match r.status.as_str() {
                                "sent" => "nx.sched.st.sent",
                                "failed" => "nx.sched.st.failed",
                                "cancelled" => "nx.sched.st.cancelled",
                                _ => "nx.sched.st.scheduled",
                            };
                            let rp = match r.repeat.as_str() {
                                "daily" => "nx.rep.daily",
                                "weekly" => "nx.rep.weekly",
                                "monthly" => "nx.rep.monthly",
                                _ => "nx.rep.none",
                            };
                            let live = r.status == "scheduled";
                            let id = r.id;
                            let sub = format!(
                                "{} · {} · {}",
                                crate::fmt::num(lang.get(), &r.when),
                                t(lang.get(), rp),
                                t(lang.get(), st),
                            );
                            view! {
                                <div class="wy-row wy-row-flex wy-u-daae84">
                                    <span class="wy-row__body">
                                        <span class="wy-row__title" dir="auto">{r.title}</span>
                                        <span class="wy-row__sub wy-t-footnote wy-muted">{sub}</span>
                                    </span>
                                    {live.then(|| view! {
                                        <button class="wy-iconbtn" type="button" aria-label=move || t(lang.get(), "nx.sched.cancel")
                                            prop:disabled=move || busy.get()
                                            on:click=move |_| cancel(id)>
                                            <Icon name="trash" class="wy-ic--sm" />
                                        </button>
                                    })}
                                </div>
                            }
                        }).collect_view().into_any()
                    }
                }}
                <div class="nx-form">
                    <label class="wy-field">
                        <span class="wy-field__label">{move || t(lang.get(), "nx.sched.f_title")}</span>
                        <input class="wy-input" type="text" maxlength="120"
                            prop:value=move || title.get()
                            on:input=move |ev| title.set(event_target_value(&ev)) />
                    </label>
                    <label class="wy-field">
                        <span class="wy-field__label">{move || t(lang.get(), "nx.sched.f_msg")}</span>
                        <input class="wy-input" type="text" maxlength="400"
                            prop:value=move || body.get()
                            on:input=move |ev| body.set(event_target_value(&ev)) />
                    </label>
                    <label class="wy-field">
                        <span class="wy-field__label">{move || t(lang.get(), "nx.sched.f_when")}</span>
                        <input class="wy-input" type="datetime-local" dir="ltr"
                            prop:value=move || when.get()
                            on:input=move |ev| when.set(event_target_value(&ev)) />
                    </label>
                    {choice(lang, "nxsched",
                        vec![("none", "nx.rep.none"), ("daily", "nx.rep.daily"), ("weekly", "nx.rep.weekly"), ("monthly", "nx.rep.monthly")],
                        move || rep.get(),
                        move |v| rep.set(v))}
                    {move || msg.get().map(|(k, ok)| view! {
                        <p class="wy-t-footnote" class:wy-muted=ok class:nx-err=!ok role="status">{t(lang.get(), &k)}</p>
                    })}
                    <button class="wy-btn wy-btn--tinted wy-btn--block" type="button"
                        prop:disabled=move || busy.get() on:click=add>
                        <Icon name="plus" class="wy-ic--sm" />{move || t(lang.get(), "nx.sched.add")}
                    </button>
                </div>
            </div>
        })}
    }
}

/// Optional step after pairing: allow notifications, pick types, enter expiry dates. Skippable.
#[component]
pub fn NotifySetup(lang: RwSignal<Lang>, done: Callback<()>) -> impl IntoView {
    let p = RwSignal::new(NotifyPrefs::default());
    let active = RwSignal::new(String::new());
    let phone = RwSignal::new(Phone::default());
    let ed = Ed::new();
    let busy = RwSignal::new(false);
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    load(p);
    load_active(active);
    ed.load();
    leptos::task::spawn_local(async move {
        let ph = phone_status().await;
        let _ = phone.try_set(ph);
    });
    let skip = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            mark_offered().await;
            done.run(());
        });
    };
    let turn_on = move |_| {
        if busy.get_untracked() {
            return;
        }
        // Validate the optional dates before anything is sent.
        let has_dates = ed.shown.get_untracked()
            && (!ed.name.get_untracked().trim().is_empty()
                || !ed.ddate.get_untracked().trim().is_empty()
                || !ed.hdate.get_untracked().trim().is_empty());
        let body = if has_dates {
            match expiry_body(
                true,
                &ed.offsets.get_untracked(),
                &ed.name.get_untracked(),
                &ed.ddate.get_untracked(),
                &ed.hdate.get_untracked(),
            ) {
                Ok(b) => Some(b),
                Err(k) => {
                    err.set(Some(k.to_owned()));
                    return;
                }
            }
        } else {
            None
        };
        err.set(None);
        busy.set(true);
        let mut prefs = p.get_untracked();
        let l = lang.get_untracked();
        leptos::task::spawn_local(async move {
            let ph = ask_permission().await;
            prefs.enabled = ph.granted;
            let _ = invoke(
                "secret_set",
                json!({ "key": notify::KEY, "value": prefs.to_json() }),
            )
            .await;
            sync(l).await;
            if let Some(b) = body {
                let _ = invoke(
                    "api_send",
                    json!({ "method": "PUT", "path": nxs::PATH, "body": b }),
                )
                .await;
            }
            mark_offered().await;
            done.run(());
        });
    };
    view! {
        <section class="wy-card wy-onb" aria-live="polite">
            <style>{CSS}</style>
            <div class="wy-authhead"><crate::brand::BrandLockup class="wy-authhead__lockup" /></div>
            <h1 class="wy-t-title3">{move || t(lang.get(), "nob.title")}</h1>
            <p class="wy-t-body">{move || t(lang.get(), "nob.sub")}</p>
            {move || {
                let ph = phone.get();
                (ph.granted || ph.denied).then(|| view! {
                    <p class="wy-t-footnote wy-muted" role="status">
                        {t(lang.get(), if ph.granted { "nob.allowed" } else { "nob.denied" })}
                    </p>
                })
            }}
            {section(lang, "nob.types")}
            <div class="nx-chips">
                {notify::TYPES.iter().map(|kind| {
                    let kind: &'static str = kind;
                    let on = move || p.get().allows(&active.get(), kind);
                    view! {
                        <button type="button" class="wy-chip" class:is-on=on aria-pressed=move || on().to_string()
                            on:click=move |_| {
                                let site = active.get_untracked();
                                if !site.is_empty() {
                                    let now = !p.get_untracked().allows(&site, kind);
                                    p.update(|x| x.set_type(&site, kind, now));
                                }
                            }>
                            {move || t(lang.get(), type_label(kind))}
                        </button>
                    }
                }).collect_view()}
            </div>
            {move || ed.shown.get().then(|| view! {
                {section(lang, "nob.dates")}
                <div class="nx-form">
                    <label class="wy-field">
                        <span class="wy-field__label">{t(lang.get(), "nx.domain")}</span>
                        <input class="wy-input" type="text" dir="ltr" autocapitalize="none" placeholder="example.com"
                            prop:value=move || ed.name.get()
                            on:input=move |ev| ed.name.set(event_target_value(&ev)) />
                    </label>
                    <label class="wy-field">
                        <span class="wy-field__label">{t(lang.get(), "nx.domain_date")}</span>
                        <input class="wy-input" type="date" dir="ltr"
                            prop:value=move || ed.ddate.get()
                            on:input=move |ev| ed.ddate.set(event_target_value(&ev)) />
                    </label>
                    <label class="wy-field">
                        <span class="wy-field__label">{t(lang.get(), "nx.hosting_date")}</span>
                        <input class="wy-input" type="date" dir="ltr"
                            prop:value=move || ed.hdate.get()
                            on:input=move |ev| ed.hdate.set(event_target_value(&ev)) />
                    </label>
                </div>
            })}
            {move || err.get().map(|k| view! { <p class="wy-t-footnote nx-err" role="alert">{t(lang.get(), &k)}</p> })}
            <button class="wy-btn wy-btn--primary wy-btn--block" type="button" prop:disabled=move || busy.get() on:click=turn_on>
                {move || t(lang.get(), "nob.on")}
            </button>
            <button class="wy-btn wy-btn--glass wy-btn--block" type="button" prop:disabled=move || busy.get() on:click=skip>
                {move || t(lang.get(), "nob.skip")}
            </button>
        </section>
    }
}
