use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

use leptos::{
    html::Canvas,
    prelude::*,
    web_sys::{HtmlCanvasElement, HtmlElement, KeyboardEvent, PointerEvent, WheelEvent},
};
use leptos_use_resize_observer::use_resize_observer;
use shared::data::passive::{
    PassiveConnection, PassiveNodeId, PassiveNodeSpecs, PassivesTreeSpecs,
};

use crate::components::{
    accessibility::AccessibilityContext,
    settings::SettingsContext,
    ui::tooltip::{
        DynamicTooltipContext, DynamicTooltipPosition, TOOLTIP_LONG_PRESS_DURATION,
        TooltipLongPress,
    },
};

use super::{
    MetaStatus, NodeStatus, NodeTooltip, PurchaseStatus, node_meta_status, node_text,
    painter::{
        Camera, Highlight, PaintedConnection, PaintedNode, Painter, Point, UpgradeProgress,
        Viewport, context_2d, paint_highlights, paint_overlay, position, visible_highlights,
    },
    status_color,
};

#[derive(Clone, Copy)]
struct TreeNode {
    specs: Memo<Arc<PassiveNodeSpecs>>,
    status: Memo<NodeStatus>,
    level: Memo<u8>,
    upgrade_progress: Memo<Option<UpgradeProgress>>,
    highlighted: Memo<bool>,
    show_upgrade: bool,
    socketable: bool,
    activate: Callback<()>,
    alternate: Callback<()>,
    press: Option<Callback<()>>,
    release: Option<Callback<()>>,
}

impl TreeNode {
    fn activate(self) {
        if self.status.get_untracked().purchase_status == PurchaseStatus::Purchaseable {
            self.activate.run(());
        }
    }
}

type ConnectionKey = (PassiveNodeId, PassiveNodeId);

#[derive(Clone, Copy)]
struct Tree {
    nodes: RwSignal<BTreeMap<PassiveNodeId, TreeNode>>,
    connections: RwSignal<BTreeMap<ConnectionKey, Memo<Option<PaintedConnection>>>>,
}

impl Tree {
    fn node(self, id: PassiveNodeId) -> Option<TreeNode> {
        self.nodes.with_untracked(|nodes| nodes.get(&id).copied())
    }
}

// These components register reactive tree data under the canvas's owner.
// The keyed lists still own each panel's node and edge state.
#[component]
pub fn Node(
    node_id: PassiveNodeId,
    #[prop(into)] node_specs: Signal<PassiveNodeSpecs>,
    node_status: Memo<NodeStatus>,
    node_level: Memo<u8>,
    show_upgrade: bool,
    socketable: bool,
    on_click: impl Fn() + Send + Sync + 'static,
    on_right_click: impl Fn() + Send + Sync + 'static,
    #[prop(optional)] on_press: Option<Callback<()>>,
    #[prop(optional)] on_release: Option<Callback<()>>,
    #[prop(optional, into)] search_node: Option<Signal<Option<String>>>,
    #[prop(optional, into)] highlight_override: Option<Signal<Option<bool>>>,
    #[prop(optional, into)] show_upgrade_count: Option<Signal<bool>>,
    #[prop(optional)] preview_upgrades: bool,
) -> impl IntoView {
    let tree = expect_context::<Tree>();
    let specs = Memo::new(move |_| Arc::new(node_specs.get()));
    let upgrade_progress = Memo::new(move |_| {
        specs.with(|specs| {
            UpgradeProgress::new(
                specs,
                if preview_upgrades {
                    0
                } else {
                    node_level.get()
                },
                show_upgrade_count.is_some_and(|show| show.get()),
            )
        })
    });
    let search_text = Memo::new(move |_| specs.with(|specs| node_text(specs).to_lowercase()));
    let highlighted = Memo::new(move |_| {
        if let Some(highlighted) = highlight_override.and_then(|signal| signal.get()) {
            return highlighted;
        }
        search_node.is_some_and(|search| {
            search.with(|search| {
                search.as_ref().is_some_and(|search| {
                    !search.is_empty()
                        && search_text.with(|text| text.contains(&search.to_lowercase()))
                })
            })
        })
    });
    tree.nodes.update(|nodes| {
        nodes.insert(
            node_id,
            TreeNode {
                specs,
                status: node_status,
                level: node_level,
                upgrade_progress,
                highlighted,
                show_upgrade,
                socketable,
                activate: Callback::new(move |()| on_click()),
                alternate: Callback::new(move |()| on_right_click()),
                press: on_press,
                release: on_release,
            },
        );
    });
    on_cleanup(move || {
        tree.nodes.try_update(|nodes| nodes.remove(&node_id));
    });
}

