use std::sync::Arc;

use leptos::prelude::*;
use leptos_use_on_click_outside::on_click_outside;

use crate::components::ui::{
    buttons::{MenuButton, MenuButtonRed},
    card::CardTitle,
};

type ArcFn = Arc<dyn Fn() + Send + Sync>;
pub type ConfirmationState = RwSignal<Option<(String, ArcFn, Option<ArcFn>)>>;

#[derive(Clone)]
pub struct ConfirmContext {
    pub confirm: Arc<dyn Fn(String, ArcFn) + Send + Sync>,
    pub confirm_with_cancel: Arc<dyn Fn(String, ArcFn, ArcFn) + Send + Sync>,
}

pub fn provide_confirm_context() -> ConfirmationState {
    let state = RwSignal::new(None);
    let context = ConfirmContext {
        confirm: Arc::new({
            move |message: String, on_confirm: ArcFn| {
                state.set(Some((message, on_confirm, None)));
            }
        }),
        confirm_with_cancel: Arc::new({
            move |message: String, on_confirm: ArcFn, on_cancel: ArcFn| {
                state.set(Some((message, on_confirm, Some(on_cancel))));
            }
        }),
    };
    provide_context(context);
    state
}

pub fn warn_pending_changes_on_close(
    panel_name: &'static str,
    open: RwSignal<bool>,
    pending_changes: Signal<bool>,
) {
    let confirm_context = expect_context::<ConfirmContext>();
    let was_open = StoredValue::new(open.get_untracked());

    Effect::new(move || {
        let is_open = open.get();
        let closed = was_open.get_value() && !is_open;
        was_open.set_value(is_open);

        if closed && pending_changes.get_untracked() {
            (confirm_context.confirm_with_cancel)(
                format!(
                    "The {panel_name} panel has pending changes that have not been confirmed. Close it anyway?"
                ),
                Arc::new(|| {}),
                Arc::new(move || open.set(true)),
            );
        }
    });
}

#[component]
pub fn ConfirmationModal(state: ConfirmationState) -> impl IntoView {
    let node_ref = NodeRef::new();

    let _ = on_click_outside(node_ref, move |_| {
        cancel_confirmation(state);
    });

    view! {
        <Show when=move || state.read().is_some()>
            <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4">
                <div
                    node_ref=node_ref
                    class="relative isolate clip-octagon w-full max-w-md overflow-clip
                    border border-[#6c5734]/45
                    shadow-[0_18px_42px_rgba(0,0,0,0.5),inset_2px_2px_1px_rgba(255,255,255,0.06),inset_-2px_-2px_1px_rgba(0,0,0,0.15)]
                    animate-[modal-fade_0.18s_ease-out]"
                    style="
                    background-image:
                    linear-gradient(180deg, rgba(214,177,102,0.05), rgba(0,0,0,0)),
                    linear-gradient(135deg, rgba(39,38,44,0.96), rgba(15,15,18,1));
                    background-blend-mode: screen, normal;"
                >
                    <style>
                        "
                        @keyframes modal-fade {
                            from { opacity: 0; transform: scale(0.96) translateY(6px); }
                            to { opacity: 1; transform: scale(1) translateY(0); }
                        }
                        "
                    </style>
                    <div class="pointer-events-none clip-octagon [--cut:11px] absolute inset-[1px] border border-white/6"></div>
                    <div class="pointer-events-none absolute inset-x-5 top-[1px] h-px bg-gradient-to-r from-transparent via-[#edd39a]/45 to-transparent"></div>
                    <div class="relative z-10 flex flex-col gap-4 p-5 xl:p-6 text-center">
                        <CardTitle>"Confirm Action"</CardTitle>

                        <p class="px-2 text-sm xl:text-base text-stone-200 leading-relaxed">
                            {move || {
                                state
                                    .read()
                                    .as_ref()
                                    .map(|(msg, _, _)| msg.clone())
                                    .unwrap_or_default()
                            }}
                        </p>

                        <div class="flex justify-center gap-3">
                            <MenuButtonRed on:click=move |_| cancel_confirmation(state)>
                                "Cancel"
                            </MenuButtonRed>

                            <MenuButton on:click=move |_| {
                                if let Some((_, cb, _)) = state.get() {
                                    state.set(None);
                                    cb();
                                }
                            }>"Confirm"</MenuButton>
                        </div>
                    </div>
                </div>
            </div>
        </Show>
    }
}

fn cancel_confirmation(state: ConfirmationState) {
    if let Some((_, _, on_cancel)) = state.get() {
        state.set(None);
        if let Some(on_cancel) = on_cancel {
            on_cancel();
        }
    }
}
