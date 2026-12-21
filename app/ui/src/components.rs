//! Leptos components over the Sotun `sotun-mobile` kit (class names come from there).
use leptos::prelude::*;
use sotun_mobile::classes::{self, ButtonKind, ButtonSize};

/// Pill button.
#[component]
pub fn Button(
    #[prop(optional)] kind: ButtonKind,
    #[prop(optional)] size: ButtonSize,
    #[prop(optional)] block: bool,
    children: Children,
) -> impl IntoView {
    view! { <button class=classes::button(kind, size, block) type="button">{children()}</button> }
}

/// Glass card container.
#[component]
pub fn Card(children: Children) -> impl IntoView {
    view! { <section class="wy-card">{children()}</section> }
}

/// iOS-style switch with an accessible label.
#[component]
pub fn Switch(label: &'static str, #[prop(optional)] on: bool) -> impl IntoView {
    view! {
        <label class="wy-row-flex wy-u-daae84">
            <span class="wy-t-body">{label}</span>
            <input class="wy-switch" type="checkbox" role="switch" checked=on />
        </label>
    }
}

/// Count badge.
#[component]
pub fn Badge(count: u32) -> impl IntoView {
    view! { <span class="wy-badge">{count}</span> }
}

/// Status tone for [`Pill`] (glow-colour fill, border and text).
#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Tone {
    #[default]
    Info,
    Success,
    Warning,
    Danger,
    Neutral,
}

impl Tone {
    fn class(self) -> &'static str {
        match self {
            Tone::Info => "wy-pill wy-pill--info",
            Tone::Success => "wy-pill wy-pill--success",
            Tone::Warning => "wy-pill wy-pill--warning",
            Tone::Danger => "wy-pill wy-pill--danger",
            Tone::Neutral => "wy-pill wy-pill--neutral",
        }
    }
}

/// Status pill.
#[component]
pub fn Pill(#[prop(optional)] tone: Tone, children: Children) -> impl IntoView {
    view! { <span class=tone.class()>{children()}</span> }
}

/// Filter chip (toggle). `on` marks it selected.
#[component]
pub fn Chip(#[prop(into)] on: Signal<bool>, children: Children) -> impl IntoView {
    view! {
        <button type="button" class="wy-chip" class:is-on=move || on.get() aria-pressed=move || on.get().to_string()>
            {children()}
        </button>
    }
}

/// 58px glass icon tile with a soft glow; `glow` is any CSS colour, default primary.
#[component]
pub fn IconTile(#[prop(optional, into)] glow: Option<String>, children: Children) -> impl IntoView {
    let style = glow.map(|g| format!("--wy-glow:{g}"));
    view! { <span class="wy-icon-tile" style=style aria-hidden="true">{children()}</span> }
}

/// Labelled text field with optional unit and error state.
#[component]
pub fn Field(
    id: &'static str,
    label: &'static str,
    #[prop(optional)] unit: Option<&'static str>,
    #[prop(optional)] error: bool,
) -> impl IntoView {
    view! {
        <div class=classes::field(error)>
            <label class="wy-field__label" for=id>{label}</label>
            <div class="wy-field__box">
                <input id=id type="text" />
                {unit.map(|u| view! { <span class="wy-field__unit">{u}</span> })}
            </div>
        </div>
    }
}

use crate::icons::Icon;

/// Dashboard stat card: label + icon tile, big value, delta pill.
#[component]
pub fn StatCard(
    icon: &'static str,
    label: &'static str,
    value: &'static str,
    #[prop(optional)] unit: Option<&'static str>,
    delta: &'static str,
    /// `up`, `down` or `flat`.
    #[prop(default = "up")]
    trend: &'static str,
) -> impl IntoView {
    let arrow = match trend {
        "down" => "▼",
        "flat" => "–",
        _ => "▲",
    };
    view! {
        <article class="wy-stat">
            <div class="wy-stat__top">
                <span class="wy-stat__label">{label}</span>
                <span class="wy-stat__tile"><Icon name=icon class="wy-ic--sm" /></span>
            </div>
            <div>
                <span class="wy-stat__value">{value}</span>
                {unit.map(|u| view! { <span class="wy-stat__unit">{u}</span> })}
            </div>
            <span class=format!("wy-delta wy-delta--{trend}")>
                <span aria-hidden="true">{arrow}</span>{delta}
            </span>
        </article>
    }
}

/// List row: tinted icon, title, optional subtitle, optional trailing text.
#[component]
pub fn ListRow(
    icon: &'static str,
    /// Token colour name: coral, teal, amber, mint, slate.
    #[prop(default = "teal")]
    color: &'static str,
    title: &'static str,
    #[prop(optional)] sub: Option<&'static str>,
    #[prop(optional)] trail: Option<&'static str>,
) -> impl IntoView {
    view! {
        <div class="wy-row">
            <span class="wy-row__icon" style=format!("--c:var(--wy-{color})")><Icon name=icon class="wy-ic--sm" /></span>
            <span class="wy-row__body">
                <span class="wy-row__title">{title}</span>
                {sub.map(|s| view! { <span class="wy-row__sub">{s}</span> })}
            </span>
            <span class="wy-row__trail">{trail.unwrap_or("")}</span>
        </div>
    }
}

