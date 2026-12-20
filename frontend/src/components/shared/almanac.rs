use std::{collections::HashMap, sync::Arc};

use leptos::{html::*, prelude::*};
use shared::{
    data::{
        area::AreaLevel,
        item::{BaseItemId, ItemBase, ItemCategory, ItemRarity},
        realms::Realm,
    },
    http::server::UniqueDiscovery,
};
use strum::IntoEnumIterator;

use crate::components::{
    backend_client::BackendClient,
    data_context::DataContext,
    shared::{
        inventory::loot_filter_category_to_str,
        item_card::{ItemCard, ItemCardFrame, MysteriousItemCard},
        realm_tabs::RealmTabs,
        tooltips::item_tooltip::{item_category_str, name_color_rarity},
    },
    ui::{
        ALink,
        card::{CardHeader, CardInset, MenuCard},
        dropdown::DropdownMenu,
        list_row::MenuListRow,
        menu_panel::MenuPanel,
        number::format_datetime,
    },
};

#[component]
pub fn AlmanacPanel(
    open: RwSignal<bool>,
    #[prop(default = Signal::derive(|| Realm::Standard), into)] realm: Signal<Realm>,
    #[prop(optional)] realm_tabs: bool,
) -> impl IntoView {
    let backend: BackendClient = expect_context();
    let data_context: DataContext = expect_context();
    let selected_realm = RwSignal::new(None::<Realm>);
    let active_realm = Signal::derive(move || selected_realm.get().unwrap_or_else(|| realm.get()));
    let category = RwSignal::new(None::<ItemCategory>);
    let category_options = StoredValue::new(
        std::iter::once(None)
            .chain(
                ItemCategory::iter()
                    .filter(|category| {
                        *category != ItemCategory::Cloak && !excluded_category(*category)
                    })
                    .map(Some),
            )
            .map(|category| (category, loot_filter_category_to_str(category).to_owned()))
            .collect(),
    );
    let collection = LocalResource::new(move || {
        let is_open = open.get();
        let realm = active_realm.get();
        async move {
            if !is_open {
                return None;
            }
            let response = async {
                data_context.load_data(backend).await?;
                backend.get_uniques_collection(realm).await
            }
            .await;
            Some((realm, response))
        }
    });
    let progress = Memo::new(move |_| {
        let response = collection.read();
        let Some(Some((realm, Ok(response)))) = &*response else {
            return None;
        };
        if *realm != active_realm.get() {
            return None;
        }
        let bases = data_context.item_bases.read();
        let total = bases.values().filter(|base| is_almanac_item(base)).count();
        let unlocked = response
            .discoveries
            .iter()
            .filter(|entry| {
                entry.item_specs.is_some()
                    && bases
                        .get(&entry.item_id)
                        .is_some_and(|base| is_almanac_item(base))
            })
            .count();
        Some((unlocked, total))
    });

    view! {
        <MenuPanel open w_full=false>
            <MenuCard class="h-full w-[92vw] max-w-5xl">
                <CardHeader title="Almanac" on_close=move || open.set(false)>
                    <div class="ml-2 xl:ml-4">
                        <DropdownMenu
                            id="almanac-category"
                            options=category_options.get_value()
                            chosen_option=category
                            width_class="min-w-0 w-28 sm:w-48"
                        />
                    </div>
                    <div class="flex-1" />
                    <div class="shrink-0 whitespace-nowrap text-xs font-medium tabular-nums text-zinc-400 text-shadow-md shadow-gray-950 xl:text-base">
                        {move || {
                            progress
                                .get()
                                .map(|(unlocked, total)| {
                                    view! { {format!("{unlocked} / {total}")} }
                                })
                        }}
                    </div>
                </CardHeader>
                {realm_tabs
                    .then(|| {
                        view! {
                            <RealmTabs
                                selected=active_realm
                                on_select=move |realm| selected_realm.set(Some(realm))
                            />
                        }
                    })}
                <CardInset class="relative isolate z-0 min-h-0 flex-1 [scrollbar-gutter:stable]">
                    <Suspense fallback=|| {
                        view! { <p role="status">"Loading the Almanac…"</p> }
                    }>
                        {move || Suspend::new(async move {
                            match collection.await {
                                Some((_, Ok(response))) => {
                                    view! {
                                        <AlmanacEntries discoveries=response.discoveries category />
                                    }
                                        .into_any()
                                }
                                Some((_, Err(_))) => {
                                    view! {
                                        <p role="alert">
                                            "The Almanac could not be loaded. Close and reopen it to try again."
                                        </p>
                                    }
                                        .into_any()
                                }
                                None => ().into_any(),
                            }
                        })}
                    </Suspense>
                </CardInset>
            </MenuCard>
        </MenuPanel>
    }
}

