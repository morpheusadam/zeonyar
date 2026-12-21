//! App shell: onboarding, login (QR / direct), pairing-code screen, tab shell.
//! Screen state is a signal; text comes from `wpyar_core::i18n` (fa default, RTL).
use crate::components::Sheet;
use crate::icons::Icon;
use crate::ipc::invoke;
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen::JsCast;
use wpyar_core::i18n::{t, Lang};
use wpyar_core::jalali::persian_digits;

fn num(lang: Lang, s: &str) -> String {
    if lang == Lang::Fa {
        persian_digits(s)
    } else {
        s.to_owned()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Onboarding(u8),
    Login,
    Direct,
    Code,
    /// Optional "Notifications" step shown once after pairing.
    NotifySetup,
    Main(usize),
}

/// Bar order: WooCommerce sites get Home, Store, Posts, Orders, More; others Home, Posts, More.
const BAR_WOO: [usize; 4] = [0, 5, 1, 6];
const BAR_PLAIN: [usize; 3] = [0, 1, 6];

const TABS: [(&str, &str); 7] = [
    ("home", "tab.dashboard"),
    ("file", "tab.blog"),
    ("box", "tab.products"),
    ("bag", "tab.orders"),
    ("more", "tab.more"),
    ("store", "tab.store"),
    ("gear", "tab.settings"),
];

fn apply_dir(lang: Lang) {
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = root.set_attribute("dir", if lang.rtl() { "rtl" } else { "ltr" });
        let _ = root.set_attribute("lang", lang.code());
    }
}

fn preview_from_hash() -> (Screen, Lang) {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    let get = |k: &str| {
        hash.trim_start_matches('#')
            .split('&')
            .find_map(|p| p.strip_prefix(k).and_then(|v| v.strip_prefix('=')))
            .map(str::to_owned)
    };
    if let Some(th) = get("theme") {
        if let Some(root) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        {
            let _ = root.set_attribute("data-theme", &th);
        }
    }
    let lang = if get("lang").as_deref() == Some("en") {
        Lang::En
    } else {
        Lang::Fa
    };
    if let Some((s, _)) = crate::route::current() {
        return (s, lang);
    }
    let screen = match get("screen").as_deref() {
        Some("onboarding2") => Screen::Onboarding(1),
        Some("onboarding3") => Screen::Onboarding(2),
        Some("login") => Screen::Login,
        Some("direct") => Screen::Direct,
        Some("code") => Screen::Code,
        Some(m) if m.starts_with("main") => Screen::Main(m[4..].parse().unwrap_or(0)),
        _ => Screen::Onboarding(0),
    };
    (screen, lang)
}

fn field(id: &str) -> String {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|i| i.value())
        .unwrap_or_default()
}

/// After a successful pairing: hand the new site to the background worker, then offer the
/// optional notification step (plugin-paired sites only) or go home.
async fn after_connect(cmd: &str, screen: RwSignal<Screen>) {
    let lang = if web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
        .and_then(|e| e.get_attribute("lang"))
        .as_deref()
        == Some("en")
    {
        Lang::En
    } else {
        Lang::Fa
    };
    crate::notify::sync(lang).await;
    let next = if cmd != "connect_direct" && crate::notify::should_offer().await {
        Screen::NotifySetup
    } else {
        Screen::Main(0)
    };
    let _ = screen.try_set(next);
}

/// Run a connect command; on success go to the home tab, otherwise show the plain error.
fn connect(
    cmd: &'static str,
    args: serde_json::Value,
    screen: RwSignal<Screen>,
    err: RwSignal<Option<String>>,
    busy: RwSignal<bool>,
) {
    busy.set(true);
    err.set(None);
    leptos::task::spawn_local(async move {
        match invoke(cmd, args).await {
            Ok(v) if v.get("status").and_then(|s| s.as_str()) == Some("browser") => {
                let site = v.get("site").cloned().unwrap_or_default();
                let url = v.get("url").cloned().unwrap_or_default();
                match invoke("connect_browser", json!({"site": site, "url": url})).await {
                    Ok(_) => after_connect(cmd, screen).await,
                    Err(key) => err.set(Some(key)),
                }
            }
            Ok(_) => after_connect(cmd, screen).await,
            Err(key) => err.set(Some(key)),
        }
        let _ = busy.try_set(false);
    });
}

