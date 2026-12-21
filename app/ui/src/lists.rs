//! Shared list pieces (Wave2 item 6b): swipe row, skeleton / empty / error states.
use crate::icons::Icon;
use leptos::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use wpyar_core::i18n::{t, Lang};

/// Width of one swipe action button (px); keep in sync with `.wy-swipe__act`.
const ACT_W: f64 = 76.0;

/// One button behind a swipe row.
#[derive(Clone)]
pub struct Act {
    pub icon: &'static str,
    pub label: String,
    /// `danger`, `success`, `primary` or `amber`.
    pub tone: &'static str,
    pub run: Callback<()>,
}

fn is_rtl() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
        .and_then(|e| e.get_attribute("dir"))
        .is_some_and(|d| d == "rtl")
}

/// Glass card row; dragging it sideways (touch) reveals `actions` at the inline end while
/// vertical scrolling keeps working (`touch-action: pan-y`). A tap runs `on_tap`.
#[component]
pub fn SwipeRow(actions: Vec<Act>, on_tap: Callback<()>, children: Children) -> impl IntoView {
    let width = ACT_W * actions.len() as f64;
    let reveal = RwSignal::new(0.0_f64);
    let drag = RwSignal::new(false);
    // (x0, y0, reveal0, lock) lock: 0 undecided, 1 horizontal, 2 vertical
    let st = Rc::new(Cell::new((0.0_f64, 0.0_f64, 0.0_f64, 0_u8)));
    let moved = Rc::new(Cell::new(false));
    let sign = move || if is_rtl() { 1.0 } else { -1.0 };
    let (s1, s2, s3) = (st.clone(), st.clone(), st);
    let (m1, m2, m3) = (moved.clone(), moved.clone(), moved);
    let on_start = move |e: leptos::ev::TouchEvent| {
        if let Some(t) = e.touches().get(0) {
            s1.set((
                f64::from(t.client_x()),
                f64::from(t.client_y()),
                reveal.get_untracked(),
                0,
            ));
            m1.set(false);
        }
    };
    let on_move = move |e: leptos::ev::TouchEvent| {
        let Some(t) = e.touches().get(0) else { return };
        let (x0, y0, r0, mut lock) = s2.get();
        let (dx, dy) = (f64::from(t.client_x()) - x0, f64::from(t.client_y()) - y0);
        if lock == 0 && (dx.abs() > 8.0 || dy.abs() > 8.0) {
            lock = if dx.abs() > dy.abs() { 1 } else { 2 };
            s2.set((x0, y0, r0, lock));
        }
        if lock == 1 {
            // moving towards the actions side grows `reveal`
            let r = (r0 + dx * -sign()).clamp(0.0, width);
            drag.set(true);
            reveal.set(r);
            m2.set(true);
        }
    };
    let on_end = move |_| {
        drag.set(false);
        let (_, _, _, lock) = s3.get();
        if lock == 1 {
            reveal.set(if reveal.get_untracked() > width / 2.0 {
                width
            } else {
                0.0
            });
        }
    };
    let tap = move |_| {
        if m3.get() {
            m3.set(false);
            return;
        }
        if reveal.get_untracked() > 0.0 {
            reveal.set(0.0);
        } else {
            on_tap.run(());
        }
    };
    let on_cancel = on_end.clone();
    view! {
        <div class=move || if reveal.get() != 0.0 { "wy-swipe is-open" } else { "wy-swipe" }>
            <div class="wy-swipe__acts" style=format!("inline-size:{width}px")>
                {actions.into_iter().map(|a| {
                    let run = a.run;
                    let ti = move || if reveal.get() > 0.0 { "0" } else { "-1" };
                    let click = move |ev: leptos::ev::MouseEvent| {
                        ev.stop_propagation();
                        reveal.set(0.0);
                        run.run(());
                    };
                    view! {
                        <button
                            type="button"
                            class=format!("wy-swipe__act wy-swipe__act--{}", a.tone)
                            tabindex=ti
                            on:click=click
                        >
                            <Icon name=a.icon class="wy-ic--sm" />
                            <span>{a.label}</span>
                        </button>
                    }
                }).collect_view()}
            </div>
            <div
                class="wy-swipe__row wy-lcard wy-row"
                class:is-drag=move || drag.get()
                style=move || format!("transform:translateX({}px)", sign() * reveal.get())
                on:touchstart=on_start
                on:touchmove=on_move
                on:touchend=on_end
                on:touchcancel=on_cancel
                on:click=tap
            >
                {children()}
            </div>
        </div>
    }
}

/// Which non-list state a list shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Loading,
    Failed,
    Empty,
}

/// Skeleton, error (with Persian retry) or empty view for a list.
pub fn state_view(
    lang: Lang,
    shell: Shell,
    err: &str,
    empty_icon: &'static str,
    empty_key: &str,
    retry: Callback<()>,
) -> AnyView {
    match shell {
        Shell::Loading => view! {
            <div class="wy-lstack" role="status" aria-busy="true" aria-label=t(lang, "list.loading")>
                {(0..4).map(|_| view! {
                    <div class="wy-lcard wy-lskel">
                        <span class="wy-skel wy-skel--thumb"></span>
                        <span class="wy-lskel__body">
                            <span class="wy-skel wy-skel--line wy-lskel__a"></span>
                            <span class="wy-skel wy-skel--line wy-lskel__b"></span>
                        </span>
                    </div>
                }).collect_view()}
            </div>
        }
        .into_any(),
        Shell::Failed => view! {
            <section class="wy-error wy-card" role="alert">
                <span class="wy-empty__icon"><Icon name="alert" class="wy-ic--lg" /></span>
                <p>{t(lang, err)}</p>
                <button class="wy-btn wy-btn--primary" type="button" on:click=move |_| retry.run(())>
                    <Icon name="refresh" class="wy-ic--sm" />{t(lang, "dash.retry")}
                </button>
            </section>
        }
        .into_any(),
        Shell::Empty => view! {
            <section class="wy-empty">
                <div class="wy-empty__icon"><Icon name=empty_icon class="wy-ic--lg" /></div>
                <div class="wy-t-title3">{t(lang, empty_key)}</div>
            </section>
        }
        .into_any(),
    }
}
