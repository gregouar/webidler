use std::sync::Arc;
use std::time::Duration;

use leptos::{
    ev,
    html::{Div, Span},
    portal::Portal,
    prelude::*,
    web_sys,
};
use leptos_use_mouse::use_mouse;
use leptos_use_on_click_outside::on_click_outside;
use leptos_use_window_size::use_window_size;

#[derive(Clone, Debug, Copy)]
pub struct DynamicTooltipContext {
    content: RwSignal<Option<ChildrenFn>>,
    position: RwSignal<DynamicTooltipPosition>,
    anchor: RwSignal<Option<(f64, f64)>>,
    current_id: RwSignal<DynamicTooltipId>,
    next_id: RwSignal<usize>,
}

pub type DynamicTooltipId = usize;

pub(crate) const TOOLTIP_LONG_PRESS_DURATION: Duration = Duration::from_millis(450);

#[derive(Clone, Copy)]
pub struct TooltipLongPress {
    timeout_handle: RwSignal<Option<TimeoutHandle>>,
    show_tooltip: Callback<()>,
    hide_tooltip: Callback<()>,
}

impl TooltipLongPress {
    pub fn new(
        show_tooltip: impl Fn() + Send + Sync + 'static,
        hide_tooltip: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            timeout_handle: RwSignal::new(None),
            show_tooltip: Callback::new(move |()| show_tooltip()),
            hide_tooltip: Callback::new(move |()| hide_tooltip()),
        }
    }

    pub fn start(self) {
        self.clear_timeout();
        if self.timeout_handle.try_get_untracked().is_none() {
            return;
        }
        let timeout_handle = self.timeout_handle;
        let show_tooltip = self.show_tooltip;
        if let Ok(handle) = set_timeout_with_handle(
            move || {
                if timeout_handle.try_set(None).is_none() {
                    show_tooltip.try_run(());
                }
            },
            TOOLTIP_LONG_PRESS_DURATION,
        ) && let Some(Some(handle)) = self.timeout_handle.try_set(Some(handle))
        {
            handle.clear();
        }
    }

    pub fn show(self) {
        self.show_tooltip.try_run(());
    }

    pub fn cancel(self) {
        self.clear_timeout();
        self.hide_tooltip.try_run(());
    }

    pub fn dispose(self) {
        self.clear_timeout();
    }

    fn clear_timeout(self) {
        if let Some(Some(handle)) = self.timeout_handle.try_get_untracked() {
            handle.clear();
            self.timeout_handle.try_set(None);
        }
    }
}

impl DynamicTooltipContext {
    pub fn set_content(
        &self,
        content: impl Fn() -> AnyView + Send + Sync + 'static,
        position: DynamicTooltipPosition,
    ) -> DynamicTooltipId {
        self.set_content_at(content, position, None)
    }

    pub fn set_content_at(
        &self,
        content: impl Fn() -> AnyView + Send + Sync + 'static,
        position: DynamicTooltipPosition,
        anchor: Option<(f64, f64)>,
    ) -> DynamicTooltipId {
        let id = self.next_id.get_untracked();
        self.next_id
            .update(|next_id| *next_id = next_id.wrapping_add(1));
        self.current_id.set(id);
        self.position.set(position);
        self.anchor.set(anchor);
        self.content.set(Some(Arc::new(content)));
        id
    }

    pub fn hide(&self, id: DynamicTooltipId) {
        if self.current_id.get_untracked() == id {
            self.clear();
        }
    }

    pub fn clear(&self) {
        self.current_id.set(0usize);
        self.content.set(None);
    }
}

#[derive(Debug, Clone, Copy)]
pub enum DynamicTooltipPosition {
    Auto,
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
    AutoLeft,
    AutoRight,
}