/// Labels for the scanner overlay built by `glue.js` (`qrScan`).
fn qr_labels(l: Lang) -> String {
    json!({
        "title": t(l, "qr.title").to_string(),
        "hint": t(l, "qr.hint").to_string(),
        "gallery": t(l, "qr.gallery").to_string(),
        "close": t(l, "qr.close").to_string(),
        "torch": t(l, "qr.torch").to_string(),
        "none": t(l, "err.qr_none").to_string(),
        "nocam": t(l, "qr.nocam").to_string(),
        "reading": t(l, "qr.reading").to_string(),
    })
    .to_string()
}

/// Connect with a scanned pairing text.
fn connect_text(
    text: String,
    screen: RwSignal<Screen>,
    err: RwSignal<Option<String>>,
    busy: RwSignal<bool>,
) {
    connect(
        "connect_qr",
        json!({"text": text, "deviceName": "ZeonYar phone"}),
        screen,
        err,
        busy,
    );
}

/// Our own full-screen camera scanner (getUserMedia + BarcodeDetector/jsQR, see glue.js), with a
/// gallery button inside it. Closing it shows nothing; a found code connects at once.
fn scan_qr(screen: RwSignal<Screen>, err: RwSignal<Option<String>>, busy: RwSignal<bool>, l: Lang) {
    err.set(None);
    let labels = qr_labels(l);
    leptos::task::spawn_local(async move {
        // Ask for CAMERA up front (Android dialog); if refused the overlay still offers the gallery.
        let _ = invoke("plugin:barcode-scanner|request_permissions", json!({})).await;
        let Ok(p) =
            crate::glue::call_promise("qrScan", &[wasm_bindgen::JsValue::from_str(&labels)])
        else {
            err.set(Some("err.camera_failed".to_owned()));
            return;
        };
        let text = wasm_bindgen_futures::JsFuture::from(p)
            .await
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        if !text.is_empty() {
            connect_text(text, screen, err, busy);
        }
    });
}

/// Read the pairing QR from a picture in the gallery. The picker must open inside the tap.
fn pick_qr(screen: RwSignal<Screen>, err: RwSignal<Option<String>>, busy: RwSignal<bool>) {
    err.set(None);
    let Ok(p) = crate::glue::call_promise("qrPick", &[]) else {
        err.set(Some("err.unknown".to_owned()));
        return;
    };
    leptos::task::spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(p).await {
            Ok(v) => {
                let text = v.as_string().unwrap_or_default();
                if !text.is_empty() {
                    connect_text(text, screen, err, busy);
                }
            }
            Err(e) => err.set(Some(
                e.as_string().unwrap_or_else(|| "err.qr_none".to_owned()),
            )),
        }
    });
}