#[component]
pub fn Connection(
    connection: PassiveConnection,
    passives_tree_specs: RwSignal<PassivesTreeSpecs>,
    amount_connections: Memo<usize>,
    node_levels: Memo<(u8, u8)>,
) -> impl IntoView {
    let tree = expect_context::<Tree>();
    let key = (connection.from, connection.to);
    let visual = Memo::new(move |_| {
        let specs = passives_tree_specs.read();
        let from = specs.nodes.get(&connection.from)?;
        let to = specs.nodes.get(&connection.to)?;
        let purchase = match amount_connections.get() {
            2 => PurchaseStatus::Purchased,
            1 => PurchaseStatus::Purchaseable,
            _ => PurchaseStatus::Inactive,
        };
        let levels = node_levels.get();
        let color = |node: &PassiveNodeSpecs, level| {
            if purchase == PurchaseStatus::Inactive {
                "gray"
            } else {
                status_color(purchase, node_meta_status(level, node.locked))
            }
        };
        Some(PaintedConnection {
            from: position(from),
            to: position(to),
            colors: (color(from, levels.0), color(to, levels.1)),
            solid: purchase == PurchaseStatus::Purchased,
        })
    });
    tree.connections.update(|edges| {
        edges.insert(key, visual);
    });
    on_cleanup(move || {
        tree.connections.try_update(|edges| edges.remove(&key));
    });
}

#[derive(Clone, Copy, PartialEq)]
struct TooltipTarget {
    id: PassiveNodeId,
    anchor: Option<Point>,
}

#[derive(Clone, Copy)]
struct TreeTooltip {
    target: RwSignal<Option<TooltipTarget>>,
    handler: TooltipLongPress,
}

impl TreeTooltip {
    fn new(tree: Tree) -> Self {
        let context = use_context::<DynamicTooltipContext>();
        let target = RwSignal::new(None::<TooltipTarget>);
        let tooltip_id = RwSignal::new(0);
        let handler = TooltipLongPress::new(
            move || {
                if let Some(context) = context
                    && let Some(target) = target.get_untracked()
                    && let Some(node) = tree.node(target.id)
                {
                    tooltip_id.set(context.set_content_at(
                        move || {
                            let specs = node.specs.try_get().unwrap_or_default();
                            view! {
                                <NodeTooltip
                                    node_specs=specs
                                    node_level=node.level
                                    show_upgrade=node.show_upgrade
                                    socketable=node.socketable
                                />
                            }
                            .into_any()
                        },
                        DynamicTooltipPosition::Auto,
                        target.anchor,
                    ));
                }
            },
            move || {
                if let Some(context) = context
                    && let Some(id) = tooltip_id.try_get_untracked()
                {
                    context.hide(id);
                }
            },
        );
        Self { target, handler }
    }

    fn set(self, target: Option<TooltipTarget>, long_press: bool) {
        if self.target.get_untracked() == target {
            return;
        }
        self.handler.cancel();
        self.target.set(target);
        if target.is_some() {
            if long_press {
                self.handler.start();
            } else {
                self.handler.show();
            }
        }
    }
}

#[derive(Default)]
struct Scene {
    nodes: Vec<PaintedNode>,
    edges: Vec<PaintedConnection>,
    highlights: Vec<Highlight>,
    painter: Painter,
    viewport: Option<Viewport>,
    art_viewport: Option<Viewport>,
    layout_dirty: bool,
    art_dirty: bool,
    highlights_dirty: bool,
    overlay_dirty: bool,
    overlay_visible: bool,
    frame: Option<AnimationFrameRequestHandle>,
}

fn queue_frame(scene: StoredValue<RefCell<Scene>, LocalStorage>, paint: Callback<()>) {
    scene.try_with_value(|scene| {
        let mut scene = scene.borrow_mut();
        if scene.frame.is_none() {
            scene.frame = request_animation_frame_with_handle(move || paint.run(())).ok();
        }
    });
}

fn resize_canvas(canvas: &HtmlCanvasElement, (width, height): (u32, u32)) {
    if canvas.width() != width || canvas.height() != height {
        canvas.set_width(width);
        canvas.set_height(height);
    }
}

