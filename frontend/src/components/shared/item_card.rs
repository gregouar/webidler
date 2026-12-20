use std::sync::Arc;

use leptos::{html::*, prelude::*};

use shared::data::{
    area::AreaLevel,
    item::{ItemCategory, ItemRarity, ItemSpecs},
};

use crate::{
    assets::img_asset,
    components::{
        data_context::DataContext,
        events::{EventsContext, Key},
        settings::{GraphicsQuality, SettingsContext},
        shared::tooltips::{ItemTooltip, item_tooltip::ComparableType},
        ui::tooltip::{DynamicTooltipContext, DynamicTooltipPosition, TooltipLongPress},
    },
};

#[component]
pub fn ItemCard(
    item_specs: Arc<ItemSpecs>,
    #[prop(default=None)] comparable_item_specs: Option<Arc<ItemSpecs>>,
    #[prop(default=DynamicTooltipPosition::Auto)] tooltip_position: DynamicTooltipPosition,
    #[prop(default=Signal::derive(|| AreaLevel::MAX))] power_level: Signal<AreaLevel>,
    #[prop(default = false)] can_sell: bool,
    #[prop(optional)] keyboard_focus: bool,
) -> impl IntoView {
    let settings: SettingsContext = expect_context();
    let data_context: DataContext = expect_context();

    let item_base = data_context.get_item_base(&item_specs);
    let icon_asset = img_asset(&item_base.icon);
    let item_name = item_specs.modifiers.name.clone();
    let rarity = item_specs.modifiers.rarity;

    let tooltip_context: DynamicTooltipContext = expect_context();
    let tooltip_id = RwSignal::new(0);
    let show_tooltip = move |show_affixes, compare: bool| {
        let item_specs = item_specs.clone();
        let comparable_item_specs = comparable_item_specs.clone();

        tooltip_id.set(tooltip_context.set_content(
            move || {
                let item_specs = item_specs.clone();
                let is_comparable = comparable_item_specs.is_some();
                view! {
                    <div class="flex items-start gap-1 xl:gap-2">
                        {comparable_item_specs
                            .as_ref()
                            .and_then(|comparable_item_specs| {
                                compare
                                    .then(|| {
                                        view! {
                                            <ItemTooltip
                                                item_specs=comparable_item_specs.clone()
                                                show_affixes
                                                comparable=ComparableType::Equipped
                                                power_level
                                            />
                                        }
                                    })
                            })}
                        <ItemTooltip
                            item_specs=item_specs
                            show_affixes
                            comparable=if is_comparable {
                                if compare {
                                    ComparableType::Compared
                                } else {
                                    ComparableType::Comparable
                                }
                            } else {
                                ComparableType::NotComparable
                            }
                            power_level
                            can_sell
                        />

                    </div>
                }
                .into_any()
            },
            tooltip_position,
        ));
    };
    let hide_tooltip = {
        move || {
            tooltip_context.hide(tooltip_id.get_untracked());
        }
    };

    // let node_ref = NodeRef::new();
    // let UseMouseInElementReturn { is_outside, .. } = use_mouse_in_element(node_ref);
    // let is_inside = Memo::new(move |_| !is_outside.get());

    let is_inside = RwSignal::new(false);
    let is_focused = RwSignal::new(false);

    let events_context: EventsContext = expect_context();

    Effect::new({
        let show_tooltip = show_tooltip.clone();
        let mut tooltip_in_use = false;
        move || {
            if is_inside.get() || is_focused.get() {
                tooltip_in_use = true;
                show_tooltip(
                    events_context.key_pressed(Key::Alt)
                        || settings.read_settings().always_display_affix_tiers,
                    events_context.key_pressed(Key::Ctrl)
                        || settings.read_settings().always_compare_items,
                );
            } else if tooltip_in_use {
                tooltip_in_use = false;
                hide_tooltip();
            }
        }
    });

    let long_press = TooltipLongPress::new(
        {
            let show_tooltip = show_tooltip.clone();
            move || show_tooltip(false, false)
        },
        hide_tooltip,
    );
    on_cleanup(move || long_press.cancel());

    view! {
        <ItemCardFrame rarity interactive=true
            on:touchstart=move |_| long_press.start()
            on:touchmove=move |_| long_press.cancel()
            on:touchend=move |_| long_press.cancel()
            on:touchcancel=move |_| long_press.cancel()
            attr:tabindex=keyboard_focus.then_some("0")
            on:focus=move |_| is_focused.set(keyboard_focus)
            on:blur=move |_| is_focused.set(false)
            on:contextmenu=move |ev| {
                ev.prevent_default();
            }
            on:pointerenter=move |ev| {
                if ev.pointer_type() == "mouse" {
                    is_inside.set(true);
                }
            }
            on:pointerleave=move |ev| {
                if ev.pointer_type() == "mouse" {
                    is_inside.set(false);
                }
            }
        >
            <img
                draggable="false"
                src=icon_asset
                alt=item_name
                class=move || {
                    format!(
                        "relative z-10 object-contain max-w-full max-h-full p-1 transition-transform duration-75 ease-out
                        group-hover:scale-[1.045] group-hover:brightness-110
                        group-active:scale-[0.96] group-active:brightness-95
                        {}",
                        if settings.uses_surface_effects() {
                            "xl:drop-shadow-[0px_6px_6px_black]"
                        } else {
                            ""
                        },
                    )
                }
            />
        </ItemCardFrame>
    }
}