#[component]
fn AlmanacEntries(
    discoveries: Vec<UniqueDiscovery>,
    category: RwSignal<Option<ItemCategory>>,
) -> impl IntoView {
    let data_context = expect_context::<DataContext>();
    let discoveries = StoredValue::new(
        discoveries
            .into_iter()
            .map(|entry| (entry.item_id.clone(), entry))
            .collect::<HashMap<_, _>>(),
    );
    let items = Memo::new(move |_| {
        let category = category.get();
        let mut items: Vec<_> = data_context
            .item_bases
            .read()
            .iter()
            .filter(|(_, base)| {
                is_almanac_item(base)
                    && category.is_none_or(|category| base.categories.contains(category))
            })
            .map(|(id, base)| (id.clone(), Arc::clone(base)))
            .collect();
        discoveries.with_value(|entries| {
            items.sort_unstable_by(|(left_id, left), (right_id, right)| {
                entry_category(left)
                    .cmp(&entry_category(right))
                    .then_with(|| {
                        entry_required_level(left, entries.get(left_id))
                            .cmp(&entry_required_level(right, entries.get(right_id)))
                    })
                    .then_with(|| left_id.cmp(right_id))
            });
        });
        items
    });

    view! {
        <Show when=move || items.read().is_empty()>
            <p role="status">"No unique items in this category."</p>
        </Show>
        <div class="grid grid-cols-1 items-stretch gap-2 md:grid-cols-2 xl:gap-3">
            <For
                each=move || items.get()
                key=|(id, _): &(BaseItemId, Arc<ItemBase>)| id.clone()
                children=move |(id, base)| {
                    let discovery = discoveries.with_value(|entries| entries.get(&id).cloned());
                    view! { <AlmanacEntry base discovery /> }
                }
            />
        </div>
    }
}

fn excluded_category(category: ItemCategory) -> bool {
    matches!(
        category,
        ItemCategory::Remnant | ItemCategory::Eldritch | ItemCategory::Soul
    )
}

fn is_almanac_item(base: &ItemBase) -> bool {
    base.rarity == ItemRarity::Unique && !base.categories.iter().any(excluded_category)
}

fn entry_category(base: &ItemBase) -> Option<ItemCategory> {
    base.categories.iter().next_back()
}

fn entry_required_level(base: &ItemBase, discovery: Option<&UniqueDiscovery>) -> AreaLevel {
    discovery
        .and_then(|entry| entry.item_specs.as_ref())
        .map_or(base.min_area_level, |item| item.required_level)
}

#[component]
fn AlmanacEntry(base: Arc<ItemBase>, discovery: Option<UniqueDiscovery>) -> impl IntoView {
    let category = entry_category(&base);
    let required_level = entry_required_level(&base, discovery.as_ref());
    let is_revealed = discovery.is_some();
    let title = if is_revealed {
        base.name.clone()
    } else {
        "???".into()
    };
    let title_color = if is_revealed {
        name_color_rarity(ItemRarity::Unique)
    } else {
        "text-zinc-400"
    };
    let realm_first = discovery
        .as_ref()
        .and_then(|entry| entry.realm_first.as_ref());
    let found_in_realm = realm_first.is_some();
    let finder = realm_first.map(|first| first.character_name.clone());
    let discovered_at = realm_first.map(|first| {
        let date = format_datetime(first.unlocked_at);
        let datetime = first.unlocked_at.to_rfc3339();
        view! {
            <time class="max-w-1/2 shrink-0 break-words text-right text-zinc-400" datetime=datetime>
                {date}
            </time>
        }
    });
    let location = if found_in_realm {
        "Placeholder Area"
    } else {
        "Unknown"
    };
    let personal_item = discovery.and_then(|entry| entry.item_specs);
    let personally_unlocked = personal_item.is_some();

    view! {
        <MenuListRow class="h-full min-h-32 min-w-0" class:brightness-50=!found_in_realm>
            <article class="flex h-full min-h-32 gap-3 p-2 text-left xl:p-3">
                <div class="w-16 shrink-0 self-start xl:w-24">
                    {match personal_item {
                        Some(item) => {
                            view! { <ItemCard item_specs=Arc::new(item) keyboard_focus=true /> }
                                .into_any()
                        }
                        None => {
                            view! {
                                <ItemCardFrame rarity=ItemRarity::Normal>
                                    <MysteriousItemCard item_category=category compact=true />
                                </ItemCardFrame>
                            }
                                .into_any()
                        }
                    }}
                </div>
                <div class="flex min-w-0 flex-1 flex-col">
                    <div class="min-w-0">
                        <h2
                            class=format!(
                                "break-words font-display text-sm font-semibold leading-tight xl:text-base {title_color}",
                            )
                            class:opacity-75=is_revealed && !personally_unlocked
                        >
                            {title}
                        </h2>
                        <div class="flex min-h-4 flex-wrap gap-x-2 text-xs text-zinc-400 xl:min-h-5 xl:text-sm">
                            {category
                                .map(|category| {
                                    view! { <span>{item_category_str(category)}</span> }
                                })}
                        </div>
                        <div class="flex min-h-4 flex-wrap gap-x-2 text-xs text-zinc-400 xl:min-h-5 xl:text-sm">
                            <span>"Required level " {required_level}</span>
                        </div>
                        <div class="flex min-h-4 flex-wrap gap-x-2 text-xs text-zinc-400 xl:min-h-5 xl:text-sm">
                            "Location:" <span class:text-zinc-300=is_revealed>{location}</span>
                        </div>
                    </div>
                    <footer class="mt-auto flex items-end justify-between gap-2 pt-2 text-xs leading-tight text-zinc-400 xl:text-sm">
                        <p class="min-w-0 break-words">
                            {match finder {
                                Some(finder) => {
                                    view! {
                                        "First found by "
                                        <ALink
                                            underline=false
                                            href=format!("/view-character/{}", finder)
                                        >
                                            {finder}
                                        </ALink>
                                    }
                                        .into_any()
                                }
                                None => view! { "Not yet discovered" }.into_any(),
                            }}
                        </p>
                        {discovered_at}
                    </footer>
                </div>
            </article>
        </MenuListRow>
    }
}