/// Host name only, for the switcher chip.
fn host(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct SiteRow {
    site: String,
    name: String,
    active: bool,
    logo: String,
}

fn parse_sites(v: &serde_json::Value) -> Vec<SiteRow> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|s| SiteRow {
                    site: s["site"].as_str().unwrap_or_default().to_owned(),
                    name: s["name"].as_str().unwrap_or_default().to_owned(),
                    active: s["active"].as_bool().unwrap_or(false),
                    logo: s["logo"].as_str().unwrap_or_default().to_owned(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn load_sites(list: RwSignal<Vec<SiteRow>>) {
    leptos::task::spawn_local(async move {
        if let Ok(v) = invoke("sites", json!({})).await {
            list.set(parse_sites(&v));
        }
    });
}

/// Header chip with the active site; tap opens the list of connected sites.
/// Plain-words banners under the top bar: site unreachable (with Try again) or saved copy shown.
#[component]
fn ReachBanner(lang: RwSignal<Lang>) -> impl IntoView {
    let r = crate::ipc::reach();
    let busy = RwSignal::new(false);
    let retry = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            let _ = invoke("api_get", json!({"path": "wpyar/v1/app-config"})).await;
            busy.set(false);
        });
    };
    view! {
        {move || {
            let l = lang.get();
            if r.down.get() {
                view! {
                    <div class="wy-banner wy-banner--danger" role="alert" data-testid="reach-down">
                        <Icon name="alert" class="wy-ic--sm" />
                        <div>
                            <b>{t(l, "reach.down.title")}</b>
                            {t(l, "reach.down.text")}
                            <button class="wy-btn wy-btn--glass" prop:disabled=move || busy.get() on:click=retry>
                                {t(l, "dash.retry")}
                            </button>
                        </div>
                    </div>
                }.into_any()
            } else if r.cached.get() {
                view! {
                    <div class="wy-banner wy-banner--warning" role="status" data-testid="reach-cached">
                        <Icon name="cloud" class="wy-ic--sm" />
                        <div><b>{t(l, "reach.cached.title")}</b>{t(l, "reach.cached.text")}</div>
                    </div>
                }.into_any()
            } else {
                ().into_any()
            }
        }}
    }
}

