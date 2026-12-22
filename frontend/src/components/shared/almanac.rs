use std::sync::Arc;

use leptos::{html::*, prelude::*};
use shared::{
    data::{
        item::{BaseItemId, ItemCategory, ItemRarity, ItemSpecs},
        realms::Realm,
        user::UserUnlocks,
    },
    http::server::{ItemUniqueCollection, RealmUniqueDiscovery, RealmUniquesCollection},
    types::ItemName,
};
use strum::IntoEnumIterator;

use crate::components::{
    backend_client::{BackendClient, BackendError},
    data_context::DataContext,
    shared::{
        inventory::loot_filter_category_to_str,
        item_card::{ItemCard, ItemCardFrame, MysteriousItemCard},
        item_filters::item_name_options_from_names,
        realm_tabs::RealmTabs,
        tooltips::item_tooltip::{item_category_str, name_color_rarity},
    },
    ui::{
        ALink,
        card::{CardHeader, CardInset, MenuCard},
        dropdown::{DropdownMenu, SearchableDropdownMenu},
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
    let item_name = RwSignal::new(None::<ItemName>);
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
    let collection_unlocks = LocalResource::new(move || {
        let is_open = open.get();
        async move {
            if !is_open {
                return None;
            }
            let response = async {
                data_context.load_data(backend).await?;
                let account = backend.get_account_user_unlocks().await?;
                let realm_discoveries = backend.get_realm_uniques_collection().await?;
                Ok::<_, BackendError>((Arc::new(account.user_unlocks), Arc::new(realm_discoveries)))
            }
            .await;
            Some(response)
        }
    });
    let name_options = Memo::new(move |_| {
        let response = collection_unlocks.read();
        let Some(Some(Ok((user_unlocks, realm_discoveries)))) = &*response else {
            return item_name_options_from_names(std::iter::empty());
        };
        let realm = active_realm.get();
        let personal = user_unlocks.uniques_collection.get(&realm);
        let realm_firsts = realm_discoveries.get(&realm);
        let category = category.get();
        item_name_options_from_names(
            data_context
                .item_uniques_collection
                .read()
                .iter()
                .filter(|(id, item)| {
                    matches_almanac_category(item, category)
                        && (personal.is_some_and(|items| items.contains_key(*id))
                            || realm_firsts.is_some_and(|items| items.contains_key(*id)))
                })
                .map(|(_, item)| item.item_specs.modifiers.name.clone()),
        )
    });
    Effect::new(move || {
        if !name_options.read().contains_key(&item_name.get()) {
            item_name.set(None);
        }
    });
    let progress = Memo::new(move |_| {
        let response = collection_unlocks.read();
        let Some(Some(Ok((user_unlocks, _)))) = &*response else {
            return None;
        };
        let realm = active_realm.get();
        let personal = user_unlocks.uniques_collection.get(&realm);
        Some(
            data_context
                .item_uniques_collection
                .read()
                .iter()
                .filter(|(_, item)| is_almanac_item(item))
                .fold((0, 0), |(unlocked, total), (id, _)| {
                    let discovered = personal.is_some_and(|items| items.contains_key(id));
                    (unlocked + usize::from(discovered), total + 1)
                }),
        )
    });

    view! {
        <MenuPanel open w_full=false>
            <MenuCard class="h-full w-[92vw] max-w-5xl">
                <CardHeader title="Almanac" on_close=move || open.set(false)>
                    <div class="mx-2 flex min-w-0 flex-1 flex-wrap items-center gap-1 xl:mx-4 xl:gap-2">
                        <DropdownMenu
                            id="almanac-category"
                            options=category_options.get_value()
                            chosen_option=category
                            width_class="min-w-0 w-28 sm:w-48"
                        />
                        {move || {
                            view! {
                                <SearchableDropdownMenu
                                    options=name_options.get()
                                    chosen_option=item_name
                                    width_class="min-w-0 w-32 sm:w-56"
                                />
                            }
                        }}
                    </div>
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
                            match collection_unlocks.await {
                                Some(Ok((user_unlocks, realm_discoveries))) => {
                                    view! {
                                        <AlmanacEntries
                                            user_unlocks
                                            realm_discoveries
                                            realm=active_realm
                                            category
                                            item_name
                                        />
                                    }
                                        .into_any()
                                }
                                Some(Err(_)) => {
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
    user_unlocks: Arc<UserUnlocks>,
    realm_discoveries: Arc<RealmUniquesCollection>,
    realm: Signal<Realm>,
    category: RwSignal<Option<ItemCategory>>,
    item_name: RwSignal<Option<ItemName>>,
) -> impl IntoView {
    let data_context = expect_context::<DataContext>();
    let unlocks = StoredValue::new((user_unlocks, realm_discoveries));
    let items = Memo::new(move |_| {
        let category = category.get();
        let item_name = item_name.read();
        let mut items: Vec<_> = data_context
            .item_uniques_collection
            .read()
            .iter()
            .filter(|(_, item)| {
                matches_almanac_category(item, category)
                    && item_name
                        .as_ref()
                        .is_none_or(|name| name.as_str() == item.item_specs.modifiers.name.as_str())
            })
            .map(|(id, item)| (id.clone(), Arc::clone(item)))
            .collect();
        items.sort_unstable_by(|(left_id, left), (right_id, right)| {
            entry_category(&left.item_specs)
                .cmp(&entry_category(&right.item_specs))
                .then_with(|| {
                    left.item_specs
                        .required_level
                        .cmp(&right.item_specs.required_level)
                })
                .then_with(|| left_id.cmp(right_id))
        });
        items
    });

    view! {
        <Show when=move || items.read().is_empty()>
            <p role="status">"No unique items match these filters."</p>
        </Show>
        <div class="grid grid-cols-1 items-stretch gap-2 md:grid-cols-2 xl:gap-3">
            <For
                each=move || {
                    let realm = realm.get();
                    items.get().into_iter().map(move |(id, item)| (realm, id, item))
                }
                key=|(realm, id, _): &(Realm, BaseItemId, Arc<ItemUniqueCollection>)| (
                    *realm,
                    id.clone(),
                )
                children=move |(realm, id, item)| {
                    let (personally_unlocked, realm_first) = unlocks
                        .with_value(|(user_unlocks, realm_discoveries)| {
                            let personally_unlocked = user_unlocks
                                .uniques_collection
                                .get(&realm)
                                .is_some_and(|items| items.contains_key(&id));
                            let realm_first = realm_discoveries
                                .get(&realm)
                                .and_then(|items| items.get(&id))
                                .cloned();
                            (personally_unlocked, realm_first)
                        });
                    view! { <AlmanacEntry item personally_unlocked realm_first /> }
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

fn is_almanac_item(item: &ItemUniqueCollection) -> bool {
    !item.item_specs.categories.iter().any(excluded_category)
}

fn matches_almanac_category(item: &ItemUniqueCollection, category: Option<ItemCategory>) -> bool {
    is_almanac_item(item)
        && category.is_none_or(|category| item.item_specs.categories.contains(category))
}

fn entry_category(item_specs: &ItemSpecs) -> Option<ItemCategory> {
    item_specs
        .categories
        .iter()
        .filter(|category| *category != ItemCategory::Cloak)
        .next_back()
}

#[component]
fn AlmanacEntry(
    item: Arc<ItemUniqueCollection>,
    personally_unlocked: bool,
    realm_first: Option<RealmUniqueDiscovery>,
) -> impl IntoView {
    let data_context = expect_context::<DataContext>();
    let category = entry_category(&item.item_specs);
    let required_level = item.item_specs.required_level;
    let found_in_realm = realm_first.is_some();
    let is_revealed = found_in_realm || personally_unlocked;
    let title = if is_revealed {
        item.item_specs.modifiers.name.clone()
    } else {
        "???".into()
    };
    let title_color = if is_revealed {
        name_color_rarity(ItemRarity::Unique)
    } else {
        "text-zinc-400"
    };
    let realm_first = realm_first.as_ref();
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
    let location = item
        .area_id
        .as_ref()
        .filter(|_| is_revealed)
        .and_then(|area_id| {
            data_context
                .areas_specs
                .with_untracked(|areas| areas.get(area_id).map(|area| area.name.clone()))
        });
    let (location_type, location) = match location {
        Some(location) if item.unique_area => ("Unique Edict:", location),
        Some(location) if item.boss_only => ("Boss Drop:", location),
        Some(location) => ("Favorite Grind:", location),
        None => ("Location:", "Unknown".into()),
    };
    let personal_item = personally_unlocked.then(|| Arc::new(item.item_specs.clone()));

    view! {
        <MenuListRow class="h-full min-h-32 min-w-0" class:brightness-50=!is_revealed>
            <article class="flex h-full min-h-32 gap-3 p-2 text-left xl:p-3">
                <div class="w-16 shrink-0 self-start xl:w-24">
                    {match personal_item {
                        Some(item) => {
                            view! { <ItemCard item_specs=item keyboard_focus=true /> }.into_any()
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
                            {is_revealed
                                .then(|| {
                                    view! {
                                        {location_type}
                                        <span class:text-zinc-300=is_revealed>{location}</span>
                                    }
                                })}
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
