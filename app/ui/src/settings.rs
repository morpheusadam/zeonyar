//! Settings screen (More > Settings): iOS-style groups, saved as one JSON in the secret store.
//! Applying = `<html>` attributes + inline custom properties, so every screen follows at once.
use crate::icons::Icon;
use crate::ipc::invoke;
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen::JsCast;
use wpyar_core::i18n::{t, Lang};
use wpyar_core::settings::{self, Settings, ThemeMode, ACCENTS, START_TABS};

thread_local! {
    /// Last applied settings, so a change of the phone's light/dark setting can re-apply "system".
    static CURRENT: std::cell::RefCell<Settings> = std::cell::RefCell::new(Settings::default());
    static WATCHING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn root_el() -> Option<web_sys::Element> {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
}

/// Does the phone currently ask for a light theme?
fn system_light() -> bool {
    web_sys::window()
        .and_then(|w| {
            w.match_media("(prefers-color-scheme: light)")
                .ok()
                .flatten()
        })
        .is_some_and(|m| m.matches())
}

/// Follow the phone's light/dark switch while the theme is "system" (registered once).
fn watch_system() {
    if WATCHING.with(|w| w.replace(true)) {
        return;
    }
    let Some(m) = web_sys::window().and_then(|w| {
        w.match_media("(prefers-color-scheme: light)")
            .ok()
            .flatten()
    }) else {
        return;
    };
    let cb = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(|| {
        let s = CURRENT.with(|c| c.borrow().clone());
        if s.theme == ThemeMode::Auto {
            apply(&s);
        }
    });
    m.set_onchange(Some(cb.as_ref().unchecked_ref()));
    cb.forget();
}

/// The settings last applied to the app (defaults before the first load).
pub fn current() -> Settings {
    CURRENT.with(|c| c.borrow().clone())
}

/// Push `s` onto the document: theme, density, motion, transparency, accent, text size, blur.
pub fn apply(s: &Settings) {
    apply_with(s, true);
}

/// `with_theme = false` keeps a `data-theme` that a `#theme=` preview already set.
fn apply_with(s: &Settings, with_theme: bool) {
    let Some(root) = root_el() else { return };
    CURRENT.with(|c| *c.borrow_mut() = s.clone());
    watch_system();
    if with_theme {
        let _ = root.set_attribute("data-theme", s.theme.resolve(system_light()));
    }
    if s.density == "compact" {
        let _ = root.set_attribute("data-density", "compact");
    } else {
        let _ = root.remove_attribute("data-density");
    }
    for (attr, on) in [
        ("data-motion", s.reduce_motion),
        ("data-transparency", s.reduce_transparency),
    ] {
        if on {
            let _ = root.set_attribute(attr, "reduce");
        } else {
            let _ = root.remove_attribute(attr);
        }
    }
    let mut style = format!("font-size:{};", s.root_font_size());
    if let Some(hex) = s.accent_hex() {
        style.push_str(&settings::accent_vars(hex));
    }
    if s.glass > 0 && !s.reduce_transparency {
        style.push_str(&format!("--wy-blur:{}px;", s.blur_px()));
    }
    let _ = root.set_attribute("style", &style);
}

/// Load saved settings at start-up and apply them; a saved language wins over the default.
/// With nothing saved the defaults still apply (so "system" follows the phone) but never
/// override a preview theme from the URL.
pub fn boot(lang: RwSignal<Lang>) {
    leptos::task::spawn_local(async move {
        let Ok(v) = invoke("secret_get", json!({ "key": settings::KEY })).await else {
            return;
        };
        let Some(text) = v.as_str() else {
            let pinned = root_el().is_some_and(|r| r.has_attribute("data-theme"));
            apply_with(&Settings::default(), !pinned);
            return;
        };
        let s = Settings::from_json(text);
        apply(&s);
        lang.set(if s.lang == "en" { Lang::En } else { Lang::Fa });
    });
}

/// Tab to open on (0..=4) for the saved settings.
pub async fn start_tab() -> usize {
    match invoke("secret_get", json!({ "key": settings::KEY })).await {
        Ok(v) => v
            .as_str()
            .map_or(0, |t| usize::from(Settings::from_json(t).start_tab)),
        Err(_) => 0,
    }
}

/// Best-effort copy to the clipboard (no web-sys feature needed); `true` when the call went out.
fn copy_text(text: &str) -> bool {
    let Some(w) = web_sys::window() else {
        return false;
    };
    let nav = js_sys::Reflect::get(&w, &"navigator".into()).unwrap_or_default();
    let clip = js_sys::Reflect::get(&nav, &"clipboard".into()).unwrap_or_default();
    let Ok(f) = js_sys::Reflect::get(&clip, &"writeText".into()) else {
        return false;
    };
    f.dyn_ref::<js_sys::Function>()
        .is_some_and(|f| f.call1(&clip, &text.into()).is_ok())
}

fn save(s: &Settings) {
    let value = s.to_json();
    leptos::task::spawn_local(async move {
        let _ = invoke(
            "secret_set",
            json!({ "key": settings::KEY, "value": value }),
        )
        .await;
    });
}

/// 8 random bytes as hex (OS CSPRNG through `crypto.getRandomValues`).
fn random_salt() -> String {
    let bytes = js_sys::Uint8Array::new_with_length(8);
    if let Some(c) = web_sys::window().and_then(|w| w.crypto().ok()) {
        let _ = c.get_random_values_with_array_buffer_view(&bytes);
    }
    bytes.to_vec().iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn section(lang: RwSignal<Lang>, key: &'static str) -> impl IntoView {
    view! { <h3 class="wy-section-title">{move || t(lang.get(), key)}</h3> }
}

pub(crate) fn toggle(
    lang: RwSignal<Lang>,
    key: &'static str,
    get: impl Fn() -> bool + Copy + Send + Sync + 'static,
    set: impl Fn(bool) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <label class="wy-row wy-row-flex wy-u-daae84">
            <span class="wy-row__title">{move || t(lang.get(), key)}</span>
            <input class="wy-switch" type="checkbox" role="switch" prop:checked=get
                on:change=move |ev| set(event_target_checked(&ev)) />
        </label>
    }
}

pub(crate) fn choice(
    lang: RwSignal<Lang>,
    name: &'static str,
    items: Vec<(&'static str, &'static str)>,
    get: impl Fn() -> String + Copy + Send + Sync + 'static,
    set: impl Fn(String) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <div class="wy-row" role="radiogroup">
            <div class="wy-seg">
                {items.into_iter().map(|(val, label)| view! {
                    <label class="wy-seg__item">
                        <input type="radio" name=name prop:checked=move || get() == val
                            on:change=move |_| set(val.to_owned()) />
                        <span>{move || t(lang.get(), label)}</span>
                    </label>
                }).collect_view()}
            </div>
        </div>
    }
}