fn update_highlight_layer(layer: &HtmlCanvasElement, viewport: Viewport, highlights: &[Highlight]) {
    let mut highlights = visible_highlights(viewport, highlights).peekable();
    if highlights.peek().is_some() {
        if let Some(context) = context_2d(layer) {
            resize_canvas(layer, viewport.pixels);
            paint_highlights(&context, viewport, highlights);
            if layer.hidden() {
                layer.set_hidden(false);
            }
        }
    } else if !layer.hidden() {
        layer.set_hidden(true);
        resize_canvas(layer, (1, 1));
    }
}

fn measure_viewport(canvas: &HtmlCanvasElement, camera: Camera) -> Option<Viewport> {
    let size = (
        f64::from(canvas.client_width()),
        f64::from(canvas.client_height()),
    );
    if size.0 <= 0.0 || size.1 <= 0.0 {
        return None;
    }
    let dpr = window()
        .device_pixel_ratio()
        .min(3.0)
        .min(4096.0 / size.0.max(size.1))
        .min((8_000_000.0 / (size.0 * size.1)).sqrt());
    let pixels = (
        (size.0 * dpr).round().max(1.0) as u32,
        (size.1 * dpr).round().max(1.0) as u32,
    );
    Some(Viewport {
        size,
        camera,
        pixels,
        padding: (0, 0),
    })
}

