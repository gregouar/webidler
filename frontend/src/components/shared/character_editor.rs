use indexmap::IndexMap;
use leptos::{html::*, prelude::*, task::spawn_local};
use shared::{
    data::{
        cosmetics::{CharacterCosmetics, CosmeticType},
        user::{UserCharacterId, UserId, UserUnlocks},
    },
    http::client::{CreateCharacterRequest, UpdateCharacterRequest},
    types::Username,
};

use crate::{
    assets::img_asset,
    components::{
        backend_client::BackendClient,
        data_context::DataContext,
        ui::{
            buttons::{MenuButton, MenuButtonRed},
            card::{CardInset, CardTitle, MenuCard},
            checkbox::Checkbox,
            dropdown::DropdownMenu,
            input::ValidatedInput,
            menu_panel::MenuPanel,
            toast::{ToastVariant, Toasts, show_toast},
            tooltip::HelpTooltip,
        },
    },
};

#[component]
pub fn CharacterEditor(
    open: RwSignal<bool>,
    user_id: UserId,
    on_saved: Callback<Option<UpdateCharacterRequest>>,
    selected_character_id: RwSignal<Option<UserCharacterId>>,
    selected_character_name: RwSignal<Option<Username>>,
    selected_character_portrait: RwSignal<Option<String>>,
    selected_character_title: RwSignal<Option<String>>,
    selected_character_badge: RwSignal<Option<String>>,
    user_unlocks: RwSignal<UserUnlocks>,
) -> impl IntoView {
    let processing = RwSignal::new(false);
    let is_ssf_character = RwSignal::new(false);
    let is_legacy_character = RwSignal::new(false);

    Effect::new(move |_| {
        if open.get() && selected_character_id.get().is_none() {
            is_ssf_character.set(false);
            is_legacy_character.set(false);
            selected_character_title.set(None);
            selected_character_badge.set(None);
        }
    });

    let disable_submit = Signal::derive(move || {
        processing.get()
            || selected_character_name.read().is_none()
            || selected_character_portrait.read().is_none()
    });

    let on_submit = {
        let toaster = expect_context::<Toasts>();
        let backend = expect_context::<BackendClient>();

        move |_| {
            if disable_submit.get() {
                return;
            }

            processing.set(true);
            spawn_local({
                async move {
                    let name = selected_character_name.get_untracked().unwrap();
                    let portrait = selected_character_portrait.get_untracked().unwrap();
                    let result = match selected_character_id.get_untracked() {
                        Some(character_id) => {
                            let request = UpdateCharacterRequest {
                                name,
                                portrait,
                                cosmetics: CharacterCosmetics {
                                    title: selected_character_title.get_untracked(),
                                    badge: selected_character_badge.get_untracked(),
                                },
                            };
                            backend
                                .post_update_character(&character_id, &request)
                                .await
                                .map(|_| Some(request))
                                .map_err(|e| format!("Character edit error: {e}"))
                        }
                        None => backend
                            .post_create_character(
                                &user_id,
                                &CreateCharacterRequest {
                                    name,
                                    portrait,
                                    is_ssf: is_ssf_character.get_untracked(),
                                    legacy: is_legacy_character.get_untracked(),
                                },
                            )
                            .await
                            .map(|_| None)
                            .map_err(|e| format!("Character creation error: {e}")),
                    };
                    if processing.try_set(false).is_some() {
                        return;
                    }
                    match result {
                        Ok(update) => {
                            open.try_set(false);
                            on_saved.try_run(update);
                        }
                        Err(error) => show_toast(toaster, error, ToastVariant::Error),
                    }
                }
            });
        }
    };

    let data_context = expect_context::<DataContext>();
    let cosmetic_options = Memo::new(move |_| {
        let unlocked = &user_unlocks.read().cosmetics;
        let mut portraits = Vec::new();
        let mut titles = IndexMap::from([(None, "None".to_string())]);
        let mut badges = IndexMap::from([(None, "None".to_string())]);
        for (id, cosmetic) in data_context.cosmetics_specs.read().iter() {
            let is_unlocked = unlocked.contains(id);
            match cosmetic {
                CosmeticType::Portrait(specs) if !specs.locked || is_unlocked => {
                    portraits.push(id.clone());
                }
                CosmeticType::Title(title) if is_unlocked => {
                    titles.insert(Some(id.clone()), title.clone());
                }
                CosmeticType::Badge(badge) if is_unlocked => {
                    badges.insert(Some(id.clone()), badge.name.clone());
                }
                _ => {}
            }
        }
        (portraits, titles, badges)
    });

    view! {
        <MenuPanel open=open w_full=false h_full=false class:items-center>
            <MenuCard class="w-xl max-w-[calc(100vw-1rem)] mx-auto">
                <CardTitle>
                    {move || match selected_character_id.read().is_some() {
                        true => "Edit Character",
                        false => "Create Character",
                    }}
                </CardTitle>

                <CardInset class="h-fit">
                    <ValidatedInput
                        id="name"
                        label="Character Name"
                        input_type="text"
                        bind=selected_character_name
                        placeholder="Enter a name"
                    />
                </CardInset>

                <Show when=move || selected_character_id.read().is_none()>
                    <CardInset class="h-fit overflow-visible!">
                        <div class="flex gap-2 justify-between">
                            <div class="flex items-center gap-2">
                                <label
                                    for="character-realm"
                                    class="text-sm font-medium text-zinc-400"
                                >
                                    "Realm:"
                                </label>
                                <DropdownMenu
                                    id="character-realm"
                                    options=IndexMap::from([
                                        (false, "Standard".to_string()),
                                        (true, "Legacy".to_string()),
                                    ])
                                    chosen_option=is_legacy_character
                                    width_class="w-40"
                                />

                                <HelpTooltip text="Legacy: this character plays in the permanent Legacy realm, with a separate economy and leaderboards." />
                            </div>

                            <div class="flex items-center gap-2">
                                <Checkbox
                                    label="SSF Character".to_string()
                                    checked=Signal::derive(move || is_ssf_character.get())
                                    on_change=move |checked| {
                                        is_ssf_character.set(checked);
                                    }
                                />

                                <HelpTooltip text="Solo Self Found: this character cannot trade items with other players and plays in an isolated economy." />
                            </div>
                        </div>
                    </CardInset>
                </Show>

                <CardInset class="flex-1 min-h-0">
                    <Show when=move || selected_character_id.read().is_some()>
                        <div class="grid grid-cols-1 gap-3 text-left xl:grid-cols-2 my-1 text-center">
                            <div class="flex flex-col gap-1.5">
                                <span class="text-sm font-medium text-zinc-400">"Title"</span>
                                {move || {
                                    view! {
                                        <DropdownMenu
                                            options=cosmetic_options.read().1.clone()
                                            chosen_option=selected_character_title
                                            missing_text="-"
                                            width_class="w-full"
                                        />
                                    }
                                }}
                            </div>
                            <div class="flex flex-col gap-1.5">
                                <span class="text-sm font-medium text-zinc-400">"Badge"</span>
                                {move || {
                                    view! {
                                        <DropdownMenu
                                            options=cosmetic_options.read().2.clone()
                                            chosen_option=selected_character_badge
                                            missing_text="-"
                                            width_class="w-full"
                                        />
                                    }
                                }}
                            </div>
                        </div>
                    </Show>
                    <span class="block text-sm font-medium text-zinc-400">"Choose a Portrait"</span>
                    <div class="grid grid-cols-4 gap-1 xl:gap-2">
                        <For
                            each=move || cosmetic_options.read().0.clone()
                            key=|src| src.clone()
                            children=move |src: String| {
                                let image = data_context
                                    .cosmetics_specs
                                    .read_untracked()
                                    .get(&src)
                                    .and_then(|cosmetic| match cosmetic {
                                        CosmeticType::Portrait(specs) => Some(specs.image.clone()),
                                        _ => None,
                                    })
                                    .unwrap_or_else(|| src.clone());
                                let selected_src = src.clone();
                                let clicked_src = src.clone();
                                let is_selected = Signal::derive(move || {
                                    selected_character_portrait
                                        .get()
                                        .map(|portrait| portrait == selected_src)
                                        .unwrap_or_default()
                                });
                                view! {
                                    <div
                                        class="relative aspect-square rounded-lg
                                        overflow-clip border-2 cursor-pointer
                                        transition hover:scale-105 active:scale-95"
                                        style=format!(
                                            "background-image: url('{}');",
                                            img_asset("ui/paper_background.webp"),
                                        )
                                        class:border-amber-400=move || is_selected.get()
                                        class:border-transparent=move || !is_selected.get()
                                        class:brightness-30=move || !is_selected.get()
                                        on:click=move |_| {
                                            selected_character_portrait.set(Some(clicked_src.clone()));
                                        }
                                    >
                                        <img
                                            draggable="false"
                                            src=img_asset(&image)
                                            alt="Portrait"
                                            class="object-cover"
                                        />
                                    </div>
                                }
                            }
                        />
                    </div>
                </CardInset>

                <div class="flex justify-between px-4">
                    <MenuButtonRed on:click=move |_| { open.set(false) }>"Cancel"</MenuButtonRed>
                    <MenuButton on:click=on_submit disabled=disable_submit>
                        "Confirm"
                    </MenuButton>
                </div>
            </MenuCard>
        </MenuPanel>
    }
}
