//! Hamburger menu: a floating glass sheet with everything that has no bottom tab.
//! Open/close is one signal (idempotent, so repeated taps never stack); the Android back button
//! closes it through `nav::guard`; swipe down on the handle or tap outside also close it.
use crate::icons::Icon;
use crate::route::MoreView;
use leptos::prelude::*;
use wpyar_core::i18n::{t, Lang};

/// (icon, i18n key, woo only, target) where target = (tab, more-sub-screen).
type Item = (&'static str, &'static str, bool, (usize, u8));

const SHOP: [Item; 6] = [
    ("bag", "tab.orders", true, (3, 0)),
    ("box", "tab.products", true, (2, 0)),
    ("user", "more.customers", true, (4, 9)),
    ("tag", "more.coupons", true, (4, 10)),
    ("chart", "more.reports", true, (4, 11)),
    ("wallet", "more.fx", true, (4, 15)),
];
const CONTENT: [Item; 3] = [
    ("msg", "more.comments", false, (4, 1)),
    ("inbox", "more.messages", false, (4, 2)),
    ("image", "more.media", false, (4, 4)),
];
const WORK: [Item; 2] = [
    ("msg", "menu.chat", false, (4, 13)),
    ("check", "menu.work", false, (4, 14)),
];
const APP: [Item; 4] = [
    ("bell", "more.notifications", false, (4, 3)),
    ("globe", "more.sites", false, (4, 5)),
    ("menu", "more.plugins", false, (4, 8)),
    ("gear", "menu.security", false, (6, 0)),
];

#[component]
pub fn Menu(lang: RwSignal<Lang>, open: RwSignal<bool>, go: Callback<usize>) -> impl IntoView {
    crate::nav::guard(move || open.get(), move || open.set(false));
    let more = use_context::<MoreView>();
    let woo = use_context::<crate::shop::Woo>();
    let start = RwSignal::new(None::<i32>);
    let dy = RwSignal::new(0_i32);
    let pick = move |(tab, sub): (usize, u8)| {
        if let Some(m) = more {
            m.0.set(sub);
        }
        open.set(false);
        go.run(tab);
    };
    let group = move |title: &'static str, items: &'static [Item]| {
        view! {
            {move || {
                let l = lang.get();
                let is_woo = woo.is_some_and(|w| w.0.get());
                let rows: Vec<_> = items
                    .iter()
                    .filter(|i| !i.2 || is_woo)
                    .filter(|i| i.1 != "more.plugins" || !crate::shell::app_cfg().plugin_pages().is_empty())
                    .collect();
                (!rows.is_empty()).then(|| view! {
                    <h3 class="wy-menu__h">{t(l, title)}</h3>
                    <div class="wy-menu__grid">
                        {rows.into_iter().map(|i| {
                            let target = i.3;
                            view! {
                                <button class="wy-menu__item" type="button" on:click=move |_| pick(target)>
                                    <span class="wy-menu__tile"><Icon name=i.0 />{(i.1 == "menu.chat").then(|| view! { <crate::chat::UnreadBadge lang=lang /> })}</span>
                                    <span class="wy-menu__lbl">{t(l, i.1)}</span>
                                </button>
                            }
                        }).collect_view()}
                    </div>
                })
            }}
        }
    };
    view! {
        <div class="wy-menu" class:is-open=move || open.get() aria-hidden=move || (!open.get()).then_some("true")>
            <div class="wy-menu__back" on:click=move |_| open.set(false)></div>
            <div
                class="wy-menu__sheet"
                role="dialog"
                aria-modal="true"
                aria-label=move || t(lang.get(), "menu.title")
                style=move || if start.get().is_some() { format!("transform:translateY({}px);transition:none", dy.get().max(0)) } else { String::new() }
            >
                <div
                    class="wy-menu__grab"
                    on:touchstart=move |e| { start.set(e.touches().get(0).map(|t| t.client_y())); dy.set(0); }
                    on:touchmove=move |e| {
                        if let (Some(y0), Some(t)) = (start.get_untracked(), e.touches().get(0)) { dy.set(t.client_y() - y0); }
                    }
                    on:touchend=move |_| {
                        if start.get_untracked().is_some() {
                            let close = dy.get_untracked() > 70;
                            start.set(None);
                            dy.set(0);
                            if close { open.set(false); }
                        }
                    }
                    on:touchcancel=move |_| { start.set(None); dy.set(0); }
                >
                    <span class="wy-menu__bar"></span>
                </div>
                <h2 class="wy-t-title3 wy-menu__title">{move || t(lang.get(), "menu.title")}</h2>
                {group("menu.g.shop", &SHOP)}
                {group("menu.g.content", &CONTENT)}
                {group("menu.g.work", &WORK)}
                {group("menu.g.app", &APP)}
            </div>
        </div>
    }
}