#[component]
pub fn PassiveTreeCanvas(
    children: Children,
    #[prop(default = 10.0)] max_dezoom: f64,
    #[prop(default = false)] show_grid: bool,
    #[prop(optional, into)] glow_allocated: Option<Signal<bool>>,
    #[prop(optional)] mouse_position: Option<RwSignal<Point>>,
    #[prop(optional, into)] disable_left_click_panning: Option<Signal<bool>>,
    #[prop(optional, into)] selection: Option<Signal<Option<(Point, Point)>>>,
    #[prop(optional)] on_background_click: Option<Callback<()>>,
    #[prop(optional)] on_background_press: Option<Callback<()>>,
    #[prop(optional)] on_background_release: Option<Callback<()>>,
) -> impl IntoView {
    let settings = expect_context::<SettingsContext>();
    let tree = Tree {
        nodes: RwSignal::new(BTreeMap::new()),
        connections: RwSignal::new(BTreeMap::new()),
    };
    provide_context(tree);
    let canvas = NodeRef::<Canvas>::new();
    let art = NodeRef::<Canvas>::new();
    let highlight_layer = NodeRef::<Canvas>::new();
    let scene = StoredValue::new_local(RefCell::new(Scene::default()));
    let camera = RwSignal::new(Camera::default());
    let pressed = RwSignal::new(None);
    let focused = RwSignal::new(None);
    let tooltip = TreeTooltip::new(tree);
    let quality = Memo::new(move |_| settings.graphics_quality());

    let paint = StoredValue::new(None::<Callback<()>>);
    let redraw = Callback::new(move |()| {
        if let Some(Some(paint)) = paint.try_get_value() {
            scene.with_value(|scene| scene.borrow_mut().art_dirty = true);
            queue_frame(scene, paint);
        }
    });

    let paint_frame = Callback::new(move |()| {
        scene.with_value(|scene| {
            let mut scene = scene.borrow_mut();
            scene.frame = None;
            let camera = camera.get_untracked();
            let previous = scene.viewport;
            let viewport = if scene.layout_dirty {
                scene.layout_dirty = false;
                canvas
                    .get_untracked()
                    .and_then(|canvas| measure_viewport(&canvas, camera))
            } else {
                previous.map(|viewport| Viewport { camera, ..viewport })
            };
            scene.viewport = viewport;
            let Some(viewport) = viewport else {
                // A hidden panel may return with a different backing size.
                scene.art_dirty = true;
                return;
            };
            let camera_changed = previous != Some(viewport);
            if scene.art_dirty || camera_changed {
                let Some(art) = art.get_untracked() else {
                    return;
                };
                let style = HtmlElement::style(&art);
                let cached_translation = scene
                    .art_viewport
                    .and_then(|cached| viewport.art_translation(cached));
                let shift = if let Some(shift) = cached_translation.filter(|_| !scene.art_dirty) {
                    shift
                } else {
                    let padded = viewport.padded();
                    resize_canvas(&art, padded.surface_pixels());
                    let size = padded.surface_size();
                    if scene
                        .art_viewport
                        .is_none_or(|old| old.surface_size() != size)
                    {
                        let _ = style.set_property("width", &format!("{}px", size.0));
                        let _ = style.set_property("height", &format!("{}px", size.1));
                    }
                    let Some(context) = context_2d(&art) else {
                        return;
                    };
                    let Scene {
                        painter,
                        nodes,
                        edges,
                        ..
                    } = &mut *scene;
                    painter.paint_tree(
                        &context,
                        padded,
                        nodes,
                        edges,
                        quality.get_untracked(),
                        show_grid,
                        glow_allocated.is_some_and(|enabled| enabled.get_untracked()),
                        pressed.get_untracked(),
                        redraw,
                    );
                    scene.art_viewport = Some(padded);
                    scene.art_dirty = false;
                    viewport.art_translation(padded).unwrap_or_default()
                };
                let _ = style.set_property(
                    "transform",
                    &format!("translate3d({}px, {}px, 0)", shift.0, shift.1),
                );
            }

            if (camera_changed || scene.highlights_dirty)
                && let Some(layer) = highlight_layer.get_untracked()
            {
                update_highlight_layer(&layer, viewport, &scene.highlights);
                scene.highlights_dirty = false;
            }

            if camera_changed || scene.overlay_dirty {
                let focus = focused
                    .get_untracked()
                    .and_then(|id| scene.nodes.iter().find(|node| node.id == id));
                let selection = selection.and_then(|selection| selection.get_untracked());
                let visible = focus.is_some() || selection.is_some();
                if let Some(canvas) = canvas.get_untracked() {
                    if visible {
                        if let Some(context) = context_2d(&canvas) {
                            resize_canvas(&canvas, viewport.pixels);
                            paint_overlay(&context, viewport, focus, selection);
                        }
                    } else if scene.overlay_visible {
                        resize_canvas(&canvas, (1, 1));
                    }
                }
                scene.overlay_visible = visible;
                scene.overlay_dirty = false;
            }
        });
    });
    paint.set_value(Some(paint_frame));

    Effect::new(move |_| {
        let nodes = tree.nodes.with(|nodes| {
            nodes
                .iter()
                .map(|(&id, node)| PaintedNode {
                    id,
                    specs: node.specs.get(),
                    status: node.status.get(),
                    upgrades: node.upgrade_progress.get(),
                })
                .collect()
        });
        scene.with_value(|scene| {
            let mut scene = scene.borrow_mut();
            scene.nodes = nodes;
            scene.overlay_dirty = true;
        });
        redraw.run(());
    });

    Effect::new(move |_| {
        let mut edges = tree.connections.with(|edges| {
            edges
                .values()
                .filter_map(|edge| edge.get())
                .collect::<Vec<_>>()
        });
        edges.sort_unstable_by_key(|edge| (edge.solid, edge.colors));
        scene.with_value(|scene| scene.borrow_mut().edges = edges);
        redraw.run(());
    });

    Effect::new(move |_| {
        let _ = (
            pressed.get(),
            quality.get(),
            glow_allocated.is_some_and(|enabled| enabled.get()),
        );
        redraw.run(());
    });

    Effect::new(move |_| {
        let highlights = tree.nodes.with(|nodes| {
            nodes
                .values()
                .filter(|node| node.highlighted.get())
                .map(|node| node.specs.with(|specs| Highlight::new(specs)))
                .collect::<Vec<_>>()
        });
        let changed = scene.with_value(|scene| {
            let mut scene = scene.borrow_mut();
            if scene.highlights == highlights {
                return false;
            }
            scene.highlights = highlights;
            scene.highlights_dirty = true;
            true
        });
        if changed {
            queue_frame(scene, paint_frame);
        }
    });

    Effect::new(move |_| {
        let _ = camera.get();
        queue_frame(scene, paint_frame);
    });

    Effect::new(move |_| {
        let _ = (
            focused.get(),
            selection.and_then(|selection| selection.get()),
        );
        scene.with_value(|scene| scene.borrow_mut().overlay_dirty = true);
        queue_frame(scene, paint_frame);
    });

    let layout_changed = move || {
        scene.with_value(|scene| scene.borrow_mut().layout_dirty = true);
        queue_frame(scene, paint_frame);
    };
    Effect::new(move |_| {
        let _ = (canvas.get(), art.get(), highlight_layer.get());
        layout_changed();
    });
    use_resize_observer(canvas, move |_, _| layout_changed());
    let resize = window_event_listener(leptos::ev::resize, move |_| layout_changed());
    on_cleanup(move || {
        resize.remove();
        if let Some(frame) = scene.with_value(|scene| scene.borrow_mut().frame.take()) {
            frame.cancel();
        }
        paint.set_value(None);
        tooltip.handler.cancel();
    });

    let input = TreeInput {
        tree,
        canvas,
        scene,
        camera,
        pressed,
        focused,
        tooltip,
        gesture: StoredValue::new(Gesture::default()),
        hover: RwSignal::new(None),
        mouse_position,
        disable_left_click_panning,
        on_background_click,
        on_background_press,
        on_background_release,
        max_dezoom,
        alternate_enabled: use_context::<AccessibilityContext>()
            .is_some_and(|context| !context.is_on_mobile()),
    };

    view! {
        <div class="grid w-full h-full min-h-0 min-w-0 grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)] touch-none overflow-hidden">
            <div class="relative col-start-1 row-start-1 overflow-hidden pointer-events-none" aria-hidden="true">
                <canvas node_ref=art width="1" height="1" class="absolute top-0 left-0 block max-w-none will-change-transform" />
            </div>
            // Pulse search highlights as a composited layer. Focus and selection stay static.
            <canvas
                node_ref=highlight_layer
                width="1"
                height="1"
                hidden
                aria-hidden="true"
                class="relative col-start-1 row-start-1 w-full h-full min-w-0 min-h-0 pointer-events-none passive-tree-highlight"
            />
            <canvas
                node_ref=canvas
                width="1"
                height="1"
                class="relative col-start-1 row-start-1 block w-full h-full min-w-0 min-h-0 touch-none select-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-amber-500/60"
                class:cursor-pointer=move || input.hover.get()
                    .and_then(|id| tree.node(id))
                    .is_some_and(|node| node.status.get().purchase_status == PurchaseStatus::Purchaseable)
                tabindex=if show_grid { "-1" } else { "0" }
                aria-label="Passive skill tree. Use arrow keys to browse, Enter or Space to activate, and plus or minus to zoom."
                on:wheel:capture=move |event| input.wheel(event)
                on:pointerdown=move |event| input.pointer_down(event)
                on:pointermove=move |event| input.pointer_move(event)
                on:pointerenter=move |event: PointerEvent| {
                    if event.pointer_type() == "mouse" {
                        input.pointer_move(event);
                    }
                }
                on:pointerup=move |event| input.end_pointer(event, false)
                on:pointercancel=move |event| input.end_pointer(event, true)
                on:lostpointercapture=move |event| input.end_pointer(event, true)
                on:pointerleave=move |_| {
                    input.hover.set(None);
                    if input.gesture.with_value(|gesture| gesture.pointers.is_empty()) && focused.get_untracked().is_none() {
                        tooltip.set(None, false);
                    }
                }
                on:contextmenu=move |event| event.prevent_default()
                on:click=move |event| event.stop_propagation()
                on:keydown:capture=move |event| {
                    if !show_grid {
                        input.key_down(event);
                    }
                }
                on:blur=move |_| {
                    focused.set(None);
                    tooltip.set(None, false);
                }
            >
                "Passive skill tree"
            </canvas>
            <span class="sr-only" aria-live="polite">
                {move || focused.get().and_then(|id| tree.nodes.with(|nodes| nodes.get(&id).copied())).map(|node| {
                    let status = node.status.get();
                    let state = match status.purchase_status {
                        PurchaseStatus::Purchased => "Allocated",
                        PurchaseStatus::Purchaseable => "Available",
                        PurchaseStatus::Inactive => "Unavailable",
                    };
                    let upgrades = node.upgrade_progress.get().map_or_else(String::new, |upgrades| {
                        match upgrades.max {
                            Some(max) => format!(" Upgrade level {} of {max}.", upgrades.level),
                            None => format!(" Upgrade level {}.", upgrades.level),
                        }
                    });
                    node.specs.with(|specs| {
                        let socket_state = if specs.socket {
                            if status.meta_status == MetaStatus::Locked {
                                " Socket locked."
                            } else {
                                " Socket unlocked."
                            }
                        } else {
                            ""
                        };
                        format!("{} {state}.{socket_state}{upgrades}", node_text(specs))
                    })
                })}
            </span>
        </div>
        {children()}
    }
}