#[component]
pub fn DynamicTooltip() -> impl IntoView {
    let tooltip_context = DynamicTooltipContext {
        content: RwSignal::new(None),
        position: RwSignal::new(DynamicTooltipPosition::BottomRight),
        anchor: RwSignal::new(None),
        current_id: RwSignal::new(0),
        next_id: RwSignal::new(1),
    };
    provide_context(tooltip_context);

    let show_tooltip = { move || tooltip_context.content.read().is_some() };

    let tooltip_size = RwSignal::new((0.0, 0.0));
    let tooltip_ref: NodeRef<Div> = NodeRef::new();

    Effect::new(move |_| {
        let _ = tooltip_context.content.read();
        if let Some(el) = tooltip_ref.get() {
            let rect = el.get_bounding_client_rect();
            tooltip_size.set((rect.width(), rect.height()));
        }
    });

    let mouse = use_mouse();
    let window_size = use_window_size();

    let style = move || {
        let (mouse_x, mouse_y) = tooltip_context
            .anchor
            .get()
            .unwrap_or_else(|| (mouse.x.get(), mouse.y.get()));
        let (width, height) = tooltip_size.get();
        let window_width = window_size.width.get();
        let window_height = window_size.height.get();

        let position = match tooltip_context.position.get() {
            DynamicTooltipPosition::Auto => {
                match (mouse_x < window_width / 2.0, mouse_y < window_height / 2.0) {
                    (true, true) => DynamicTooltipPosition::BottomRight,
                    (false, true) => DynamicTooltipPosition::BottomLeft,
                    (true, false) => DynamicTooltipPosition::TopRight,
                    (false, false) => DynamicTooltipPosition::TopLeft,
                }
            }
            DynamicTooltipPosition::AutoLeft => {
                if mouse_y < window_height / 2.0 {
                    DynamicTooltipPosition::BottomLeft
                } else {
                    DynamicTooltipPosition::TopLeft
                }
            }
            DynamicTooltipPosition::AutoRight => {
                if mouse_y < window_height / 2.0 {
                    DynamicTooltipPosition::BottomRight
                } else {
                    DynamicTooltipPosition::TopRight
                }
            }
            x => x,
        };

        let (left, top) = match position {
            DynamicTooltipPosition::BottomLeft => (mouse_x - width, mouse_y),
            DynamicTooltipPosition::BottomRight => (mouse_x, mouse_y),
            DynamicTooltipPosition::TopLeft => (mouse_x - width, mouse_y - height),
            DynamicTooltipPosition::TopRight => (mouse_x, mouse_y - height),
            DynamicTooltipPosition::AutoLeft => (mouse_x - width, 0.0),
            DynamicTooltipPosition::AutoRight => (mouse_x, 0.0),
            DynamicTooltipPosition::Auto => (0.0, 0.0),
        };

        let left = left.clamp(0.0, (window_width - width).max(0.0));
        let top = top.clamp(0.0, (window_height - height).max(0.0));

        format!("transform: translate3d({left}px, {top}px, 0);")
    };

    let handle = window_event_listener(ev::touchend, {
        move |ev| {
            if ev.touches().length() == 0 {
                tooltip_context.clear();
            }
        }
    });

    on_cleanup(move || handle.remove());

    let handle = window_event_listener(ev::touchcancel, {
        move |ev| {
            if ev.touches().length() == 0 {
                tooltip_context.clear();
            }
        }
    });

    on_cleanup(move || handle.remove());

    view! {
        <Show when=show_tooltip>
            {move || {
                view! {
                    <div
                        class="fixed z-60 pointer-events-none transition-opacity duration-150 p-2 will-change-transform"
                        node_ref=tooltip_ref
                        style=style
                    >
                        {move || {
                            tooltip_context
                                .content
                                .get()
                                .map(|x| {
                                    view! { {x()} }
                                })
                        }}
                    </div>
                }
            }}
        </Show>
    }
}

