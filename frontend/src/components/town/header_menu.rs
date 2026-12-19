use leptos::{html::*, prelude::*};
use shared::data::{passive::PassiveNodeId, temple::BenedictionEffect};

use crate::components::{
    chat::chat_context::ChatContext,
    data_context::DataContext,
    events::{EventsContext, Key},
    icons::header_icons::{
        AchievementsIcon, AlmanacIcon, ForgeIcon, InventoryIcon, MarketIcon, PassivesIcon,
        PetsIcon, SkillsIcon, StashIcon, TempleIcon,
    },
    shared::{
        achievements::are_rewards_available,
        inventory::InventoryEquipFilter,
        resources::{GemsCounter, GoldCounter, ShardsCounter},
    },
    town::{TownContext, panels::temple},
    ui::{
        buttons::MenuButton,
        fullscreen::FullscreenButton,
        header::BaseHeaderMenu,
        tutorial_popup::{TutorialPopup, TutorialPopupPosition},
        wiki::WikiButton,
    },
};

const LUCKY_START_NODE_ID: PassiveNodeId = uuid::uuid!("853715cd-ce16-4b22-96cb-ba6d2d83e3e7");

#[component]
pub fn HeaderMenu() -> impl IntoView {
    let town_context: TownContext = expect_context();
    let data_context: DataContext = expect_context();
    let chat_context: ChatContext = expect_context();
    let events_context: EventsContext = expect_context();

    let show_ascension_tutorial = Signal::derive(move || {
        town_context.character.read().resource_shards.get() >= 1.0
            && town_context
                .passives_tree_ascension
                .read()
                .ascended_nodes
                .values()
                .all(|level| *level == 0)
            && !town_context.open_ascend.get()
    });
    let show_temple_tutorial = Signal::derive(move || {
        town_context.character.read().resource_gold.get() >= 100.0
            && !has_bought_extra_skill_slot(town_context, data_context)
            && !town_context.open_temple.get()
            && !town_context.open_ascend.get()
            && !show_ascension_tutorial.get()
    });
    let show_skill_mastery_tutorial = Signal::derive(move || {
        has_first_unspent_mastery_point(town_context, data_context)
            && !town_context.open_skill_masteries.get()
            && !town_context.open_temple.get()
            && !town_context.open_ascend.get()
            && !show_ascension_tutorial.get()
            && !show_temple_tutorial.get()
    });
    let favorite_skill_has_unspent_mastery_points = Signal::derive(move || {
        let mastery_specs = data_context.skill_mastery_specs.read();
        let skill_masteries = town_context.player_skill_masteries.read();

        skill_masteries.favorite_skills.iter().any(|skill_id| {
            let Some(mastery) = skill_masteries.masteries.get(skill_id) else {
                return false;
            };
            let Some(specs) = mastery_specs.get(skill_id) else {
                return false;
            };

            let spent_points = mastery
                .upgrades_bought
                .iter()
                .filter_map(|(upgrade_id, upgrade_level)| {
                    specs
                        .upgrades
                        .get(upgrade_id)
                        .map(|upgrade| upgrade.compute_cost(*upgrade_level))
                })
                .sum::<u64>();

            u64::from(mastery.level(specs.max_level)) > spent_points
        })
    });

    let gold = Signal::derive(move || town_context.character.read().resource_gold.get());
    let gems = Signal::derive(move || town_context.character.read().resource_gems.get());
    let shards = Signal::derive(move || town_context.character.read().resource_shards.get());
    let can_upgrade_lucky_start = Signal::derive(move || {
        let tree = data_context.passives_tree_specs.read();
        let Some(node) = tree.nodes.get(&LUCKY_START_NODE_ID) else {
            return false;
        };
        let level = town_context
            .passives_tree_ascension
            .read()
            .ascended_nodes
            .get(&LUCKY_START_NODE_ID)
            .copied()
            .unwrap_or_default();

        level < node.max_upgrade_level.unwrap_or(u8::MAX)
            && shards.get() >= f64::from(node.next_ascend_cost(level))
    });

    let navigate_quit = {
        let navigate = leptos_router::hooks::use_navigate();
        move |_| {
            navigate("/user-dashboard", Default::default());
        }
    };

    let disable_panels = Signal::derive(move || town_context.character.read().power_level == 0);
    let disable_trade = Signal::derive(move || town_context.character.read().is_ssf);

    let switch_panel = move |open_signal: RwSignal<bool>| {
        if town_context.open_inventory.get_untracked() && open_signal.get_untracked() {
            town_context.open_inventory.set(false);
            return;
        }

        let open_value = !open_signal.get_untracked();
        town_context.open_inventory.set(false);
        town_context.open_stash.set(false);
        town_context.open_ascend.set(false);
        town_context.open_market.set(false);
        town_context.open_forge.set(false);
        town_context.open_temple.set(false);
        town_context.open_skill_masteries.set(false);
        town_context.open_skill_mastery_details.set(false);
        town_context.open_achievements.set(false);
        town_context.open_almanac.set(false);
        town_context.open_pets.set(false);
        open_signal.set(open_value);
    };

    let open_inventory = move || {
        town_context
            .open_inventory
            .set(!town_context.open_inventory.get_untracked());
        town_context.equip_filter.set(InventoryEquipFilter::Slot);

        town_context.open_ascend.set(false);
        town_context.open_temple.set(false);
        town_context.open_skill_masteries.set(false);
        town_context.open_skill_mastery_details.set(false);
        town_context.open_achievements.set(false);
        town_context.open_almanac.set(false);
        town_context.open_pets.set(false);
    };

    Effect::new(move || {
        if events_context.key_pressed(Key::Character('i')) {
            open_inventory()
        }
    });

    let open_stash = move || {
        switch_panel(town_context.open_stash);
    };

    Effect::new(move || {
        if events_context.key_pressed(Key::Character('s')) {
            open_stash()
        }
    });

    let open_market = move || {
        switch_panel(town_context.open_market);
    };

    Effect::new(move || {
        if events_context.key_pressed(Key::Character('m')) {
            open_market()
        }
    });

    let open_forge = move || {
        switch_panel(town_context.open_forge);
    };

    Effect::new(move || {
        if events_context.key_pressed(Key::Character('r')) {
            open_forge()
        }
    });

    let open_ascend = move || {
        switch_panel(town_context.open_ascend);
    };

    Effect::new(move || {
        if events_context.key_pressed(Key::Character('p')) {
            open_ascend()
        }
    });

    let open_temple = move || {
        switch_panel(town_context.open_temple);
    };

    Effect::new(move || {
        if events_context.key_pressed(Key::Character('t')) {
            open_temple()
        }
    });

    let open_skill_masteries = move || {
        switch_panel(town_context.open_skill_masteries);
    };

    view! {
        <BaseHeaderMenu>
            <div class="flex justify-start space-x-1 xl:space-x-2">
                <FullscreenButton />
                <MenuButton on:click=move |_| {
                    town_context.open_settings.set(!town_context.open_settings.get_untracked())
                }>"⚙"</MenuButton>
                <MenuButton
                    class:hidden
                    class:xl:inline
                    on:click=move |_| {
                        chat_context.opened.set(!chat_context.opened.get_untracked())
                    }
                >
                    "🗪"
                </MenuButton>
                <MenuButton
                    title="Almanac"
                    on:click=move |_| switch_panel(town_context.open_almanac)
                >
                    <AlmanacIcon />
                </MenuButton>
                <WikiButton />
            </div>
            <div class="flex-1 flex justify-around items-center">
                <GoldCounter value=gold w_full=true />
                <GemsCounter value=gems w_full=true />
                // <BannersCounter value=gems w_full=true />
                <ShardsCounter value=shards w_full=true />
            </div>
            <div class="flex justify-end space-x-1 xl:space-x-2">
                <MenuButton
                    title="Inventory"
                    on:click=move |_| open_inventory()
                    disabled=disable_panels
                >
                    <InventoryIcon />
                // <span class="inline xl:hidden">"Inv."</span>
                // <span class="hidden xl:inline font-variant:small-caps">"Inventory"</span>
                </MenuButton>
                <MenuButton title="Stashes" on:click=move |_| open_stash() disabled=disable_panels>
                    <StashIcon />
                </MenuButton>
                {move || {
                    (!disable_trade.get())
                        .then(|| {
                            view! {
                                <MenuButton
                                    title="Market"
                                    on:click=move |_| open_market()
                                    disabled=disable_panels
                                >
                                    <MarketIcon class:text-amber-300=move || {
                                        town_context.market_stash.read().resource_gems.get() > 0.0
                                    } />
                                </MenuButton>
                            }
                        })
                }}
                <MenuButton title="Forge" on:click=move |_| open_forge() disabled=disable_panels>
                    <ForgeIcon />
                </MenuButton>
                <TutorialPopup
                    show=show_ascension_tutorial
                    position=TutorialPopupPosition::BelowRight
                    message="Spend a Power Shard to permanently Ascend a passive node."
                >
                    <MenuButton
                        title="Passives"
                        on:click=move |_| open_ascend()
                        disabled=disable_panels
                    >
                        <PassivesIcon class:text-amber-300=move || can_upgrade_lucky_start.get() />
                    // <span class="inline xl:hidden">"Pas"</span>
                    // <span class="hidden xl:inline font-variant:small-caps">"Passives"</span>
                    </MenuButton>
                </TutorialPopup>
                <TutorialPopup
                    show=show_temple_tutorial
                    position=TutorialPopupPosition::BelowRight
                    message="Buy a Skill Slot to use another skill during Grinds."
                >
                    <MenuButton
                        title="Temple"
                        on:click=move |_| open_temple()
                        disabled=disable_panels
                    >
                        <TempleIcon class:text-amber-300=move || {
                            temple::are_benedictions_available()
                        } />
                    </MenuButton>
                </TutorialPopup>
                <TutorialPopup
                    show=show_skill_mastery_tutorial
                    position=TutorialPopupPosition::BelowRight
                    message="Open Skills to spend your Skill Mastery Point on an upgrade."
                >
                    <MenuButton
                        title="Skills"
                        on:click=move |_| open_skill_masteries()
                        disabled=move || {
                            disable_panels.get()
                                || town_context.player_skill_masteries.read().masteries.is_empty()
                        }
                    >
                        <SkillsIcon class:text-amber-300=move || {
                            favorite_skill_has_unspent_mastery_points.get()
                        } />
                    </MenuButton>
                </TutorialPopup>
                <MenuButton
                    title="Pets"
                    on:click=move |_| { switch_panel(town_context.open_pets) }
                    disabled=move || {
                        !data_context
                            .pets_specs
                            .read()
                            .keys()
                            .any(|id| { town_context.user_unlocks.read().pets.contains(id) })
                    }
                >
                    <PetsIcon />
                </MenuButton>
                <MenuButton
                    title="Achievements"
                    on:click=move |_| { switch_panel(town_context.open_achievements) }
                >
                    <AchievementsIcon class:text-amber-300=move || are_rewards_available(
                        town_context.user_unlocks,
                        Some(town_context.achievements),
                    ) />
                // <span class="inline xl:hidden">"Ach."</span>
                // <span class="hidden xl:inline">"Achievements"</span>
                </MenuButton>
                <MenuButton on:click=navigate_quit>"Back"</MenuButton>
            </div>
        </BaseHeaderMenu>
    }
}