#[derive(Clone, Copy)]
struct Pointer {
    id: i32,
    point: Point,
}

#[derive(Default)]
struct Gesture {
    pointers: Vec<Pointer>,
    start: Point,
    started_at: f64,
    button: i16,
    node: Option<PassiveNodeId>,
    moves_camera: bool,
    moved: bool,
}

#[derive(Clone, Copy)]
struct TreeInput {
    tree: Tree,
    canvas: NodeRef<Canvas>,
    scene: StoredValue<RefCell<Scene>, LocalStorage>,
    camera: RwSignal<Camera>,
    pressed: RwSignal<Option<PassiveNodeId>>,
    focused: RwSignal<Option<PassiveNodeId>>,
    tooltip: TreeTooltip,
    gesture: StoredValue<Gesture>,
    hover: RwSignal<Option<PassiveNodeId>>,
    mouse_position: Option<RwSignal<Point>>,
    disable_left_click_panning: Option<Signal<bool>>,
    on_background_click: Option<Callback<()>>,
    on_background_press: Option<Callback<()>>,
    on_background_release: Option<Callback<()>>,
    max_dezoom: f64,
    alternate_enabled: bool,
}

#[derive(Clone, Copy)]
struct CanvasRect {
    origin: Point,
    size: Point,
}

impl CanvasRect {
    fn local(self, client: Point) -> Point {
        (client.0 - self.origin.0, client.1 - self.origin.1)
    }