fn slider(
    lang: RwSignal<Lang>,
    key: &'static str,
    (min, max, step): (u32, u32, u32),
    get: impl Fn() -> u32 + Copy + Send + Sync + 'static,
    set: impl Fn(u32) + Copy + Send + Sync + 'static,
    suffix: &'static str,
) -> impl IntoView {
    view! {
        <div class="wy-row wy-u-55f760">
            <span class="wy-row-flex wy-u-daae84">
                <span class="wy-row__title">{move || t(lang.get(), key)}</span>
                <span class="wy-muted" dir="ltr">{move || format!("{}{suffix}", get())}</span>
            </span>
            <input type="range" min=min max=max step=step prop:value=move || get().to_string()
                aria-label=move || t(lang.get(), key)
                on:input=move |ev| set(event_target_value(&ev).parse().unwrap_or(min)) />
        </div>
    }
}

/// PIN setup / removal row.
#[component]
fn PinRow(lang: RwSignal<Lang>, st: RwSignal<Settings>, commit: Callback<()>) -> impl IntoView {
    let pin = RwSignal::new(String::new());
    let msg: RwSignal<Option<&'static str>> = RwSignal::new(None);
    let set_pin = move |_| {
        let p = pin.get();
        let Some(rec) = settings::pin_record(&p, &random_salt()) else {
            msg.set(Some("set.pin_bad"));
            return;
        };
        pin.set(String::new());
        leptos::task::spawn_local(async move {
            let ok = invoke(
                "secret_set",
                json!({ "key": settings::PIN_KEY, "value": rec }),
            )
            .await
            .is_ok();
            if ok {
                st.update(|s| s.lock_enabled = true);
                commit.run(());
            }
            msg.set(Some(if ok { "set.pin_saved" } else { "err.unknown" }));
        });
    };
    let remove = move |_| {
        leptos::task::spawn_local(async move {
            let _ = invoke("secret_remove", json!({ "key": settings::PIN_KEY })).await;
            st.update(|s| {
                s.lock_enabled = false;
                s.biometric = false;
            });
            commit.run(());
            msg.set(None);
        });
    };
    view! {
        <div class="wy-row wy-u-55f760">
            <span class="wy-row__title">{move || t(lang.get(), "set.pin")}</span>
            <div class="wy-field__box">
                <input type="password" inputmode="numeric" maxlength="8" autocomplete="off"
                    aria-label=move || t(lang.get(), "set.pin")
                    prop:value=move || pin.get()
                    on:input=move |ev| pin.set(event_target_value(&ev)) />
            </div>
            <div class="wy-row-flex">
                <button class="wy-btn wy-btn--primary" on:click=set_pin>
                    {move || t(lang.get(), "set.pin_set")}
                </button>
                {move || st.get().lock_enabled.then(|| view! {
                    <button class="wy-btn wy-btn--plain" on:click=remove>
                        {move || t(lang.get(), "set.pin_remove")}
                    </button>
                })}
            </div>
            {move || msg.get().map(|k| view! { <p class="wy-t-footnote wy-muted" role="status">{t(lang.get(), k)}</p> })}
        </div>
    }
}

