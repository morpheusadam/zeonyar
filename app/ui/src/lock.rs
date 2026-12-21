//! App lock: full-screen PIN gate shown at start-up and after the app was in the background
//! longer than the chosen delay. The PIN record never leaves the secret store.
use crate::ipc::invoke;
use leptos::prelude::*;
use serde_json::json;
use wpyar_core::i18n::{t, Lang};
use wpyar_core::settings::{self, Settings};

fn persist_lock_state(fails: u32, until: f64) {
    let value = settings::lock_state_encode(fails, until);
    leptos::task::spawn_local(async move {
        let _ = invoke(
            "secret_set",
            json!({ "key": settings::LOCK_STATE_KEY, "value": value }),
        )
        .await;
    });
}
async fn read(key: &str) -> String {
    invoke("secret_get", json!({ "key": key }))
        .await
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Overlay that covers the app while locked; renders nothing when unlocked.
#[component]
pub fn LockGate(lang: RwSignal<Lang>) -> impl IntoView {
    // `#lock=1` shows the lock screen for golden screenshots.
    let demo = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .is_some_and(|h| h.contains("lock=1"));
    let locked = RwSignal::new(demo);
    let record = RwSignal::new(String::new());
    let delay = RwSignal::new(u32::MAX);
    let hidden_at = RwSignal::new(0.0_f64);
    let pin = RwSignal::new(String::new());
    let msg: RwSignal<Option<&'static str>> = RwSignal::new(None);
    let fails = RwSignal::new(0_u32);
    let until = RwSignal::new(0.0_f64);
    let bio = RwSignal::new(false);
    let unlocked_at = RwSignal::new(0.0_f64);
    // `#bio=1` shows the biometric button in golden screenshots.
    let bio_demo = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .is_some_and(|h| h.contains("bio=1"));

    // Refresh the lock settings; `lock_now` locks at once (cold start).
    let refresh = move |lock_now: bool| {
        leptos::task::spawn_local(async move {
            let s = Settings::from_json(&read(settings::KEY).await);
            let rec = read(settings::PIN_KEY).await;
            let on = s.lock_enabled && !rec.is_empty();
            let device = bio_demo
                || invoke("biometric_status", json!({}))
                    .await
                    .is_ok_and(|v| v.as_bool() == Some(true));
            let (f, u) = settings::lock_state_decode(&read(settings::LOCK_STATE_KEY).await);
            if f > fails.get_untracked() {
                fails.set(f);
                until.set(u);
            }
            record.set(rec);
            delay.set(if on { s.lock_delay } else { u32::MAX });
            bio.set(bio_demo || s.biometric_offered(device));
            if on && lock_now {
                locked.set(true);
            }
        });
    };
    refresh(true);

    window_event_listener(leptos::ev::visibilitychange, move |_| {
        let hidden = web_sys::window()
            .and_then(|w| w.document())
            .is_some_and(|d| d.hidden());
        if hidden {
            hidden_at.set(js_sys::Date::now());
            refresh(false);
        } else if hidden_at.get_untracked() > 0.0 {
            let away = ((js_sys::Date::now() - hidden_at.get_untracked()) / 1000.0) as u32;
            let fresh = js_sys::Date::now() - unlocked_at.get_untracked() < 2500.0;
            if !fresh && delay.get_untracked() != u32::MAX && away >= delay.get_untracked() {
                locked.set(true);
            }
            hidden_at.set(0.0);
        }
    });

    let unlock = move || {
        fails.set(0);
        until.set(0.0);
        persist_lock_state(0, 0.0);
        msg.set(None);
        unlocked_at.set(js_sys::Date::now());
        locked.set(false);
    };
    let try_bio = move || {
        if !bio.get_untracked() || bio_demo {
            return;
        }
        leptos::task::spawn_local(async move {
            let l = lang.get_untracked();
            let ok = invoke(
                "biometric_auth",
                json!({ "title": t(l, "lock.biometric_reason"), "cancel": t(l, "lock.biometric_cancel") }),
            )
            .await
            .is_ok_and(|v| v.as_bool() == Some(true));
            if ok {
                unlock();
            }
        });
    };
    // Offer the system prompt as soon as the lock screen shows.
    Effect::new(move |_| {
        if locked.get() {
            try_bio();
        }
    });

    let submit = move || {
        let now = js_sys::Date::now();
        if now < until.get_untracked() {
            msg.set(Some("lock.wait"));
            return;
        }
        if settings::pin_check(&record.get_untracked(), &pin.get_untracked()) {
            unlock();
        } else {
            fails.update(|f| *f += 1);
            let wait = settings::lockout_secs(fails.get_untracked());
            if wait > 0 {
                until.set(now + f64::from(wait) * 1000.0);
            }
            persist_lock_state(fails.get_untracked(), until.get_untracked());
            if wait > 0 {
                msg.set(Some("lock.wait"));
            } else {
                msg.set(Some("lock.wrong"));
            }
        }
        pin.set(String::new());
    };

    view! {
        {move || locked.get().then(|| view! {
            <div class="wy-lock wy-u-b3738b" role="dialog" aria-modal="true" aria-label=move || t(lang.get(), "lock.title")
               >
                <section class="wy-card wy-u-f738e1">
                    <h1 class="wy-t-title3">{move || t(lang.get(), "lock.title")}</h1>
                    <p class="wy-t-body">{move || t(lang.get(), "lock.hint")}</p>
                    <div class="wy-field__box">
                        <input class="wy-u-4df5a2" type="password" inputmode="numeric" autocomplete="off" maxlength="8"

                            aria-label=move || t(lang.get(), "lock.hint")
                            prop:value=move || pin.get()
                            on:input=move |ev| pin.set(event_target_value(&ev))
                            on:keydown=move |ev| if ev.key() == "Enter" { submit() } />
                    </div>
                    {move || msg.get().map(|k| view! {
                        <p class="wy-t-body wy-error" role="alert">{t(lang.get(), k)}</p>
                    })}
                    <button class="wy-btn wy-btn--primary wy-u-7830d7" on:click=move |_| submit()>
                        {move || t(lang.get(), "lock.unlock")}
                    </button>
                    {move || bio.get().then(|| view! {
                        <button class="wy-btn wy-btn--glass wy-u-7830d7" type="button"
                            on:click=move |_| try_bio()>
                            {move || t(lang.get(), "lock.biometric")}
                        </button>
                    })}
                </section>
            </div>
        })}
    }
}
