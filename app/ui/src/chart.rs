//! Interactive line chart (sales, reports, USD rate log): gradient area, grid, tap a point to read it.

use leptos::prelude::*;
use wpyar_core::chart::{compact, plot};
use wpyar_core::i18n::Lang;

use crate::fmt::num;

const W: f32 = 320.0;
const H: f32 = 120.0;
const PAD: f32 = 6.0;

thread_local! { static NEXT_ID: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }

/// `vals[i]` is shown at `labels[i]`; `fmt` writes a value for the readout. The last point starts selected.
#[component]
pub fn LineChart(
    lang: Lang,
    vals: Vec<f64>,
    labels: Vec<String>,
    fmt: Callback<f64, String>,
    #[prop(optional)] from_zero: bool,
    #[prop(into)] aria: String,
) -> impl IntoView {
    let n = vals.len();
    if n == 0 {
        return ().into_any();
    }
    let p = plot(&vals, W, H, PAD, from_zero);
    let gid = NEXT_ID.with(|c| {
        c.set(c.get() + 1);
        format!("wy-lc-g{}", c.get())
    });
    let sel = RwSignal::new(n - 1);
    let pts = StoredValue::new(p.pts.clone());
    let (lo, hi) = (p.lo, p.hi);
    // Grid values at the top, middle and bottom of the plot area.
    let grid: Vec<(f32, String)> = [hi, (hi + lo) / 2.0, lo]
        .iter()
        .enumerate()
        .map(|(i, v)| ((PAD + (H - 2.0 * PAD) * i as f32 / 2.0) / H * 100.0, num(lang, &compact(*v))))
        .collect();
    let first = labels.first().cloned().unwrap_or_default();
    let last = labels.last().cloned().unwrap_or_default();
    let labels_r = labels.clone();
    let vals_r = vals.clone();
    let pct = move |i: usize| {
        let (x, y) = pts.with_value(|v| v[i.min(v.len() - 1)]);
        (x / W * 100.0, y / H * 100.0)
    };
    view! {
        <div class="wy-lc">
            <div class="wy-lc__readout" aria-live="polite"><bdi>{move || {
                let i = sel.get();
                format!("{} · {}", labels_r.get(i).cloned().unwrap_or_default(), fmt.run(vals_r[i]))
            }}</bdi></div>
            <div class="wy-lc__box">
                {grid.into_iter().map(|(top, v)| view! {
                    <div class="wy-lc__grid" style=format!("inset-block-start:{top:.2}%")><span>{v}</span></div>
                }).collect_view()}
                <svg class="wy-lc__svg" viewBox=format!("0 0 {W} {H}") preserveAspectRatio="none" role="img" aria-label=aria>
                    <defs>
                        <linearGradient id=gid.clone() x1="0" y1="0" x2="0" y2="1">
                            <stop offset="0" style="stop-color:var(--wy-brand);stop-opacity:.38" />
                            <stop offset="1" style="stop-color:var(--wy-brand);stop-opacity:0" />
                        </linearGradient>
                    </defs>
                    <path class="wy-lc__area" d=p.area fill=format!("url(#{gid})") />
                    <path class="wy-lc__line" d=p.line pathLength="1" />
                </svg>
                <div class="wy-lc__guide" style=move || format!("inset-inline-start:{:.2}%", pct(sel.get()).0)></div>
                <div class="wy-lc__dot" style=move || { let (x, y) = pct(sel.get()); format!("inset-inline-start:{x:.2}%;inset-block-start:{y:.2}%") }></div>
                <div class="wy-lc__hit">
                    {labels.into_iter().enumerate().map(|(i, lb)| view! {
                        <button type="button" class="wy-lc__zone" aria-label=lb aria-pressed=move || (sel.get() == i).to_string()
                            on:click=move |_| sel.set(i) on:pointerenter=move |_| sel.set(i)></button>
                    }).collect_view()}
                </div>
            </div>
            <div class="wy-lc__x"><span>{first}</span><span>{last}</span></div>
        </div>
    }
    .into_any()
}