/// Fingerprint / face unlock switch: shown only with a PIN set and a device that can do it;
/// turning it on needs one successful scan first, so a broken setup never locks anyone out.
#[component]
fn BiometricRow(
    lang: RwSignal<Lang>,
    st: RwSignal<Settings>,
    commit: Callback<()>,
) -> impl IntoView {
    let device = RwSignal::new(
        web_sys::window()
            .and_then(|w| w.location().hash().ok())
            .is_some_and(|h| h.contains("bio=1")),
    );
    leptos::task::spawn_local(async move {
        let ok = invoke("biometric_status", json!({}))
            .await
            .is_ok_and(|v| v.as_bool() == Some(true));
        if ok {
            device.set(true);
        }
    });
    let msg: RwSignal<Option<&'static str>> = RwSignal::new(None);
    let change = move |on: bool| {
        msg.set(None);
        if !on {
            st.update(|s| s.biometric = false);
            commit.run(());
            return;
        }
        leptos::task::spawn_local(async move {
            let l = lang.get_untracked();
            let ok = invoke(
                "biometric_auth",
                json!({ "title": t(l, "lock.biometric_reason"), "cancel": t(l, "lock.biometric_cancel") }),
            )
            .await
            .is_ok_and(|v| v.as_bool() == Some(true));
            st.update(|s| s.biometric = ok);
            if ok {
                commit.run(());
            } else {
                msg.set(Some("set.biometric_fail"));
            }
        });
    };
    view! {
        {move || (device.get() && st.get().lock_enabled).then(|| view! {
            <div class="wy-row wy-u-e50e48">
                {toggle(lang, "set.biometric", move || st.get().biometric, change)}
                <p class="wy-t-footnote wy-muted">{move || t(lang.get(), "set.biometric_hint")}</p>
                {move || msg.get().map(|k| view! { <p class="wy-t-footnote wy-error" role="alert">{t(lang.get(), k)}</p> })}
            </div>
        })}
    }
}