fn has_bought_extra_skill_slot(town_context: TownContext, data_context: DataContext) -> bool {
    let benedictions_specs = data_context.benedictions_specs.read();
    town_context
        .player_benedictions
        .read()
        .categories
        .iter()
        .any(|(category_id, player_category)| {
            let Some(category_specs) = benedictions_specs.get(category_id) else {
                return false;
            };

            player_category
                .purchased_benedictions
                .iter()
                .any(|(benediction_id, level)| {
                    level.into_inner() > 0
                        && category_specs.benedictions.get(benediction_id).is_some_and(
                            |benediction| benediction.effect == BenedictionEffect::SkillSlots,
                        )
                })
        })
}

fn has_first_unspent_mastery_point(town_context: TownContext, data_context: DataContext) -> bool {
    let mastery_specs = data_context.skill_mastery_specs.read();
    let skill_masteries = town_context.player_skill_masteries.read();
    let no_points_spent = skill_masteries.masteries.values().all(|mastery| {
        mastery
            .upgrades_bought
            .values()
            .all(|upgrade_level| *upgrade_level == 0)
    });

    no_points_spent
        && skill_masteries.masteries.iter().any(|(skill_id, mastery)| {
            mastery_specs
                .get(skill_id)
                .is_some_and(|specs| mastery.level(specs.max_level) >= 1)
        })
}
