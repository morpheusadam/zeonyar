//! Brand mark and lockup (inline SVG, no font dependency; the name colour follows the theme).
use leptos::prelude::*;
/// Mark plus the Persian wordmark (right to left: mark first).
#[component]
pub fn BrandLockup(#[prop(optional)] class: &'static str) -> impl IntoView {
    view! { <span class=format!("wy-brand-lockup {class}") role="img" aria-label="ZeonYar" inner_html=include_str!("brand/lockup.svg") /> }
}