async fn secret(key: &str) -> Option<String> {
    invoke("secret_get", json!({ "key": key }))
        .await
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
}

/// Export / import of the personalisation (settings + Home layout + notification rules) as JSON.
#[component]
fn BackupRows(lang: RwSignal<Lang>, st: RwSignal<Settings>, commit: Callback<()>) -> impl IntoView {
    let out = RwSignal::new(String::new());
    let inp = RwSignal::new(String::new());
    let msg: RwSignal<Option<&'static str>> = RwSignal::new(None);
    let bad = RwSignal::new(false);
    let export = move |_| {
        leptos::task::spawn_local(async move {
            let layout = secret(crate::dashboard::LAYOUT_KEY).await;
            let notify = secret(wpyar_core::notify::KEY).await;
            let text =
                settings::export_bundle(&st.get_untracked(), layout.as_deref(), notify.as_deref());
            bad.set(false);
            msg.set(copy_text(&text).then_some("set.copied"));
            out.set(text);
        });
    };
    let import = move |_| {
        let text = inp.get_untracked();
        match settings::import_bundle(&text, &st.get_untracked()) {
            Err(k) => {
                bad.set(true);
                msg.set(Some(k));
            }
            Ok(b) => {
                st.set(b.settings);
                commit.run(());
                leptos::task::spawn_local(async move {
                    if let Some(l) = b.layout {
                        let v = wpyar_core::dashboard::Layout::from_json(&l).to_json();
                        let _ = invoke(
                            "secret_set",
                            json!({ "key": crate::dashboard::LAYOUT_KEY, "value": v }),
                        )
                        .await;
                    }
                    if let Some(n) = b.notify {
                        let v = wpyar_core::notify::NotifyPrefs::from_json(&n).to_json();
                        let _ = invoke(
                            "secret_set",
                            json!({ "key": wpyar_core::notify::KEY, "value": v }),
                        )
                        .await;
                    }
                });
                inp.set(String::new());
                bad.set(false);
                msg.set(Some("set.import_ok"));
            }
        }
    };
    view! {
        <div class="wy-row wy-u-55f760">
            <button class="wy-btn wy-btn--plain" on:click=export>
                {move || t(lang.get(), "set.export")}
            </button>
            {move || (!out.get().is_empty()).then(|| view! {
                <p class="wy-t-footnote wy-muted">{t(lang.get(), "set.export_hint")}</p>
                <textarea class="wy-field__box" rows="6" readonly dir="ltr"
                    aria-label=move || t(lang.get(), "set.export")
                    prop:value=move || out.get()></textarea>
            })}
        </div>
        <div class="wy-row wy-u-55f760">
            <span class="wy-row__title">{move || t(lang.get(), "set.import")}</span>
            <textarea class="wy-field__box" rows="4" dir="ltr"
                placeholder=move || t(lang.get(), "set.import_ph")
                aria-label=move || t(lang.get(), "set.import")
                prop:value=move || inp.get()
                on:input=move |ev| inp.set(event_target_value(&ev))></textarea>
            <button class="wy-btn wy-btn--primary" on:click=import>
                {move || t(lang.get(), "set.import_do")}
            </button>
        </div>
        {move || msg.get().map(|k| view! {
            <p class=if bad.get() { "wy-t-footnote wy-error" } else { "wy-t-footnote wy-muted" } role="status">
                {t(lang.get(), k)}
            </p>
        })}
    }
}