#[component]
pub fn DynamicTooltipTarget(
    children: ChildrenFn,
    content: impl Fn() -> AnyView + Send + Sync + Clone + 'static,
    #[prop(default = DynamicTooltipPosition::Auto)] position: DynamicTooltipPosition,
) -> impl IntoView {
    let tooltip_context: DynamicTooltipContext = expect_context();
    let node_ref = NodeRef::<Span>::new();
    let tooltip_id = RwSignal::new(0);

    let show_tooltip = {
        let content = content.clone();
        move || {
            tooltip_id.set(tooltip_context.set_content(content.clone(), position));
        }
    };

    let hide_tooltip = { move || tooltip_context.hide(tooltip_id.get_untracked()) };
    let long_press = TooltipLongPress::new(show_tooltip.clone(), hide_tooltip);

    // let mouse = use_mouse();

    // Effect::new({
    //     let show_tooltip = show_tooltip.clone();
    //     move |_| {
    //         if let Some(el) = node_ref.get() {
    //             let document = window().document().unwrap();

    //             if let Some(top) =
    //                 document.element_from_point(mouse.x.get() as f32, mouse.y.get() as f32)
    //             {
    //                 let is_top = el.contains(Some(&top)) || el.is_same_node(Some(&top));

    //                 if is_top {
    //                     show_tooltip();
    //                 } else {
    //                     hide_tooltip();
    //                 }
    //             }
    //         }
    //     }
    // });

    let _ = on_click_outside(node_ref, move |_| hide_tooltip());
    on_cleanup(move || long_press.cancel());

    let children = StoredValue::new(children);
    view! {
        <span
            node_ref=node_ref
            on:touchstart=move |_| long_press.start()
            on:touchmove=move |_| long_press.cancel()
            on:touchend=move |_| long_press.cancel()
            on:touchcancel=move |_| long_press.cancel()
            on:contextmenu=move |ev| {
                ev.prevent_default();
            }
            on:pointerenter=move |ev| {
                if ev.pointer_type() == "mouse" {
                    long_press.show();
                }
            }
            on:pointerleave=move |ev| {
                if ev.pointer_type() == "mouse" {
                    long_press.cancel();
                }
            }
            on:click=move |_| long_press.cancel()
        >
            {children.read_value()()}
        </span>
    }
}

#[derive(Debug, Clone, Copy)]
pub enum StaticTooltipPosition {
    Top,
    Bottom,
    Left,
    Right,
}

#[component]
pub fn HelpTooltip(
    text: &'static str,
    #[prop(default = StaticTooltipPosition::Top)] position: StaticTooltipPosition,
    #[prop(optional)] class: Option<&'static str>,
) -> impl IntoView {
    view! {
        <StaticTooltip
            position
            class="inline-flex"
            tooltip=move || {
                view! { <div class="max-w-xs whitespace-normal">{text}</div> }
            }
        >
            <span class=format!(
                "inline-flex h-5 w-5 items-center justify-center rounded-full border border-zinc-500 text-xs text-zinc-300 cursor-help {}",
                class.unwrap_or_default(),
            )>"?"</span>
        </StaticTooltip>
    }
}

// #[component]
// pub fn StaticTooltip(
//     tooltip: Signal<String>,
//     position: StaticTooltipPosition,
//     children: Children,
// ) -> impl IntoView {
//     let position_classes = match position {
//         StaticTooltipPosition::Top => "bottom-full left-1/2 -translate-x-1/2 mb-2",
//         StaticTooltipPosition::Bottom => "top-full left-1/2 -translate-x-1/2 mt-2",
//         StaticTooltipPosition::Left => "right-full top-1/2 -translate-y-1/2 mr-2",
//         StaticTooltipPosition::Right => "left-full top-1/2 -translate-y-1/2 ml-2",
//     };

