//! Plugin admin pages: the entries the owner switched on, opened through a one-time link.
use crate::dashboard::demo_requested;
use crate::icons::Icon;
use leptos::prelude::*;
use serde_json::{json, Value};
use wpyar_core::app_config::{parse_open_reply, Access, PagePick};
use wpyar_core::i18n::{t, Lang};

fn demo_pages() -> Vec<PagePick> {
    let mk = |id: &str, title: &str, group: &str, access| PagePick {
        id: id.into(),
        title: title.into(),
        group: group.into(),
        access,
    };
    vec![
        mk("wpforms", "WPForms", "", Access::Read),
        mk("yoast", "Yoast SEO", "", Access::Write),
        mk("yoast-redirects", "Redirects", "Yoast SEO", Access::Read),
    ]
}

fn open_external(url: &str) {
    if let Some(w) = web_sys::window() {
        let _ = w.open_with_url_and_target(url, "_blank");
    }
}

/// Ask the site for a one-time link, check it belongs to the active site, then open it.
fn open_page(id: String, msg: RwSignal<String>, busy: RwSignal<bool>) {
    if busy.get_untracked() {
        return;
    }
    if demo_requested() {
        return;
    }
    busy.set(true);
    msg.set(String::new());
    leptos::task::spawn_local(async move {
        let site = match crate::ipc::invoke("sites", json!({})).await {
            Ok(Value::Array(a)) => a
                .iter()
                .find(|s| s["active"].as_bool().unwrap_or(false))
                .and_then(|s| s["site"].as_str())
                .unwrap_or_default()
                .to_owned(),
            _ => String::new(),
        };
        let args =
            json!({"method": "POST", "path": "wpyar/v1/plugin-pages/open", "body": {"id": id}});
        match crate::ipc::invoke("api_send", args).await {
            Ok(v) => match parse_open_reply(&v, &site) {
                Some(link) => open_external(&link.url),
                None => msg.set("plugins.fail".into()),
            },
            Err(k) => msg.set(k),
        }
        busy.set(false);
    });
}

/// More > Plugins: list of the enabled plugin admin pages with a read-only or edit badge.
#[component]
pub fn PluginPages(lang: RwSignal<Lang>, back: Callback<()>) -> impl IntoView {
    let msg = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let pages = move || {
        if demo_requested() {
            demo_pages()
        } else {
            crate::shell::app_cfg().plugin_pages()
        }
    };
    view! {
        <section class="wy-posts">
            {crate::components::subhead(lang, Callback::new(move |()| back.run(())), "more.plugins")}
            <p class="wy-muted">{move || t(lang.get(), "plugins.hint")}</p>
            {move || {
                let l = lang.get();
                let list = pages();
                if list.is_empty() {
                    return view! { <p class="wy-muted">{t(l, "plugins.none")}</p> }.into_any();
                }
                view! {
                    <div class="wy-list wy-card">
                        {list.into_iter().map(|p| {
                            let id = p.id.clone();
                            let badge = if p.access == Access::Write { "plugins.write" } else { "plugins.read" };
                            let title = if p.group.is_empty() { p.title.clone() } else { format!("{} / {}", p.group, p.title) };
                            view! {
                                <div class="wy-row" on:click=move |_| open_page(id.clone(), msg, busy)>
                                    <span class="wy-row__icon"><Icon name="globe" class="wy-ic--sm" /></span>
                                    <span class="wy-row__body"><span class="wy-row__title">{title}</span></span>
                                    <span class="wy-row__trail"><span class="wy-muted">{t(l, badge)}</span></span>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
            {move || {
                let k = msg.get();
                (!k.is_empty()).then(|| view! { <p class="wy-error-text">{t(lang.get(), &k)}</p> })
            }}
        </section>
    }
}