#[component]
pub fn ItemCardFrame(
    rarity: ItemRarity,
    #[prop(optional)] interactive: bool,
    children: Children,
) -> impl IntoView {
    let settings = expect_context::<SettingsContext>();
    let (accent, inner_border, rarity_wash, rarity_core, frame_shine) = match rarity {
        ItemRarity::Normal => (
            "rgba(126, 112, 82, 0.28)",
            "rgba(214, 219, 229, 0.16)",
            "rgba(210, 215, 224, 0.06)",
            "rgba(255, 255, 255, 0.015)",
            "rgba(230, 230, 236, 0.22)",
        ),
        ItemRarity::Magic => (
            "rgba(126, 112, 82, 0.3)",
            "rgba(182, 219, 255, 0.24)",
            "rgba(75, 126, 235, 0.24)",
            "rgba(48, 86, 196, 0.2)",
            "rgba(144, 205, 255, 0.46)",
        ),
        ItemRarity::Rare => (
            "rgba(126, 112, 82, 0.32)",
            "rgba(255, 232, 160, 0.24)",
            "rgba(173, 124, 26, 0.28)",
            "rgba(108, 76, 8, 0.22)",
            "rgba(255, 226, 145, 0.52)",
        ),
        ItemRarity::Masterwork => (
            "rgba(126, 112, 82, 0.32)",
            "rgba(236, 204, 255, 0.24)",
            "rgba(143, 78, 220, 0.28)",
            "rgba(90, 44, 150, 0.22)",
            "rgba(228, 183, 255, 0.48)",
        ),
        ItemRarity::Unique => (
            "rgba(126, 112, 82, 0.34)",
            "rgba(255, 226, 186, 0.24)",
            "rgba(188, 72, 28, 0.38)",
            "rgba(114, 18, 8, 0.34)",
            "rgba(255, 170, 116, 0.56)",
        ),
    };

    view! {
        <div
            class=move || {
                format!(
                    "relative group flex items-center justify-center w-full aspect-[2/3] overflow-clip
                    rounded-[4px] xl:rounded-[6px] border {} {} {}",
                    match settings.graphics_quality() {
                        GraphicsQuality::High => "border-[#6c5329]/85",
                        GraphicsQuality::Medium => "border-[#665131]/85",
                        GraphicsQuality::Low => "border-[#5c4a2e]/85",
                    },
                    match settings.graphics_quality() {
                        GraphicsQuality::High => {
                            "bg-[linear-gradient(180deg,var(--item-rarity-wash),transparent_44%),linear-gradient(180deg,var(--item-rarity-core),rgba(0,0,0,0.12)_48%),linear-gradient(135deg,rgba(46,44,50,0.96),rgba(18,18,22,1))]"
                        }
                        GraphicsQuality::Medium => {
                            "bg-[linear-gradient(180deg,var(--item-rarity-wash),transparent_46%),linear-gradient(180deg,var(--item-rarity-core),rgba(0,0,0,0.1)_50%),linear-gradient(135deg,rgba(42,40,46,0.96),rgba(18,18,22,1))]"
                        }
                        GraphicsQuality::Low => {
                            "bg-[linear-gradient(180deg,var(--item-rarity-wash),transparent_48%),linear-gradient(180deg,var(--item-rarity-core),rgba(0,0,0,0.08)_52%),linear-gradient(135deg,rgba(39,38,43,0.98),rgba(19,19,23,1))]"
                        }
                    },
                    if settings.uses_heavy_effects() {
                        "shadow-[0_3px_7px_rgba(0,0,0,0.3),0_1px_0_rgba(26,17,10,0.88),inset_0_1px_0_rgba(240,215,159,0.14),inset_0_-1px_0_rgba(0,0,0,0.38)]"
                    } else {
                        ""
                    },
                )
            }
            class:cursor-pointer=interactive
            style=format!(
                "--item-rarity-wash: {};
                --item-rarity-core: {};",
                rarity_wash,
                rarity_core,
            )
        >
            <div
                class="pointer-events-none absolute inset-[1px] rounded-[3px] xl:rounded-[5px]"
                style=move || {
                    match settings.graphics_quality() {
                        GraphicsQuality::High => {
                            format!(
                                "border: 1px solid {};
                            box-shadow: inset 0 0 0 1px {}, inset 0 8px 12px rgba(255,255,255,0.02), inset 0 -12px 16px rgba(0,0,0,0.22);",
                                accent,
                                inner_border,
                            )
                        }
                        GraphicsQuality::Medium => {
                            format!(
                                "border: 1px solid {};
                            box-shadow: inset 0 0 0 1px {};",
                                accent,
                                inner_border,
                            )
                        }
                        GraphicsQuality::Low => {
                            format!(
                                "border: 1px solid {};
                            box-shadow: inset 0 0 0 1px {};",
                                accent,
                                inner_border,
                            )
                        }
                    }
                }
            ></div>
            <Show when=move || settings.graphics_quality() != GraphicsQuality::Low>
                <span
                    class="pointer-events-none absolute left-[5px] right-[5px] top-[1px] h-px"
                    style=format!(
                        "background: linear-gradient(90deg, transparent, {}, transparent);",
                        frame_shine,
                    )
                ></span>
            </Show>
            {children()}
        </div>
    }
}