#[component]
fn SupportRows(lang: RwSignal<Lang>) -> impl IntoView {
    let msg = RwSignal::new(String::new());
    let contact = move |_| {
        leptos::task::spawn_local(async move {
            let cfg = invoke("secret_get", json!({ "key": "cfg.contact_email" })).await;
            let cfg = cfg
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            let url = wpyar_core::diag::mailto(&cfg, env!("CARGO_PKG_VERSION"));
            if let Some(w) = web_sys::window() {
                let _ = w.open_with_url_and_target(&url, "_blank");
            }
        });
    };
    let export = move |_| {
        leptos::task::spawn_local(async move {
            let l = lang.get_untracked();
            match invoke("export_logs", json!({})).await {
                Ok(v) => msg.set(format!(
                    "{} {}",
                    t(l, "set.logs_saved"),
                    v["path"].as_str().unwrap_or_default()
                )),
                Err(k) => msg.set(t(l, &k)),
            }
        });
    };
    view! {
        <button class="wy-row wy-btn--plain" on:click=contact>
            <span class="wy-row__title">{move || t(lang.get(), "set.contact")}</span>
        </button>
        <button class="wy-row wy-btn--plain" on:click=export>
            <span class="wy-row__title">{move || t(lang.get(), "set.export_logs")}</span>
        </button>
        {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-t-footnote wy-muted" role="status" dir="auto">{m}</p> }) }}
    }
}

/// More > Settings.
#[component]
pub fn SettingsScreen(
    lang: RwSignal<Lang>,
    back: Callback<()>,
    notify: Callback<()>,
) -> impl IntoView {
    let st = RwSignal::new(Settings::default());
    leptos::task::spawn_local(async move {
        if let Ok(v) = invoke("secret_get", json!({ "key": settings::KEY })).await {
            if let Some(text) = v.as_str() {
                st.set(Settings::from_json(text));
            }
        }
    });
    // `commit` = apply + persist the current value after any change.
    let commit = Callback::new(move |()| {
        let s = st.get_untracked();
        apply(&s);
        save(&s);
    });
    let edit = move |f: &dyn Fn(&mut Settings)| {
        st.update(|s| f(s));
        commit.run(());
    };
    let set_lang = move |v: String| {
        edit(&|s| s.lang.clone_from(&v));
        lang.set(if v == "en" { Lang::En } else { Lang::Fa });
    };
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, back, "more.settings")}

            {section(lang, "set.appearance")}
            <div class="wy-list wy-card">
                {choice(lang, "theme", vec![("auto", "set.theme.auto"), ("light", "set.theme.light"), ("dark", "set.theme.dark")],
                    move || st.get().theme.key().to_owned(),
                    move |v| edit(&|s| s.theme = ThemeMode::from_key(&v)))}
                <div class="wy-row" style="flex-wrap:wrap;row-gap:8px" role="radiogroup" aria-label=move || t(lang.get(), "set.accent")>
                    <span class="wy-row__title" style="flex:1 1 100%">{move || t(lang.get(), "set.accent")}</span>
                    <span class="wy-row-flex wy-u-3a04d6">
                        {ACCENTS.iter().map(|(name, hex)| {
                            let name: &'static str = name;
                            let color: &'static str = hex;
                            view! {
                                <label class="wy-u-c6cf84">
                                    <input class="wy-u-ba5352" type="radio" name="accent" aria-label=name

                                        prop:checked=move || st.get().accent == name
                                        on:change=move |_| edit(&|s| s.accent = name.to_owned()) />
                                    <span style=format!("inline-size:28px;block-size:28px;border-radius:50%;background:{color};outline-offset:3px")
                                        style:outline=move || if st.get().accent == name { "3px solid var(--wy-focus)" } else { "none" }></span>
                                </label>
                            }
                        }).collect_view()}
                    </span>
                </div>
                <p class="wy-t-footnote wy-muted">{move || t(lang.get(), "set.density")}</p>
                {choice(lang, "density", vec![("comfortable", "set.density.comfortable"), ("compact", "set.density.compact")],
                    move || st.get().density,
                    move |v| edit(&|s| s.density.clone_from(&v)))}
                <p class="wy-t-footnote wy-muted">{move || t(lang.get(), "set.start_tab")}</p>
                {choice(lang, "starttab",
                    vec![("0", "tab.dashboard"), ("1", "tab.posts"), ("2", "tab.products"), ("3", "tab.orders")],
                    move || st.get().start_tab.to_string(),
                    move |v| edit(&|s| s.start_tab = v.parse().unwrap_or(0).min(START_TABS.len() as u8 - 1)))}
                {slider(lang, "set.glass", (0, 100, 10), move || u32::from(st.get().glass),
                    move |v| edit(&|s| s.glass = v as u8), "%")}
                {toggle(lang, "set.reduce_transparency", move || st.get().reduce_transparency,
                    move |v| edit(&|s| s.reduce_transparency = v))}
            </div>

            {section(lang, "set.accessibility")}
            <div class="wy-list wy-card">
                {slider(lang, "set.text_size", (100, 200, 10), move || u32::from(st.get().text_scale),
                    move |v| edit(&|s| s.text_scale = v as u16), "%")}
                {toggle(lang, "set.reduce_motion", move || st.get().reduce_motion,
                    move |v| edit(&|s| s.reduce_motion = v))}
                {toggle(lang, "set.haptics", move || st.get().haptics,
                    move |v| edit(&|s| s.haptics = v))}
                {choice(lang, "mode", vec![("simple", "set.mode.simple"), ("pro", "set.mode.pro")],
                    move || (if st.get().pro_mode { "pro" } else { "simple" }).to_owned(),
                    move |v| edit(&|s| s.pro_mode = v == "pro"))}
            </div>

            {section(lang, "more.notifs")}
            <div class="wy-list wy-card">
                <div class="wy-row" role="button" tabindex="0" on:click=move |_| notify.run(())>
                    <span class="wy-row__icon"><Icon name="bell" class="wy-ic--sm" /></span>
                    <span class="wy-row__body"><span class="wy-row__title">{move || t(lang.get(), "nset.open")}</span></span>
                    <span class="wy-row__trail"><Icon name="chev" class="wy-ic--sm" /></span>
                </div>
            </div>

            {section(lang, "set.language")}
            <div class="wy-list wy-card">
                {choice(lang, "lang", vec![("fa", "set.lang.fa"), ("en", "set.lang.en")],
                    move || st.get().lang, set_lang)}
                {toggle(lang, "set.jalali", move || st.get().jalali, move |v| edit(&|s| s.jalali = v))}
                {toggle(lang, "set.fa_digits", move || st.get().persian_digits,
                    move |v| edit(&|s| s.persian_digits = v))}
            </div>

            {section(lang, "set.content")}
            <div class="wy-list wy-card">
                {choice(lang, "poststatus", vec![("draft", "set.status.draft"), ("publish", "set.status.publish")],
                    move || st.get().default_status,
                    move |v| edit(&|s| s.default_status.clone_from(&v)))}
                {slider(lang, "set.image_quality", (40, 100, 5), move || u32::from(st.get().image_quality),
                    move |v| edit(&|s| s.image_quality = v as u8), "%")}
                {toggle(lang, "set.autosave", move || st.get().autosave, move |v| edit(&|s| s.autosave = v))}
                {toggle(lang, "set.data_saver", move || st.get().data_saver, move |v| edit(&|s| s.data_saver = v))}
            </div>

            {section(lang, "set.security")}
            <div class="wy-list wy-card">
                <PinRow lang=lang st=st commit=commit />
                <BiometricRow lang=lang st=st commit=commit />
                {toggle(lang, "set.hide_switcher", move || st.get().hide_in_switcher,
                    move |v| edit(&|s| s.hide_in_switcher = v))}
            </div>

            {section(lang, "set.backup")}
            <div class="wy-list wy-card">
                <BackupRows lang=lang st=st commit=commit />
            </div>

            {section(lang, "set.about")}
            <div class="wy-list wy-card">
                <crate::about::AboutBody />
                <SupportRows lang=lang />
            </div>
        </section>
    }
}
