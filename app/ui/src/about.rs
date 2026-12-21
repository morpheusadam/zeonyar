//! About tab body: brand header, blurb, "Built with" chips, links and licence. English only by design.
use leptos::prelude::*;

/// (group, [(monogram, name, detail)]). Only technologies the repo really uses.
type Chip = (&'static str, &'static str, &'static str);
const STACK: &[(&str, &[Chip])] = &[
    (
        "App",
        &[
            ("Rs", "Rust", "edition 2021"),
            ("Tu", "Tauri 2", "2.13 shell, Android"),
            ("Lp", "Leptos", "0.8, client-side UI"),
            ("Wa", "WebAssembly", "via wasm-bindgen"),
            ("Tr", "Trunk", "WASM build"),
            ("Kt", "Kotlin", "WorkManager background sync"),
            ("PW", "PWA for iOS", "manifest + service worker"),
            ("QR", "jsQR + barcode scanner", "QR pairing"),
            ("Cc", "ChaCha20-Poly1305", "encrypted local secrets"),
        ],
    ),
    (
        "Site and push",
        &[
            ("WP", "WordPress REST API", "6.4+"),
            ("Wc", "WooCommerce", "orders and products"),
            ("PHP", "ZeonYar Connect", "PHP 8.1+ plugin"),
            ("Fc", "Firebase Cloud Messaging", "push delivery"),
            ("Hm", "HMAC-signed push relay", "SHA-256 signatures"),
        ],
    ),
];

#[component]
pub fn AboutBody() -> impl IntoView {
    let version = env!("CARGO_PKG_VERSION");
    let open = |url: &'static str| {
        move |ev: leptos::ev::MouseEvent| {
            ev.prevent_default();
            if let Some(w) = web_sys::window() {
                let _ = w.open_with_url_and_target(url, "_blank");
            }
        }
    };
    view! {
        <div class="wy-about" dir="ltr" lang="en">
            <header class="wy-about__hero">
                <span class="wy-about__mark" role="img" aria-label="ZeonYar logo"
                    inner_html=include_str!("brand/mark.svg") />
                <h4 class="wy-about__name">"ZeonYar"</h4>
                <p class="wy-about__tag">"Your site, in your pocket."</p>
                <span class="wy-about__ver">{format!("Version {version}")}</span>
            </header>
            <p class="wy-about__blurb">
                "A WordPress and WooCommerce site manager that fits in your pocket. "
                "Pair it once with a QR code, then watch orders, manage products and posts, "
                "moderate comments and get notified the moment something happens."
            </p>
            {STACK.iter().map(|(group, items)| view! {
                <section class="wy-about__group">
                    <h5 class="wy-about__h">{format!("Built with: {}", group.to_lowercase())}</h5>
                    <ul class="wy-about__chips">
                        {items.iter().map(|(mono, name, detail)| view! {
                            <li class="wy-chip-tech">
                                <span class="wy-chip-tech__mono" aria-hidden="true">{*mono}</span>
                                <span class="wy-chip-tech__txt">
                                    <b>{*name}</b>
                                    <small>{*detail}</small>
                                </span>
                            </li>
                        }).collect_view()}
                    </ul>
                </section>
            }).collect_view()}
            <footer class="wy-about__foot">
                <a class="wy-about__link" href="https://github.com/morpheusadam/zeonyar"
                    target="_blank" rel="noopener noreferrer"
                    on:click=open("https://github.com/morpheusadam/zeonyar")>
                    <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor"
                        stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="M9 19c-4 1.3-4-2-6-2.5m12 4.5v-3.2c0-.9.1-1.3-.5-1.9 2.7-.3 5.5-1.3 5.5-6a4.6 4.6 0 0 0-1.3-3.2 4.3 4.3 0 0 0-.1-3.2s-1-.3-3.4 1.3a11.7 11.7 0 0 0-6.2 0C6.6 2.8 5.6 3.1 5.6 3.1a4.3 4.3 0 0 0-.1 3.2A4.6 4.6 0 0 0 4.2 9.5c0 4.6 2.8 5.7 5.5 6-.6.6-.6 1.2-.5 1.9V21"/>
                    </svg>
                    "github.com/morpheusadam/zeonyar"
                </a>
                <p class="wy-about__legal">"Open source under GPL-2.0-or-later. Free to use."</p>
                <p class="wy-about__legal">"© 2026 ZeonYar"</p>
            </footer>
        </div>
    }
}
