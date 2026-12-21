//! «Download the ZeonYar plugin» button + 3-step how-to, shown wherever the app mentions the plugin.
use crate::icons::Icon;
use leptos::prelude::*;
use serde_json::json;
use wpyar_core::i18n::{t, Lang};

/// Share the zip through the system share sheet when the WebView can; resolves "shared" or "".
async fn share(b64: &str, name: &str) -> bool {
    let p = crate::glue::call("share", &[b64.into(), name.into()]);
    match p {
        Ok(v) => wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(v))
            .await
            .map(|r| r.as_string().as_deref() == Some("shared"))
            .unwrap_or(false),
        Err(_) => false,
    }
}

/// Public GitHub release asset of the ZeonYar Connect plugin (direct zip download).
pub const GITHUB_ZIP: &str =
    "https://github.com/morpheusadam/zeonyar/releases/latest/download/zeonyar-connect.zip";

fn open_url(url: &str) {
    if let Some(w) = web_sys::window() {
        let _ = w.open_with_url_and_target(url, "_blank");
    }
}

fn run(lang: RwSignal<Lang>, msg: RwSignal<String>, busy: RwSignal<bool>) {
    if busy.get_untracked() {
        return;
    }
    busy.set(true);
    msg.set(String::new());
    leptos::task::spawn_local(async move {
        let l = lang.get_untracked();
        // Direct GitHub download first (always the latest release); bundled zip only as fallback.
        if crate::ipc::invoke("plugin:opener|open_url", json!({"url": GITHUB_ZIP}))
            .await
            .is_ok()
        {
            busy.set(false);
            return;
        }
        match crate::ipc::invoke("plugin_package", json!({})).await {
            Ok(v) if v["kind"] == "url" => {
                open_url(v["url"].as_str().unwrap_or_default());
            }
            Ok(v) => {
                let name = v["name"].as_str().unwrap_or("wpyar.zip").to_owned();
                let path = v["path"].as_str().unwrap_or_default().to_owned();
                let shared = share(v["b64"].as_str().unwrap_or_default(), &name).await;
                let key = if shared {
                    "plugin.shared"
                } else {
                    "plugin.saved"
                };
                msg.set(format!("{} {}", t(l, key), path));
            }
            Err(k) => msg.set(t(l, &k)),
        }
        busy.set(false);
    });
}

/// Button + short how-to. `compact` hides the how-to steps (login screen).
#[component]
pub fn PluginDownload(lang: RwSignal<Lang>, #[prop(optional)] compact: bool) -> impl IntoView {
    let msg = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    view! {
        <div class="wy-plugin">
            <button class=if compact { "wy-btn wy-btn--plain wy-btn--block" } else { "wy-btn wy-btn--glass wy-btn--block" } disabled=move || busy.get()
                on:click=move |_| run(lang, msg, busy)>
                <Icon name="cloud" class="wy-ic--sm" />{move || t(lang.get(), "plugin.download")}
            </button>
            {move || { let m = msg.get(); (!m.is_empty()).then(|| view! { <p class="wy-field__hint" role="status">{m}</p> }) }}
            {(!compact).then(|| view! {
                <ol class="wy-plugin__steps">
                    <li>{move || t(lang.get(), "plugin.step1")}</li>
                    <li>{move || t(lang.get(), "plugin.step2")}</li>
                    <li>{move || t(lang.get(), "plugin.step3")}</li>
                </ol>
            })}
        </div>
    }
}