//     view! {
//         <div class="relative group inline-block">
//             {children()}
//             <div class=format!(
//                 "absolute hidden group-hover:block px-3 py-1 text-sm text-white \
//              bg-zinc-800 border border-neutral-900 rounded shadow-lg \
//              whitespace-nowrap  whitespace-pre-line z-50 {}",
//                 position_classes,
//             )>{tooltip}</div>
//         </div>
//     }
// }
#[component]
pub fn StaticTooltip<F, IV>(
    children: Children,
    position: StaticTooltipPosition,
    tooltip: F,
    #[prop(optional)] class: Option<&'static str>,
) -> impl IntoView
where
    F: Fn() -> IV + Send + Sync + Clone + 'static,
    IV: IntoView + 'static,
{
    let is_open = RwSignal::new(false);
    let long_press = TooltipLongPress::new(
        move || {
            is_open.try_set(true);
        },
        move || {
            is_open.try_set(false);
        },
    );
    on_cleanup(move || long_press.dispose());

    let container_ref = NodeRef::<Div>::new();
    let tooltip_ref = NodeRef::<Div>::new();
    let _ = on_click_outside(container_ref, move |_| {
        is_open.try_set(false);
    });

    let tooltip_pos = RwSignal::new(Default::default());

    Effect::new(move |_| {
        if !is_open.get() {
            return;
        }

        let Some(trigger) = container_ref.get() else {
            return;
        };
        let Some(tip) = tooltip_ref.get() else {
            return;
        };

        let rect = trigger.get_bounding_client_rect();
        let tip_rect = tip.get_bounding_client_rect();

        let (x, y) = match position {
            StaticTooltipPosition::Top => (rect.left() + rect.width() / 2.0, rect.top()),
            StaticTooltipPosition::Bottom => (rect.left() + rect.width() / 2.0, rect.bottom()),
            StaticTooltipPosition::Left => (rect.left(), rect.top() + rect.height() / 2.0),
            StaticTooltipPosition::Right => (rect.right(), rect.top() + rect.height() / 2.0),
        };

        let window = web_sys::window().unwrap();
        let vw = window.inner_width().unwrap().as_f64().unwrap();
        let vh = window.inner_height().unwrap().as_f64().unwrap();

        let (mut left, mut top) = match position {
            StaticTooltipPosition::Top => (x - tip_rect.width() / 2.0, y - tip_rect.height()),
            StaticTooltipPosition::Bottom => (x - tip_rect.width() / 2.0, y),
            StaticTooltipPosition::Left => (x - tip_rect.width(), y - tip_rect.height() / 2.0),
            StaticTooltipPosition::Right => (x, y - tip_rect.height() / 2.0),
        };

        let padding = 8.0;

        left = left.clamp(padding, vw - tip_rect.width() - padding);
        top = top.clamp(padding, vh - tip_rect.height() - padding);

        tooltip_pos.set((left, top));
    });

    // Effect::new(move |_| {
    //     if is_open.get() {
    //         if let Some(el) = container_ref.get() {
    //             let rect: DomRect = el.get_bounding_client_rect();

    //             tooltip_pos.set(match position {
    //                 StaticTooltipPosition::Top => (rect.left() + rect.width() / 2.0, rect.top()),
    //                 StaticTooltipPosition::Bottom => {
    //                     (rect.left() + rect.width() / 2.0, rect.bottom())
    //                 }
    //                 StaticTooltipPosition::Left => (rect.left(), rect.top() + rect.height() / 2.0),
    //                 StaticTooltipPosition::Right => {
    //                     (rect.right(), rect.top() + rect.height() / 2.0)
    //                 }
    //             });
    //         }
    //     }
    // });

    // let transform = match position {
    //     StaticTooltipPosition::Top => "translate(-50%, -100%)",
    //     StaticTooltipPosition::Bottom => "translate(-50%, 0)",
    //     StaticTooltipPosition::Left => "translate(-100%, -50%)",
    //     StaticTooltipPosition::Right => "translate(0, -50%)",
    // };

    let handle = window_event_listener(ev::touchend, {
        move |ev| {
            if ev.touches().length() == 0 {
                is_open.try_set(false);
            }
        }
    });

    on_cleanup(move || handle.remove());

    view! {
        <div
            // class="inline-block"
            class=class.unwrap_or_default()
            on:touchstart=move |_| long_press.start()
            on:touchmove=move |_| long_press.cancel()
            on:touchend=move |_| long_press.cancel()
            on:touchcancel=move |_| long_press.cancel()
            on:pointerenter=move |ev| {
                if ev.pointer_type() == "mouse" {
                    long_press.show();
                }
            }
            on:pointerleave=move |ev| {
                if ev.pointer_type() == "mouse" {
                    long_press.cancel();
                }
            }
            on:contextmenu=move |ev| {
                ev.prevent_default();
            }
            node_ref=container_ref
        >
            {children()}
        </div>

        <Show when=move || {
            is_open.get()
        }>
            {
                let tooltip = tooltip.clone();
                view! {
                    <Portal>
                        <div
                            node_ref=tooltip_ref
                            class="p-2 fixed z-50"
                            style=move || {
                                let (x, y) = tooltip_pos.get();
                                format!("position: fixed; left:{}px; top:{}px; ", x, y)
                            }
                        >
                            <div class="
                            px-2 py-1 xl:px-3 xl:py-1
                            text-xs xl:text-sm text-zinc-300 font-normal
                            bg-zinc-900 border border-zinc-300
                            rounded shadow-lg/30 whitespace-nowrap
                            select-none text-center
                            ">
                                {
                                    let tooltip = tooltip.clone();
                                    move || tooltip()
                                }
                            </div>
                        </div>
                    </Portal>
                }
            }
        </Show>
    }
}
