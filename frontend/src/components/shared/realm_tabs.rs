use leptos::{html::*, prelude::*};
use shared::data::realms::Realm;

use crate::components::ui::list_row::MenuListRow;

#[component]
pub fn RealmTabs(
    #[prop(into)] selected: Signal<Realm>,
    #[prop(into)] on_select: Callback<Realm>,
) -> impl IntoView {
    view! {
        <div class="px-1 xl:px-3 grid grid-cols-2 gap-1 sm:grid-cols-4 xl:gap-2">
            {Realm::ALL
                .into_iter()
                .map(|realm| {
                    view! {
                        <MenuListRow
                            selected=Signal::derive(move || selected.get() == realm)
                            on_click=move || on_select.run(realm)
                        >
                            <button
                                type="button"
                                aria-pressed=move || (selected.get() == realm).to_string()
                                class="block w-full cursor-pointer rounded-[8px] px-2 py-1.5 text-center focus-visible:outline focus-visible:outline-amber-400 xl:px-3 xl:py-2"
                            >
                                <span class="text-xs sm:text-sm font-semibold uppercase tracking-[0.12em] text-amber-200/95">
                                    {realm_label(realm)}
                                </span>
                            </button>
                        </MenuListRow>
                    }
                })
                .collect_view()}
        </div>
    }
}

pub fn realm_label(realm: Realm) -> &'static str {
    match realm {
        Realm::Standard => "Standard",
        Realm::StandardSSF => "Standard SSF",
        Realm::Legacy => "Legacy",
        Realm::LegacySSF => "Legacy SSF",
    }
}