/// Bottom tab bar (glass) with an optional floating action button.
#[component]
pub fn TabBar(
    tabs: Vec<(&'static str, &'static str)>,
    active: usize,
    #[prop(optional)] fab: bool,
) -> impl IntoView {
    view! {
        <div class="wy-tabbar-wrap">
            <nav class="wy-tabbar wy-glass-chrome" aria-label="Main navigation">
                {tabs
                    .into_iter()
                    .enumerate()
                    .map(|(i, (ic, label))| {
                        let cur = (i == active).then_some("page");
                        view! { <button class="wy-tab" aria-current=cur><Icon name=ic /><span>{label}</span></button> }
                    })
                    .collect_view()}
            </nav>
            {fab.then(|| view! { <button class="wy-fab" aria-label="Add new"><Icon name="plus" class="wy-ic--lg" /></button> })}
        </div>
    }
}

/// Side drawer with scrim.
#[component]
pub fn Drawer(
    name: &'static str,
    url: &'static str,
    items: Vec<(&'static str, &'static str)>,
) -> impl IntoView {
    view! {
        <div class="wy-scrim is-open"></div>
        <aside class="wy-drawer is-open" aria-label="Main menu">
            <div class="wy-drawer__name">{name}</div>
            <div class="wy-drawer__url">{url}</div>
            {items
                .into_iter()
                .enumerate()
                .map(|(i, (ic, label))| {
                    let cur = (i == 0).then_some("page");
                    view! { <button class="wy-drawer__item" aria-current=cur><Icon name=ic class="wy-ic--sm" />{label}</button> }
                })
                .collect_view()}
        </aside>
    }
}

/// Bottom sheet with scrim, grabber and title.
#[component]
pub fn Sheet(#[prop(into)] title: String, children: Children) -> impl IntoView {
    let aria = title.clone();
    view! {
        <div class="wy-scrim is-open"></div>
        <div class="wy-sheet wy-sheet--auto is-open" role="dialog" aria-label=aria>
            <span class="wy-sheet__grab"></span>
            <div class="wy-sheet__title wy-t-headline">{title}</div>
            <div class="wy-stack">{children()}</div>
        </div>
    }
}

/// Inline banner; `kind` = `warning` or `danger`.
#[component]
pub fn Banner(
    #[prop(default = "warning")] kind: &'static str,
    icon: &'static str,
    title: &'static str,
    text: &'static str,
) -> impl IntoView {
    view! {
        <div class=format!("wy-banner wy-banner--{kind}") role="status">
            <Icon name=icon class="wy-ic--sm" />
            <div><b>{title}</b>{text}</div>
        </div>
    }
}

/// Round initials avatar.
#[component]
pub fn Avatar(initials: &'static str, #[prop(optional)] teal: bool) -> impl IntoView {
    let c = if teal {
        "wy-avatar wy-avatar--letter wy-avatar--teal"
    } else {
        "wy-avatar wy-avatar--letter"
    };
    view! { <span class=c>{initials}</span> }
}

/// Weekly bar chart; `heights` are 0..1, `active` is highlighted with a tip.
#[component]
pub fn BarChart(
    heights: Vec<f32>,
    labels: Vec<&'static str>,
    active: usize,
    tip: &'static str,
) -> impl IntoView {
    view! {
        <div class="wy-chart__plot" role="img" aria-label="Chart">
            {heights
                .into_iter()
                .enumerate()
                .map(|(i, h)| {
                    let on = i == active;
                    view! {
                        <div class=if on { "wy-bar is-active" } else { "wy-bar" } style=format!("--h:{h}")>
                            {on.then(|| view! { <span class="wy-tip">{tip}</span> })}
                        </div>
                    }
                })
                .collect_view()}
        </div>
        <div class="wy-chart__axis">{labels.into_iter().map(|d| view! { <span>{d}</span> }).collect_view()}</div>
    }
}

/// Segmented control (radio group).
#[component]
pub fn Segmented(name: &'static str, items: Vec<&'static str>, selected: usize) -> impl IntoView {
    view! {
        <div class="wy-seg" role="radiogroup">
            {items
                .into_iter()
                .enumerate()
                .map(|(i, s)| {
                    let sel = i == selected;
                    view! { <label class="wy-seg__item"><input type="radio" name=name checked=sel /><span>{s}</span></label> }
                })
                .collect_view()}
        </div>
    }
}

/// Empty state with call-to-action.
#[component]
pub fn EmptyState(
    icon: &'static str,
    title: &'static str,
    text: &'static str,
    action: &'static str,
) -> impl IntoView {
    view! {
        <div class="wy-empty">
            <div class="wy-empty__icon"><Icon name=icon class="wy-ic--lg" /></div>
            <div class="wy-t-title3">{title}</div>
            <p>{text}</p>
            <button class="wy-btn wy-btn--primary wy-btn--sm" type="button">{action}</button>
        </div>
    }
}

/// Error state with retry.
#[component]
pub fn ErrorState(title: &'static str, text: &'static str, retry: &'static str) -> impl IntoView {
    view! {
        <div class="wy-error" role="alert">
            <div class="wy-empty__icon"><Icon name="alert" class="wy-ic--lg" /></div>
            <div class="wy-t-title3">{title}</div>
            <p>{text}</p>
            <button class="wy-btn wy-btn--glass wy-btn--sm" type="button">{retry}</button>
        </div>
    }
}

/// One 56px sub-screen header: back chevron + title in a single row.
pub fn subhead(
    lang: RwSignal<wpyar_core::i18n::Lang>,
    back: Callback<()>,
    key: &'static str,
) -> impl IntoView {
    use wpyar_core::i18n::t;
    view! {
        <header class="wy-subhead">
            <button class="wy-iconbtn" type="button" aria-label=move || t(lang.get(), "shop.back") on:click=move |_| back.run(())>
                <crate::icons::Icon name="chevl" />
            </button>
            <h2 class="wy-t-title3">{move || t(lang.get(), key)}</h2>
        </header>
    }
}