    fn contains(self, point: Point) -> bool {
        point.0 >= 0.0 && point.1 >= 0.0 && point.0 < self.size.0 && point.1 < self.size.1
    }
}

impl TreeInput {
    fn rect(self) -> Option<CanvasRect> {
        let rect = self.canvas.get_untracked()?.get_bounding_client_rect();
        (rect.width() > 0.0 && rect.height() > 0.0).then_some(CanvasRect {
            origin: (rect.left(), rect.top()),
            size: (rect.width(), rect.height()),
        })
    }

    fn mouse_position(self, rect: CanvasRect, point: Point) {
        if let Some(mouse_position) = self.mouse_position {
            let world = self.camera.get_untracked().world(rect.size, point);
            mouse_position.set(world);
        }
    }

    fn hit(self, rect: CanvasRect, point: Point, touch: bool) -> Option<PassiveNodeId> {
        if !rect.contains(point) {
            return None;
        }
        let camera = self.camera.get_untracked();
        let world = camera.world(rect.size, point);
        let scale = camera.scale(rect.size);
        self.scene.with_value(|scene| {
            scene
                .borrow()
                .nodes
                .iter()
                .filter_map(|node| {
                    node.hit(world, scale, touch)
                        .map(|distance| (node.id, distance))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(id, _)| id)
        })
    }

    fn hover(self, rect: CanvasRect, point: Point) {
        let id = self.hit(rect, point, false);
        if self.hover.get_untracked() != id {
            self.hover.set(id);
        }
        self.tooltip
            .set(id.map(|id| TooltipTarget { id, anchor: None }), false);
    }

    fn pointer_down(self, event: PointerEvent) {
        let Some(rect) = self.rect() else { return };
        let pointer_type = event.pointer_type();
        let touch = pointer_type != "mouse";
        let client = (f64::from(event.client_x()), f64::from(event.client_y()));
        let point = rect.local(client);
        let node = self.hit(rect, point, touch);
        let button = event.button();
        if button == 1 {
            event.prevent_default();
        }
        let first = self
            .gesture
            .try_update_value(|gesture| {
                if gesture.pointers.len() >= 2 || (!gesture.pointers.is_empty() && !touch) {
                    return None;
                }
                gesture.pointers.push(Pointer {
                    id: event.pointer_id(),
                    point,
                });
                if gesture.pointers.len() == 1 {
                    gesture.start = point;
                    gesture.started_at = event.time_stamp();
                    gesture.button = button;
                    gesture.node = node;
                    gesture.moved = false;
                    gesture.moves_camera = touch
                        || button != 0
                        || (self.on_background_press.is_none() || node.is_none())
                            && !self
                                .disable_left_click_panning
                                .is_some_and(|disabled| disabled.get_untracked());
                    Some(true)
                } else {
                    gesture.moved = true;
                    Some(false)
                }
            })
            .flatten();
        let Some(first) = first else { return };
        if let Some(canvas) = self.canvas.get_untracked() {
            let _ = canvas.set_pointer_capture(event.pointer_id());
        }

        self.focused.set(None);
        self.mouse_position(rect, point);
        if first && button == 0 {
            if node.and_then(|id| self.tree.node(id)).is_some_and(|node| {
                node.status.get_untracked().purchase_status == PurchaseStatus::Purchaseable
            }) {
                self.pressed.set(node);
            }
            if touch {
                self.tooltip.set(
                    node.map(|id| TooltipTarget {
                        id,
                        anchor: Some(client),
                    }),
                    true,
                );
            } else if let Some(node) = node.and_then(|id| self.tree.node(id)) {
                if let Some(press) = node.press {
                    press.run(());
                }
            } else if let Some(press) = self.on_background_press {
                press.run(());
            }
        } else {
            self.tooltip.set(None, false);
            self.clear_pressed();
        }
    }

    fn clear_pressed(self) {
        if self.pressed.get_untracked().is_some() {
            self.pressed.set(None);
        }
    }

    fn pointer_move(self, event: PointerEvent) {
        let Some(rect) = self.rect() else { return };
        let point = rect.local((f64::from(event.client_x()), f64::from(event.client_y())));
        let mouse = event.pointer_type() == "mouse";
        let update = self
            .gesture
            .try_update_value(|gesture| {
                let i = gesture
                    .pointers
                    .iter()
                    .position(|pointer| pointer.id == event.pointer_id())?;
                if gesture.pointers.len() == 2 {
                    let before = pinch(&gesture.pointers);
                    gesture.pointers[i].point = point;
                    let after = pinch(&gesture.pointers);
                    let factor = if before.1 > 0.0 {
                        after.1 / before.1
                    } else {
                        1.0
                    };
                    return Some((true, Some((before.0, after.0, factor, (0.25, 2.0)))));
                }

                let previous = gesture.pointers[i].point;
                gesture.pointers[i].point = point;
                if !gesture.moved
                    && (point.0 - gesture.start.0).hypot(point.1 - gesture.start.1) < 5.0
                {
                    return Some((false, None));
                }
                let from = if gesture.moved {
                    previous
                } else {
                    gesture.start
                };
                gesture.moved = true;
                // Panning retains the current zoom, including after a pinch.
                let pan = gesture
                    .moves_camera
                    .then_some((from, point, 1.0, (0.1, 2.0)));
                Some((true, pan))
            })
            .flatten();

        if let Some((moved, camera_move)) = update {
            if moved {
                self.tooltip.set(None, false);
                self.clear_pressed();
                if let Some((from, to, factor, limits)) = camera_move {
                    self.camera
                        .update(|camera| camera.move_anchor(rect.size, from, to, factor, limits));
                }
            }
        } else if mouse && self.focused.get_untracked().is_none() {
            self.hover(rect, point);
        }
        self.mouse_position(rect, point);
    }

    fn end_pointer(self, event: PointerEvent, cancelled: bool) {
        let ended = self
            .gesture
            .try_update_value(|gesture| {
                let i = gesture
                    .pointers
                    .iter()
                    .position(|pointer| pointer.id == event.pointer_id())?;
                gesture.pointers.remove(i);
                gesture.pointers.is_empty().then_some((
                    gesture.node,
                    gesture.button,
                    gesture.moved,
                    gesture.started_at,
                    gesture.start,
                ))
            })
            .flatten();

        let Some((origin, button, moved, started_at, start)) = ended else {
            return;
        };
        let mouse = event.pointer_type() == "mouse";
        let end = self.rect().map(|rect| {
            let point = rect.local((f64::from(event.client_x()), f64::from(event.client_y())));
            if !cancelled {
                self.mouse_position(rect, point);
            }
            (rect, point)
        });
        self.tooltip.set(None, false);
        self.clear_pressed();

        if mouse && button == 0 {
            let release = match origin {
                Some(id) => self.tree.node(id).and_then(|node| node.release),
                None => self.on_background_release,
            };
            if let Some(release) = release {
                release.run(());
            }
        }

        let Some((rect, point)) = end.filter(|_| !cancelled) else {
            return;
        };
        let target = self.hit(rect, point, !mouse);
        let long_press = !mouse
            && origin.is_some()
            && event.time_stamp() - started_at >= TOOLTIP_LONG_PRESS_DURATION.as_millis() as f64;
        if !moved
            && !long_press
            && (point.0 - start.0).hypot(point.1 - start.1) < 5.0
            && origin == target
            && rect.contains(point)
        {
            match (button, target) {
                (0, Some(id)) => {
                    if let Some(node) = self.tree.node(id) {
                        node.activate();
                    }
                }
                (0, None) => {
                    if let Some(on_click) = self.on_background_click {
                        on_click.run(());
                    }
                }
                (2, Some(id)) if mouse && self.alternate_enabled => {
                    if let Some(node) = self.tree.node(id) {
                        node.alternate.run(());
                    }
                }
                _ => {}
            }
        }
        if mouse {
            self.hover(rect, point);
        }
    }

    fn wheel(self, event: WheelEvent) {
        event.prevent_default();
        let Some(rect) = self.rect() else { return };
        if event.delta_y() == 0.0 {
            return;
        }
        let point = rect.local((f64::from(event.client_x()), f64::from(event.client_y())));
        let factor = if event.delta_y() < 0.0 { 1.1 } else { 0.9 };
        self.camera.update(|camera| {
            camera.move_anchor(
                rect.size,
                point,
                point,
                factor,
                (1.0 / self.max_dezoom, 1.0),
            )
        });
        self.mouse_position(rect, point);
        self.focused.set(None);
        self.hover(rect, point);
    }

    fn key_down(self, event: KeyboardEvent) {
        if event.ctrl_key() || event.alt_key() || event.meta_key() {
            return;
        }
        let Some(rect) = self.rect() else { return };
        let key = event.key();
        let direction = match key.as_str() {
            "ArrowLeft" => Some((-1.0, 0.0)),
            "ArrowRight" => Some((1.0, 0.0)),
            "ArrowUp" => Some((0.0, -1.0)),
            "ArrowDown" => Some((0.0, 1.0)),
            _ => None,
        };
        let focus = self.focused.get_untracked();
        let center = (rect.size.0 / 2.0, rect.size.1 / 2.0);
        let origin = self.camera.get_untracked().world(rect.size, center);
        if let Some(direction) = direction {
            let next = self
                .scene
                .with_value(|scene| nearest_node(&scene.borrow().nodes, focus, origin, direction));
            if let Some((id, position)) = next {
                self.focused.set(Some(id));
                let at = self.camera.get_untracked().screen(rect.size, position);
                let margin = 30.0;
                if at.0 < margin
                    || at.0 > rect.size.0 - margin
                    || at.1 < margin
                    || at.1 > rect.size.1 - margin
                {
                    self.camera.update(|camera| camera.center_on(position));
                }
            }
        } else {
            match key.as_str() {
                "Enter" | " " => {
                    if let Some(node) = focus.and_then(|id| self.tree.node(id))
                        && !event.repeat()
                    {
                        node.activate();
                    }
                }
                "ContextMenu" | "F10"
                    if self.alternate_enabled && (key == "ContextMenu" || event.shift_key()) =>
                {
                    if let Some(node) = focus.and_then(|id| self.tree.node(id))
                        && !event.repeat()
                    {
                        node.alternate.run(());
                    }
                }
                "+" | "=" | "-" => {
                    let factor = if key == "-" { 0.9 } else { 1.1 };
                    let at = focus
                        .and_then(|id| self.tree.node(id))
                        .map_or(center, |node| {
                            self.camera
                                .get_untracked()
                                .screen(rect.size, position(&node.specs.get_untracked()))
                        });
                    self.camera.update(|camera| {
                        camera.move_anchor(rect.size, at, at, factor, (1.0 / self.max_dezoom, 1.0))
                    });
                }
                _ => return,
            }
        }
        event.prevent_default();
        event.stop_propagation();
        if let Some(id) = self.focused.get_untracked()
            && let Some(node) = self.tree.node(id)
        {
            let at = self
                .camera
                .get_untracked()
                .screen(rect.size, position(&node.specs.get_untracked()));
            self.tooltip.set(
                Some(TooltipTarget {
                    id,
                    anchor: Some((rect.origin.0 + at.0 + 8.0, rect.origin.1 + at.1 + 8.0)),
                }),
                false,
            );
        }
    }
}

fn pinch(pointers: &[Pointer]) -> (Point, f64) {
    let a = pointers[0].point;
    let b = pointers[1].point;
    (
        ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
        (a.0 - b.0).hypot(a.1 - b.1),
    )
}

fn nearest_node(
    nodes: &[PaintedNode],
    focused: Option<PassiveNodeId>,
    center: Point,
    direction: Point,
) -> Option<(PassiveNodeId, Point)> {
    let current = focused.and_then(|id| nodes.iter().find(|node| node.id == id));
    let origin = current.map_or(center, |node| position(&node.specs));
    nodes
        .iter()
        .filter_map(|node| {
            let at = position(&node.specs);
            let delta = (at.0 - origin.0, at.1 - origin.1);
            let distance = delta.0.powi(2) + delta.1.powi(2);
            let forward = delta.0 * direction.0 + delta.1 * direction.1;
            if current.is_some() && forward <= 0.0 {
                return None;
            }
            let score = if current.is_some() {
                distance / forward.sqrt()
            } else {
                distance
            };
            Some((node.id, at, score))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(id, at, _)| (id, at))
}