#[component]
fn SiteSwitcher(lang: RwSignal<Lang>, screen: RwSignal<Screen>) -> impl IntoView {
    let list: RwSignal<Vec<SiteRow>> = RwSignal::new(Vec::new());
    let open = RwSignal::new(false);
    let pending: RwSignal<Option<String>> = RwSignal::new(None);
    Effect::new(move |_| {
        if !open.get() {
            pending.set(None)
        }
    });
    crate::nav::guard(move || open.get(), move || open.set(false));
    load_sites(list);
    let logo_src: RwSignal<Option<String>> = RwSignal::new(None);
    Effect::new(move |_| {
        let _ = open.get();
        if let Some(r) = list.get().into_iter().find(|r| r.active) {
            leptos::task::spawn_local(crate::logo::sync(r.site, logo_src));
        }
    });
    let active_row = move || list.get().into_iter().find(|r| r.active);
    let label = move || {
        list.get()
            .into_iter()
            .find(|r| r.active)
            .map(|r| {
                if r.name.is_empty() {
                    host(&r.site)
                } else {
                    r.name
                }
            })
            .unwrap_or_else(|| t(lang.get(), "app.name"))
    };
    view! {
        <header class="wy-topbar wy-glass-chrome">
            <button class="wy-chip" type="button" aria-haspopup="dialog" on:click=move |_| open.set(true)>
                {move || match active_row() {
                    Some(r) => {
                        let src = if r.logo.is_empty() { logo_src.get().unwrap_or_default() } else { r.logo.clone() };
                        view! { <crate::logo::SiteAvatar name=r.name site=r.site src=src /> }.into_any()
                    }
                    None => view! { <Icon name="globe" class="wy-ic--sm" /> }.into_any(),
                }}
                <span class="wy-chip__label">{label}</span>
            </button>
            <div class="wy-topbar__end">
                <button class="wy-iconbtn" type="button" aria-label=move || t(lang.get(), "dash.refresh") on:click=move |_| load_sites(list)>
                    <Icon name="refresh" />
                </button>
                <button class="wy-iconbtn" type="button" aria-label=move || t(lang.get(), "top.alerts") on:click=move |_| screen.set(Screen::Main(0))>
                    <Icon name="bell" />
                </button>
            </div>
        </header>
        {move || {
            open.get().then(|| {
                view! {
                    <div on:click=move |_| open.set(false)>
                        <Sheet title=t(lang.get(), "sites.title")>
                            <div class="wy-sitelist">{list
                                .get()
                                .into_iter()
                                .map(|r| {
                                    let url = r.site.clone();
                                    let cur = r.active.then_some("true");
                                    let text = if r.name.is_empty() { host(&r.site) } else { r.name.clone() };
                                    let del = r.site.clone();
                                    let del2 = r.site.clone();
                                    let del3 = r.site.clone();
                                    let sure = move || pending.get().as_deref() == Some(del2.as_str());
                                    let sure2 = move || pending.get().as_deref() == Some(del3.as_str());
                                    view! {
                                        <div class="wy-siterow">
                                        <button
                                            class="wy-lcard wy-row"
                                            type="button"
                                            aria-current=cur
                                            on:click=move |ev| {
                                                ev.stop_propagation();
                                                let url = url.clone();
                                                leptos::task::spawn_local(async move {
                                                    if invoke("switch_site", json!({"site": url})).await.is_ok() {
                                                        load_sites(list);
                                                        open.set(false);
                                                    }
                                                });
                                            }
                                        >
                                            <crate::logo::SiteAvatar name=r.name.clone() site=r.site.clone() src=r.logo.clone() />
                                            <span class="wy-row__body">
                                                <span class="wy-row__title">{text}</span>
                                                <span class="wy-row__sub">{host(&r.site)}</span>
                                            </span>
                                            {r.active.then(|| view! { <Icon name="check" class="wy-ic--sm" /> })}
                                        </button>
                                        <button
                                            class=move || if sure() { "wy-siterow__del is-sure" } else { "wy-siterow__del" }
                                            type="button"
                                            aria-label=move || t(lang.get(), "sites.remove")
                                            on:click=move |ev| {
                                                ev.stop_propagation();
                                                let site = del.clone();
                                                if pending.get_untracked().as_deref() != Some(site.as_str()) {
                                                    pending.set(Some(site));
                                                    return;
                                                }
                                                pending.set(None);
                                                leptos::task::spawn_local(async move {
                                                    let _ = invoke("site_remove", json!({"site": site})).await;
                                                    let remaining = invoke("session", json!({})).await.map(|v| !v.is_null()).unwrap_or(false);
                                                    if remaining { load_sites(list) } else { open.set(false); screen.set(Screen::Login) }
                                                });
                                            }
                                        >
                                            <Icon name="trash" class="wy-ic--sm" />
                                            {move || sure2().then(|| view! { <span>{t(lang.get(), "sites.remove.sure")}</span> })}
                                        </button>
                                        </div>
                                    }
                                })
                                .collect_view()}</div>
                            <button
                                class="wy-btn wy-btn--glass wy-btn--block"
                                type="button"
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    open.set(false);
                                    screen.set(Screen::Login);
                                }
                            >
                                {t(lang.get(), "sites.add")}
                            </button>
                            <button
                                class="wy-btn wy-btn--danger wy-btn--block"
                                type="button"
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    leptos::task::spawn_local(async move {
                                        let _ = invoke("disconnect", json!({})).await;
                                        let remaining = invoke("session", json!({})).await.map(|v| !v.is_null()).unwrap_or(false);
                                        open.set(false);
                                        if remaining { load_sites(list) } else { screen.set(Screen::Login) }
                                    });
                                }
                            >
                                {t(lang.get(), "sites.logout")}
                            </button>
                        </Sheet>
                    </div>
                }
            })
        }}
    }
}

#[component]
fn Input(id: &'static str, label: String, #[prop(optional)] secret: bool) -> impl IntoView {
    let ty = if secret { "password" } else { "text" };
    view! {
        <div class="wy-field">
            <label class="wy-field__label" for=id>{label}</label>
            <div class="wy-field__box"><input id=id type=ty autocomplete="off" /></div>
        </div>
    }
}

#[component]
fn Btn(label: String, #[prop(optional)] glass: bool, on: impl Fn() + 'static) -> impl IntoView {
    let c = if glass {
        "wy-btn wy-btn--glass wy-btn--block"
    } else {
        "wy-btn wy-btn--primary wy-btn--block"
    };
    view! { <button class=c type="button" on:click=move |_| on()>{label}</button> }
}