#[component]
pub fn MysteriousItemCard(
    item_category: Option<ItemCategory>,
    #[prop(optional)] compact: bool,
) -> impl IntoView {
    view! {
        <div class="relative aspect-[2/3] w-full min-w-0">
                <img
                    draggable="false"
                    src=img_asset(mysterious_item_icon(item_category))
                    alt=""
                    class="absolute sepia-70 brightness-70 inset-0 h-full w-full object-contain p-1 opacity-80 transition-opacity duration-150 group-hover:opacity-100 xl:p-2"
                />
                <div
                    aria-hidden="true"
                    class="pointer-events-none absolute inset-0 flex items-center justify-center"
                >
                    <span
                        class="relative font-display font-bold text-black/50 [-webkit-text-stroke:1px_rgba(254,243,199,0.35)] [text-shadow:0_4px_4px_rgba(0,0,0,0.95),0_0_12px_rgba(245,158,11,0.4)] xl:text-8xl"
                        class:text-5xl=compact
                        class:text-7xl=!compact
                    >
                        "?"
                    </span>
                </div>
        </div>
    }
}

fn mysterious_item_icon(item_category: Option<ItemCategory>) -> &'static str {
    use ItemCategory::*;

    match item_category {
        None => "ui/gamble/any_item.webp",
        Some(MeleeWeapon1H | AttackWeapon | MeleeWeapon) => "ui/gamble/melee_weapon_1h.webp",
        Some(MeleeWeapon2H) => "ui/gamble/melee_weapon_2h.webp",
        Some(RangedWeapon) => "ui/gamble/ranged_weapon.webp",
        Some(SpellWeapon) => "ui/gamble/spell_weapon.webp",
        Some(Shield) => "ui/gamble/shield.webp",
        Some(Focus) => "ui/gamble/focus.webp",
        Some(Helmet) => "ui/gamble/helmet.webp",
        Some(Body | Armor) => "ui/gamble/body.webp",
        Some(Gloves) => "ui/gamble/gloves.webp",
        Some(Boots) => "ui/gamble/boots.webp",
        Some(Accessory | Cloak) => "ui/gamble/accessory.webp",
        Some(Amulet) => "ui/gamble/amulet.webp",
        Some(Ring | Jewelry) => "ui/gamble/ring.webp",
        Some(Map) => "ui/gamble/edict.webp",
        Some(Rune | Soul | Eldritch | Remnant) => "ui/gamble/any_item.webp",
    }
}
