//! Debug-only component gallery (open the app with `#gallery`).
use crate::components::{
    Avatar, Badge, Banner, BarChart, Button, Card, Chip, Drawer, EmptyState, ErrorState, Field,
    IconTile, ListRow, Pill, Segmented, Sheet, StatCard, Switch, TabBar, Tone,
};
use leptos::prelude::*;
use sotun_mobile::classes::{ButtonKind, ButtonSize};
use sotun_mobile::theme::{Lang, Theme};

fn apply(theme: Theme, lang: Lang) {
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        match theme.attr() {
            Some(v) => {
                let _ = root.set_attribute("data-theme", v);
            }
            None => {
                let _ = root.remove_attribute("data-theme");
            }
        }
        let _ = root.set_attribute("dir", lang.dir());
        let _ = root.set_attribute("lang", lang.code());
    }
}

#[component]
pub fn Gallery() -> impl IntoView {
    //  style hash picks the start variant (used by golden screenshots).
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    let t0 = if hash.contains("dark") {
        Theme::Dark
    } else if hash.contains("light") {
        Theme::Light
    } else {
        Theme::Auto
    };
    let l0 = if hash.contains("-en") {
        Lang::En
    } else {
        Lang::Fa
    };
    let (theme, set_theme) = signal(t0);
    let (lang, set_lang) = signal(l0);
    Effect::new(move |_| apply(theme.get(), lang.get()));
    view! {
        <main class="wy-app wy-gal">
            <Card>
                <div class="wy-btn-row">
                    <button class="wy-btn wy-btn--glass wy-btn--sm" on:click=move |_| set_theme.set(Theme::Light)>"Light"</button>
                    <button class="wy-btn wy-btn--glass wy-btn--sm" on:click=move |_| set_theme.set(Theme::Dark)>"Dark"</button>
                    <button class="wy-btn wy-btn--glass wy-btn--sm" on:click=move |_| set_lang.set(Lang::Fa)>"FA"</button>
                    <button class="wy-btn wy-btn--glass wy-btn--sm" on:click=move |_| set_lang.set(Lang::En)>"EN"</button>
                </div>
            </Card>
            <Card>
                <Button block=true>"Publish post"</Button>
                <Button kind=ButtonKind::Glass block=true>"Save draft"</Button>
                <Button kind=ButtonKind::Tinted>"Tinted"</Button>
                <Button kind=ButtonKind::Danger size=ButtonSize::Small>"Delete"</Button>
                <Button kind=ButtonKind::Call size=ButtonSize::Small>"Call"</Button>
            </Card>
            <Card>
                <Switch label="Published" on=true />
                <Switch label="Notifications" />
                <div class="wy-gal__badge"><Badge count=3 /></div>
                <div class="wy-row-flex"><Pill tone=Tone::Success>"Paid"</Pill><Pill tone=Tone::Danger>"Failed"</Pill><Chip on=true>"All"</Chip><IconTile>"*"</IconTile></div>
            </Card>
            <Card>
                <Field id="price" label="Price" unit="£" />
                <Field id="sale" label="Sale price" error=true />
            </Card>
            <Card>
                <div class="wy-grid-2">
                    <StatCard icon="trend" label="Sales" value="84" unit="M" delta="12%" />
                    <StatCard icon="bag" label="Orders" value="37" delta="4%" trend="down" />
                </div>
            </Card>
            <Card>
                <div class="wy-list">
                    <ListRow icon="file" title="New post" sub="Draft · today" trail="3" />
                    <ListRow icon="bell" color="amber" title="Notifications" sub="Push alerts" />
                </div>
            </Card>
            <Card>
                <Segmented name="range" items=vec!["Week", "Month", "Year"] selected=0 />
                <BarChart heights=vec![0.42, 0.58, 0.36, 0.74, 0.9, 0.62, 0.5] labels=vec!["S", "M", "T", "W", "T", "F", "S"] active=4 tip="18.2M" />
            </Card>
            <Banner icon="cloud" title="Offline" text=" Changes are saved on your phone and sent later." />
            <Card>
                <div class="wy-row-flex"><Avatar initials="MA" /><Avatar initials="WP" teal=true /></div>
            </Card>
            <EmptyState icon="inbox" title="No orders yet" text="When customers order, you will see them here." action="Add a product" />
            <ErrorState title="Could not connect" text="Check your internet and try again." retry="Try again" />
            <div class="wy-gal__frame wy-gal__frame--s">
                <Sheet title="Delete this post?">
                    <Button kind=ButtonKind::Danger block=true>"Delete post"</Button>
                    <Button kind=ButtonKind::Glass block=true>"Cancel"</Button>
                </Sheet>
            </div>
            <div class="wy-gal__frame wy-gal__frame--m">
                <Drawer name="My Shop" url="shop.example.com" items=vec![("home", "Dashboard"), ("file", "Posts"), ("box", "Products")] />
            </div>
            <TabBar tabs=vec![("home", "Dashboard"), ("file", "Posts"), ("box", "Products"), ("bag", "Orders"), ("more", "More")] active=0 fab=true />
        </main>
    }
}
