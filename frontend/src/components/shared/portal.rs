use leptos::prelude::*;

use crate::{assets::img_asset, components::settings::SettingsContext};

#[component]
pub fn PortalVisual(#[prop(default = false)] opening: bool) -> impl IntoView {
    let settings = expect_context::<SettingsContext>();
    let mask = format!("--portal-mask: url('{}')", img_asset("ui/portal.svg"));

    view! {
        <span
            class="portal-visual"
            class:portal-opening=opening
            class:portal-glow=move || settings.uses_heavy_effects()
            style=mask
            aria-hidden="true"
        >
            <span class="portal-core"></span>
            <span class="portal-rune"></span>
        </span>
    }
}