/// What the site admin allows in the app (`None` until loaded, then everything is allowed on failure).
#[derive(Clone, Copy)]
pub struct AppCfg(pub RwSignal<Option<wpyar_core::app_config::AppConfig>>);

/// The current app configuration; permissive default outside the shell or before it loads.
#[must_use]
pub fn app_cfg() -> wpyar_core::app_config::AppConfig {
    use_context::<AppCfg>()
        .and_then(|c| c.0.get())
        .unwrap_or_default()
}

/// `display:none` style value for entries the admin switched off.
#[must_use]
pub fn hide_if(off: bool) -> &'static str {
    if off {
        "display:none"
    } else {
        ""
    }
}

#[component]
pub fn Shell() -> impl IntoView {
    // `#screen=login&lang=en&theme=dark` picks the start state (used by golden screenshots).
    let (s0, l0) = preview_from_hash();
    let lang = RwSignal::new(l0);
    let screen = RwSignal::new(s0);
    let more = crate::route::MoreView(RwSignal::new(crate::route::current().map_or(0, |r| r.1)));
    provide_context(more);
    // Route <-> state: the hash mirrors the screen, and a changed hash moves the screen.
    Effect::new(move |_| {
        let s = screen.get();
        if !matches!(s, Screen::Main(4)) && more.0.get_untracked() != 0 {
            more.0.set(0);
        }
        crate::route::write(
            s,
            if matches!(s, Screen::Main(4)) {
                more.0.get()
            } else {
                0
            },
        );
    });
    crate::route::on_change(
        move |s, m| {
            if screen.get_untracked() != s {
                screen.set(s);
            }
            more.0.set(m);
        },
        move || {
            let s = screen.get_untracked();
            crate::route::write(
                s,
                if matches!(s, Screen::Main(4)) {
                    more.0.get_untracked()
                } else {
                    0
                },
            );
        },
    );
    let woo = crate::shop::Woo(RwSignal::new(crate::dashboard::demo_requested()));
    provide_context(woo);
    let cfg = AppCfg(RwSignal::new(None));
    provide_context(cfg);
    Effect::new(move |_| {
        if matches!(screen.get(), Screen::Main(_))
            && cfg.0.get_untracked().is_none()
            && !crate::dashboard::demo_requested()
        {
            leptos::task::spawn_local(async move {
                if let Ok(v) = invoke("api_get", json!({"path": "wpyar/v1/app-config"})).await {
                    if v["data"].is_object() {
                        cfg.0
                            .set(Some(wpyar_core::app_config::AppConfig::parse(&v["data"])));
                    }
                }
            });
        }
    });
    crate::live::arm_tap();
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let launch_default = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .is_none_or(|h| h.is_empty() || h == "#" || h == "#/");
    // Already connected on this phone: skip onboarding.
    leptos::task::spawn_local(async move {
        if let Ok(v) = invoke("session", json!({})).await {
            // A restored route (#/orders) already points inside the app: keep it.
            let at_home = matches!(screen.get_untracked(), Screen::Main(0));
            if !v.is_null()
                && (launch_default && at_home || !matches!(screen.get_untracked(), Screen::Main(_)))
            {
                screen.set(Screen::Main(crate::settings::start_tab().await.min(4)));
            }
            if !v.is_null() {
                crate::bgnotify::after_start(screen, lang.get_untracked()).await;
            }
        }
    });
    crate::bgnotify::start(screen);
    crate::settings::boot(lang);
    Effect::new(move |_| apply_dir(lang.get()));
    // Switching tabs must not rebuild the shell (tab bar, switcher): key the screen by its kind.
    let shape = Memo::new(move |_| match screen.get() {
        Screen::Main(_) => Screen::Main(0),
        s => s,
    });
    let menu_open = RwSignal::new(false);
    let cur_tab = move || match screen.get() {
        Screen::Main(c) => c,
        _ => 0,
    };
    // Back from any tab other than Home goes to Home; back on Home leaves the app.
    crate::nav::guard(
        move || matches!(screen.get(), Screen::Main(c) if c != 0),
        move || screen.set(Screen::Main(0)),
    );
    let tr = move |k: &'static str| t(lang.get(), k);
    let error_view = move || {
        err.get().map(|k| {
            view! { <p class="wy-t-body wy-error" role="alert">{t(lang.get(), Box::leak(k.into_boxed_str()))}</p> }
        })
    };

    view! {
        <main class="wy-app">
            <crate::lock::LockGate lang=lang />
            {move || match shape.get() {
                Screen::Onboarding(i) => {
                    let key: &'static str = ["onb.1.title", "onb.2.title", "onb.3.title"][usize::from(i.min(2))];
                    let last = i >= 2;
                    view! {
                        <section class="wy-card wy-onb" aria-live="polite">
                            <div class="wy-authhead"><crate::brand::BrandLockup class="wy-authhead__lockup" /></div>
                            <ol class="wy-steps" aria-label=format!("{}/3", i + 1)>
                                {(0u8..3).map(|n| view! { <li class="wy-step" class:is-on=move || n == i class:is-done=move || n < i>{move || num(lang.get(), &(n + 1).to_string())}</li> }).collect_view()}
                            </ol>
                            <h1 class="wy-t-title3">{tr(key)}</h1>
                            <Btn
                                label=if last { tr("onb.start") } else { tr("onb.next") }
                                on=move || {
                                    if crate::live::accept_tap() {
                                        screen.set(if last { Screen::Login } else { Screen::Onboarding(i + 1) });
                                    }
                                }
                            />
                            <Btn label=tr("onb.skip") glass=true on=move || screen.set(Screen::Login) />
                        </section>
                    }
                    .into_any()
                }
                Screen::Login => view! {
                    <section class="wy-card">
                        <div class="wy-authhead"><crate::brand::BrandLockup class="wy-authhead__lockup" /></div>
                        <h1 class="wy-t-title3">{tr("login.title")}</h1>
                        <Btn label=tr("login.scan") on=move || scan_qr(screen, err, busy, lang.get_untracked()) />
                        <Btn label=tr("login.gallery") glass=true on=move || pick_qr(screen, err, busy) />
                        {move || busy.get().then(|| view! {
                            <p class="wy-t-body wy-connecting" role="status"><span class="wy-spinner" aria-hidden="true"></span>{tr("login.connecting")}</p>
                        })}
                        {error_view}
                        <Btn label=tr("login.entercode") glass=true on=move || { err.set(None); screen.set(Screen::Code) } />
                        <Btn label=tr("login.direct") glass=true on=move || screen.set(Screen::Direct) />
                        <p class="wy-field__hint">{tr("login.noplugin")}</p>
                        <crate::plugin::PluginDownload lang=lang compact=true />
                    </section>
                }
                .into_any(),
                Screen::NotifySetup => view! {
                    <crate::notify::NotifySetup lang=lang done=Callback::new(move |()| { let _ = screen.try_set(Screen::Main(0)); }) />
                }
                .into_any(),
                Screen::Direct => view! {
                    <section class="wy-card">
                        <div class="wy-authhead"><crate::brand::BrandLockup class="wy-authhead__lockup" /></div>
                        <h1 class="wy-t-title3">{tr("login.direct")}</h1>
                        <Input id="site" label=tr("login.site") />
                        <Input id="page" label=tr("login.page") />
                        <Input id="user" label=tr("login.user") />
                        <Input id="pass" label=tr("login.pass") secret=true />
                        {error_view}
                        <Btn
                            label=tr("login.connect")
                            on=move || {
                                if !busy.get_untracked() {
                                    connect(
                                        "connect_direct",
                                        json!({"site": field("site"), "loginPath": field("page"), "username": field("user"), "password": field("pass"), "deviceName": "ZeonYar phone"}),
                                        screen,
                                        err,
                                        busy,
                                    );
                                }
                            }
                        />
                        <Btn label=tr("login.back") glass=true on=move || { err.set(None); screen.set(Screen::Login) } />
                    </section>
                }
                .into_any(),
                Screen::Code => view! {
                    <section class="wy-card">
                        <div class="wy-authhead"><crate::brand::BrandLockup class="wy-authhead__lockup" /></div>
                        <h1 class="wy-t-title3">{tr("code.title")}</h1>
                        <p class="wy-t-body">{tr("code.hint")}</p>
                        <Input id="site" label=tr("login.site") />
                        <Input id="code" label=tr("code.title") />
                        {error_view}
                        <Btn
                            label=tr("code.submit")
                            on=move || {
                                if !busy.get_untracked() {
                                    connect(
                                        "connect_code",
                                        json!({"site": field("site"), "code": field("code"), "deviceName": "ZeonYar phone"}),
                                        screen,
                                        err,
                                        busy,
                                    );
                                }
                            }
                        />
                        <Btn label=tr("login.back") glass=true on=move || { err.set(None); screen.set(Screen::Login) } />
                    </section>
                }
                .into_any(),
                Screen::Main(_) => view! {
                    // ONE scroller (`.wy-scroll`); the tab bar sits below it in normal flow.
                    <div class="wy-scroll">
                        <SiteSwitcher lang=lang screen=screen />
                        <ReachBanner lang=lang />
                        {move || {
                            // Re-provided here: pages built inside this closure must always find the route state.
                            provide_context(more);
                            let cur = cur_tab();
                            let inner = if cur == 0 {
                                view! { <crate::dashboard::Home lang=lang go=Callback::new(move |i| screen.set(Screen::Main(i))) /> }.into_any()
                            } else if cur == 1 {
                                view! { <crate::posts::Posts lang=lang /> }.into_any()
                            } else if cur == 2 {
                                view! { <crate::shop::Products lang=lang /> }.into_any()
                            } else if cur == 6 {
                                view! { <crate::inbox::SettingsTab lang=lang go=Callback::new(move |i| screen.set(Screen::Main(i))) /> }.into_any()
                            } else if cur == 5 {
                                view! { <crate::shopmore::Store lang=lang go=Callback::new(move |i| screen.set(Screen::Main(i))) /> }.into_any()
                            } else if cur == 3 {
                                view! { <crate::shop::Orders lang=lang /> }.into_any()
                            } else {
                                view! { <crate::inbox::More lang=lang add=Callback::new(move |()| screen.set(Screen::Login)) /> }.into_any()
                            };
                            view! { <div class="wy-page">{inner}</div> }
                        }}
                    </div>
                    <nav class="wy-tabbar wy-glass-chrome" aria-label="Main navigation">
                        {move || (if woo.0.get() { BAR_WOO.to_vec() } else { BAR_PLAIN.to_vec() })
                            .into_iter()
                            .filter(|i| app_cfg().tab_visible(*i))
                            .map(|i| {
                                let (ic, key) = TABS[i];
                                // Products has no bar slot: it lives under the Store tab.
                                let cur_attr = (i == cur_tab() || (i == 5 && matches!(cur_tab(), 2 | 3))).then_some("page");
                                view! {
                                    <button class="wy-tab" aria-current=cur_attr on:click=move |_| screen.set(Screen::Main(i))>
                                        <Icon name=ic /><span>{tr(key)}</span>
                                    </button>
                                }
                            })
                            .collect_view()}
                        <button
                            class="wy-tab wy-tab--menu"
                            type="button"
                            aria-label=move || tr("menu.title")
                            aria-haspopup="dialog"
                            aria-expanded=move || if menu_open.get() { "true" } else { "false" }
                            on:click=move |_| menu_open.set(true)
                        >
                            <Icon name="menu" /><span>{tr("menu.title")}</span><crate::chat::UnreadBadge lang=lang />
                        </button>
                    </nav>
                    <crate::menu::Menu lang=lang open=menu_open go=Callback::new(move |i| screen.set(Screen::Main(i))) />
                }
                .into_any(),
            }}
        </main>
    }
}
