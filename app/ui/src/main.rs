mod about;
mod bgnotify;
mod brand;
mod chart;
mod chat;
mod components;
mod dashboard;
mod fmt;
mod gallery;
mod glue;
mod icons;
mod inbox;
mod ipc;
mod lists;
mod live;
mod lock;
mod logo;
mod manage;
mod menu;
mod nav;
mod notify;
mod pages;
mod photo;
mod plugin;
mod posts;
mod route;
mod settings;
mod shell;
mod shop;
mod shopmore;
mod voice;
mod work;

use leptos::prelude::*;

#[component]
fn App() -> impl IntoView {
    #[cfg(debug_assertions)]
    if web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .is_some_and(|h| h.starts_with("#gallery"))
    {
        return view! { <gallery::Gallery /> }.into_any();
    }
    view! { <shell::Shell /> }.into_any()
}

/// Make failures visible: a Rust panic is logged to the console (Android logcat via the WebView)
/// and shows a plain "something went wrong" box with a reload button instead of a silently dead
/// screen; stray JS errors and rejected promises are logged by `glue.js` with a `[wpyar]` prefix.
fn install_diagnostics() {
    std::panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        let detail = info.to_string();
        report_panic(&detail);
        show_fatal(&detail);
    }));
}

/// Send the panic text to the native side (logcat, tag "wpyar", "panic:"). Plain JS calls,
/// fire and forget: no reactive code and no async runtime, so it works while the app is broken.
fn report_panic(detail: &str) {
    use wasm_bindgen::JsCast;
    let Some(win) = web_sys::window() else { return };
    let Ok(internals) = js_sys::Reflect::get(&win, &"__TAURI_INTERNALS__".into()) else {
        return;
    };
    let Ok(f) = js_sys::Reflect::get(&internals, &"invoke".into()) else {
        return;
    };
    let Ok(f) = f.dyn_into::<js_sys::Function>() else {
        return;
    };
    let args = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&args, &"msg".into(), &detail.into());
    if let Ok(p) = f.call2(&internals, &"log_panic".into(), &args) {
        // Swallow a rejected promise (outside Tauri, or an old native side) instead of a second error.
        if let Ok(p) = p.dyn_into::<js_sys::Promise>() {
            let cb =
                wasm_bindgen::closure::Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new(|_| {});
            let _ = p.catch(&cb);
            cb.forget();
        }
    }
}

/// HTML-escape text for `innerHTML`.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Panic overlay (`#wy-fatal`). Plain DOM calls only, so it works even when the reactive
/// runtime is in an unknown state. Shows the real panic text (selectable) and a Copy button.
fn show_fatal(detail: &str) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if doc.get_element_by_id("wy-fatal").is_some() {
        return;
    }
    let (Some(body), Ok(panel)) = (doc.body(), doc.create_element("div")) else {
        return;
    };
    panel.set_id("wy-fatal");
    let _ = panel.set_attribute("role", "alert");
    let _ = panel.set_attribute(
        "style",
        "position:fixed;inset:0;z-index:99;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:12px;padding:24px;text-align:center;background:Canvas;color:CanvasText;font:16px system-ui,sans-serif",
    );
    let shown: String = detail.chars().take(4000).collect();
    panel.set_inner_html(&format!(
        "<p>\u{645}\u{634}\u{6a9}\u{644}\u{6cc} \u{67e}\u{6cc}\u{634} \u{622}\u{645}\u{62f}. \u{628}\u{631}\u{646}\u{627}\u{645}\u{647} \u{631}\u{627} \u{62f}\u{648}\u{628}\u{627}\u{631}\u{647} \u{628}\u{627}\u{632} \u{6a9}\u{646}.</p>\
         <p>Something went wrong. Please reload the app.</p>\
         <pre id=\"wy-fatal-text\" dir=\"ltr\" style=\"box-sizing:border-box;width:100%;max-height:38vh;overflow:auto;margin:0;padding:10px;text-align:left;font:11px/1.4 ui-monospace,monospace;white-space:pre-wrap;word-break:break-all;user-select:text;-webkit-user-select:text;border:1px solid GrayText;border-radius:8px\">{}</pre>\
         <div style=\"display:flex;gap:12px\">\
         <button type=\"button\" onclick=\"window.__wy&&window.__wy.copyText(document.getElementById('wy-fatal-text').innerText,this)\">Copy</button>\
         <button type=\"button\" onclick=\"location.reload()\">Reload</button></div>",
        esc(&shown)
    ));
    let _ = body.append_child(&panel);
}

fn main() {
    install_diagnostics();
    mount_to_body(|| {
        view! {
            <style>{include_str!("theme/tokens.css")}</style>
            <style>{include_str!("theme/components.css")}</style>
            <style>{include_str!("shell.css")}</style>
            <style>{include_str!("chat.css")}</style>
            <style>{include_str!("theme/premium.css")}</style>
            <ErrorBoundary fallback=|_errors| {
                view! { <p class="wy-t-body wy-error" role="alert">"Something went wrong. Please reload the app."</p> }
            }>
                <App />
            </ErrorBoundary>
        }
    });
}
