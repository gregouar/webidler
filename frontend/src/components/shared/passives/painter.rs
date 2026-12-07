use std::{collections::HashMap, sync::Arc};

use js_sys::futures::JsFuture;
use leptos::{
    prelude::*,
    task::spawn_local,
    web_sys::{
        CanvasRenderingContext2d as Context, HtmlCanvasElement, HtmlImageElement, ImageData,
        wasm_bindgen::{Clamped, JsCast},
    },
};
use shared::data::passive::{PassiveNodeId, PassiveNodeSpecs, PassiveNodeType};

use crate::{assets::img_asset, components::settings::GraphicsQuality};

use super::{MetaStatus, NodeStatus, PurchaseStatus, status_color};

pub(super) type Point = (f64, f64);

pub(super) fn position(specs: &PassiveNodeSpecs) -> Point {
    (specs.x * 10.0, -specs.y * 10.0)
}

fn radius(size: u8) -> f64 {
    20.0 + f64::from(size) * 7.0
}

pub(super) struct PaintedNode {
    pub id: PassiveNodeId,
    pub specs: Arc<PassiveNodeSpecs>,
    pub status: NodeStatus,
}

impl PaintedNode {
    pub fn hit(&self, point: Point, scale: f64, touch: bool) -> Option<f64> {
        let center = position(&self.specs);
        let distance = (point.0 - center.0).powi(2) + (point.1 - center.1).powi(2);
        let hit_radius = radius(self.specs.size) + 14.0;
        let hit_radius = if touch {
            hit_radius.max(22.0 / scale)
        } else {
            hit_radius
        };
        (distance <= hit_radius.powi(2)).then_some(distance)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Highlight {
    center: Point,
    radius: f64,
}

impl Highlight {
    pub fn new(specs: &PassiveNodeSpecs) -> Self {
        Self {
            center: position(specs),
            radius: radius(specs.size) + 2.0,
        }
    }
}

pub(super) fn visible_highlights(
    viewport: Viewport,
    highlights: &[Highlight],
) -> impl Iterator<Item = Highlight> {
    let bounds = viewport.bounds();
    highlights
        .iter()
        .copied()
        .filter(move |highlight| point_visible(highlight.center, bounds, highlight.radius + 1.0))
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct PaintedConnection {
    pub from: Point,
    pub to: Point,
    pub colors: (&'static str, &'static str),
    pub solid: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Camera {
    offset: Point,
    zoom: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            offset: (0.0, 0.0),
            zoom: 0.5,
        }
    }
}

impl Camera {
    fn basis(size: Point) -> f64 {
        size.0.min(size.1) / 1000.0
    }

    pub fn scale(self, size: Point) -> f64 {
        Self::basis(size) * self.zoom
    }

    pub fn screen(self, size: Point, world: Point) -> Point {
        let basis = Self::basis(size);
        (
            size.0 / 2.0 + (self.offset.0 + world.0 * self.zoom) * basis,
            size.1 / 2.0 + (self.offset.1 + world.1 * self.zoom) * basis,
        )
    }

    pub fn world(self, size: Point, screen: Point) -> Point {
        let origin = self.screen(size, (0.0, 0.0));
        let scale = self.scale(size);
        ((screen.0 - origin.0) / scale, (screen.1 - origin.1) / scale)
    }

    pub fn move_anchor(
        &mut self,
        size: Point,
        from: Point,
        to: Point,
        factor: f64,
        limits: (f64, f64),
    ) {
        let zoom = (self.zoom * factor).clamp(limits.0, limits.1);
        if zoom == self.zoom && from == to {
            return;
        }
        let anchor = self.world(size, from);
        self.zoom = zoom;
        let basis = Self::basis(size);
        self.offset = (
            (to.0 - size.0 / 2.0) / basis - anchor.0 * self.zoom,
            (to.1 - size.1 / 2.0) / basis - anchor.1 * self.zoom,
        );
    }

    pub fn center_on(&mut self, world: Point) {
        self.offset = (-world.0 * self.zoom, -world.1 * self.zoom);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Viewport {
    pub size: Point,
    pub camera: Camera,
    pub pixels: (u32, u32),
    pub padding: (u32, u32),
}

impl Viewport {
    pub fn padded(mut self) -> Self {
        let (width, height) = (f64::from(self.pixels.0), f64::from(self.pixels.1));
        // Reserve room to pan at the current resolution, with a bound on the
        // size of the composited layer even on large high-DPI displays.
        let factor = 1.65_f64
            .min(4096.0 / width.max(height))
            .min((10_000_000.0 / (width * height)).sqrt());
        self.padding = (
            (width * (factor - 1.0) / 2.0).floor() as u32,
            (height * (factor - 1.0) / 2.0).floor() as u32,
        );
        self
    }

    pub fn surface_pixels(self) -> (u32, u32) {
        (
            self.pixels.0 + 2 * self.padding.0,
            self.pixels.1 + 2 * self.padding.1,
        )
    }

    fn pixel_ratio(self) -> Point {
        (
            f64::from(self.pixels.0) / self.size.0,
            f64::from(self.pixels.1) / self.size.1,
        )
    }

    pub fn surface_size(self) -> Point {
        let (width, height) = self.surface_pixels();
        let (dx, dy) = self.pixel_ratio();
        (f64::from(width) / dx, f64::from(height) / dy)
    }

    pub fn art_translation(self, cached: Self) -> Option<Point> {
        if self.size != cached.size
            || self.pixels != cached.pixels
            || self.camera.zoom != cached.camera.zoom
        {
            return None;
        }
        let (x, y) = self.camera.screen(self.size, (0.0, 0.0));
        let (old_x, old_y) = cached.camera.screen(self.size, (0.0, 0.0));
        let (dx, dy) = self.pixel_ratio();
        let (px, py) = (f64::from(cached.padding.0), f64::from(cached.padding.1));
        let shift = (((x - old_x) * dx).round(), ((y - old_y) * dy).round());
        (shift.0.abs() <= px && shift.1.abs() <= py)
            .then_some(((shift.0 - px) / dx, (shift.1 - py) / dy))
    }

    fn bounds(self) -> (Point, Point) {
        let (dx, dy) = self.pixel_ratio();
        let pad = (
            f64::from(self.padding.0) / dx,
            f64::from(self.padding.1) / dy,
        );
        (
            self.camera.world(self.size, (-pad.0, -pad.1)),
            self.camera
                .world(self.size, (self.size.0 + pad.0, self.size.1 + pad.1)),
        )
    }

    fn begin(self, context: &Context) {
        let (width, height) = self.surface_pixels();
        let _ = context.reset_transform();
        context.clear_rect(0.0, 0.0, f64::from(width), f64::from(height));

        let (x, y) = self.camera.screen(self.size, (0.0, 0.0));
        let scale = self.camera.scale(self.size);
        let (dx, dy) = self.pixel_ratio();
        let _ = context.set_transform(
            scale * dx,
            0.0,
            0.0,
            scale * dy,
            x * dx + f64::from(self.padding.0),
            y * dy + f64::from(self.padding.1),
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Body {
    kind: PassiveNodeType,
    size: u8,
    socket: bool,
    root: bool,
    status: NodeStatus,
}

impl From<&PaintedNode> for Body {
    fn from(node: &PaintedNode) -> Self {
        Self {
            kind: node.specs.node_type,
            size: node.specs.size,
            socket: node.specs.socket,
            root: node.specs.root_node,
            status: node.status,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct IconStyle {
    size: u8,
    invert: bool,
    tone: Tone,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Tone {
    Full,
    Available,
    Inactive,
    Locked,
}

impl From<NodeStatus> for Tone {
    fn from(status: NodeStatus) -> Self {
        match (status.purchase_status, status.meta_status) {
            (PurchaseStatus::Purchased, _) => Self::Full,
            (PurchaseStatus::Purchaseable, _) => Self::Available,
            (PurchaseStatus::Inactive, MetaStatus::Locked) => Self::Locked,
            (PurchaseStatus::Inactive, _) => Self::Inactive,
        }
    }
}

struct Sprite {
    canvas: HtmlCanvasElement,
    half_size: f64,
    scale: f64,
}

impl Sprite {
    fn new(half_size: f64, scale: f64) -> Option<(Self, Context)> {
        let canvas: HtmlCanvasElement =
            document().create_element("canvas").ok()?.dyn_into().ok()?;
        let scale = scale.min(1024.0 / (2.0 * half_size));
        let pixels = (2.0 * half_size * scale).ceil() as u32;
        canvas.set_width(pixels);
        canvas.set_height(pixels);
        let context = context_2d(&canvas)?;
        let center = f64::from(pixels) / 2.0;
        context
            .set_transform(scale, 0.0, 0.0, scale, center, center)
            .ok()?;
        Some((
            Self {
                canvas,
                half_size: center / scale,
                scale,
            },
            context,
        ))
    }

    fn draw(&self, context: &Context, (x, y): Point, factor: f64) {
        let r = self.half_size * factor;
        let _ = context.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.canvas,
            x - r,
            y - r,
            r * 2.0,
            r * 2.0,
        );
    }
}

#[derive(Default)]
struct Icon {
    source: Option<HtmlImageElement>,
    sprites: HashMap<IconStyle, Sprite>,
}

#[derive(Default)]
pub(super) struct Painter {
    bodies: HashMap<Body, Sprite>,
    icons: HashMap<String, Icon>,
    sprite_scale: f64,
    quality: GraphicsQuality,
}

pub(super) fn context_2d(canvas: &HtmlCanvasElement) -> Option<Context> {
    canvas.get_context("2d").ok().flatten()?.dyn_into().ok()
}

impl Painter {
    #[allow(clippy::too_many_arguments)]
    pub fn paint_tree(
        &mut self,
        context: &Context,
        viewport: Viewport,
        nodes: &[PaintedNode],
        connections: &[PaintedConnection],
        quality: GraphicsQuality,
        show_grid: bool,
        pressed: Option<PassiveNodeId>,
        redraw: Callback<()>,
    ) {
        let device_scale = viewport.camera.scale(viewport.size)
            * (f64::from(viewport.pixels.0) / viewport.size.0)
                .max(f64::from(viewport.pixels.1) / viewport.size.1);
        // Keep the higher resolution until zoom falls below the next lower bucket.
        // Compare effective scales so zooming below the floor can reuse its sprites.
        let sprite_scale =
            if device_scale > self.sprite_scale || device_scale < self.sprite_scale / 4.0 {
                2.0_f64.powf(device_scale.max(0.25).log2().ceil())
            } else {
                self.sprite_scale
            };
        if sprite_scale != self.sprite_scale || quality != self.quality {
            self.sprite_scale = sprite_scale;
            self.quality = quality;
            self.bodies.clear();
            for icon in self.icons.values_mut() {
                icon.sprites.clear();
            }
        }

        viewport.begin(context);
        context.set_image_smoothing_enabled(true);
        let bounds = viewport.bounds();
        if show_grid {
            paint_grid(context, bounds, viewport.camera.zoom);
        }
        paint_connections(context, bounds, connections);

        for node in nodes {
            let at = position(&node.specs);
            if !point_visible(at, bounds, radius(node.specs.size) + 26.0) {
                continue;
            }

            let body = Body::from(node);
            let held = pressed == Some(node.id)
                && body.status.purchase_status == PurchaseStatus::Purchaseable;
            if held {
                context.set_global_alpha(0.65);
            }
            if !self.bodies.contains_key(&body)
                && let Some(sprite) = paint_body(body, self.sprite_scale, quality)
            {
                self.bodies.insert(body, sprite);
            }
            if let Some(sprite) = self.bodies.get(&body) {
                sprite.draw(context, at, 1.0);
            }
            if held {
                context.set_global_alpha(1.0);
            }

            if !node.specs.icon.is_empty() {
                if !self.icons.contains_key(&node.specs.icon) {
                    let source = HtmlImageElement::new().ok();
                    if let Some(image) = &source {
                        image.set_src(&img_asset(&node.specs.icon));
                        let decoded = image.decode();
                        spawn_local(async move {
                            let _ = JsFuture::from(decoded).await;
                            redraw.try_run(());
                        });
                    }
                    self.icons.insert(
                        node.specs.icon.clone(),
                        Icon {
                            source,
                            sprites: HashMap::new(),
                        },
                    );
                }
                let icon = self.icons.get_mut(&node.specs.icon).expect("icon cached");
                let style = IconStyle {
                    size: body.size,
                    invert: !body.socket,
                    tone: body.status.into(),
                };
                if !icon.sprites.contains_key(&style)
                    && let Some(image) = &icon.source
                    && image.complete()
                    && image.natural_width() > 0
                    && let Some(sprite) = paint_icon(image, style, self.sprite_scale, quality)
                {
                    icon.sprites.insert(style, sprite);
                }
                if let Some(sprite) = icon.sprites.get(&style) {
                    sprite.draw(context, at, if held { 0.9 } else { 1.0 });
                }
            }

            if body.socket {
                circle(context, at, radius(body.size) - 6.0);
                context.set_stroke_style_str("rgb(80, 80, 80)");
                context.set_line_width(1.0);
                context.stroke();
            }
        }
    }
}

pub(super) fn paint_highlights(
    context: &Context,
    viewport: Viewport,
    highlights: impl Iterator<Item = Highlight>,
) {
    viewport.begin(context);
    context.set_fill_style_str("rgba(232, 121, 249, 0.4)");
    context.set_stroke_style_str("#d946ef");
    context.set_line_width(2.0);
    for highlight in highlights {
        circle(context, highlight.center, highlight.radius);
        context.fill();
        context.stroke();
    }
}

pub(super) fn paint_overlay(
    context: &Context,
    viewport: Viewport,
    focused: Option<&PaintedNode>,
    selection: Option<(Point, Point)>,
) {
    viewport.begin(context);
    if let Some(node) = focused {
        let at = position(&node.specs);
        let scale = viewport.camera.scale(viewport.size);
        circle(context, at, radius(node.specs.size) + 4.0 / scale);
        context.set_line_width(2.0 / scale);
        context.set_stroke_style_str("#fde68a");
        context.stroke();
    }

    if let Some((start, end)) = selection {
        let x = start.0.min(end.0);
        let y = start.1.min(end.1);
        let width = (end.0 - start.0).abs();
        let height = (end.1 - start.1).abs();
        context.set_fill_style_str("rgba(0, 165, 215, 0.2)");
        context.set_stroke_style_str("rgb(0, 165, 215)");
        context.set_line_width(1.0);
        context.fill_rect(x, y, width, height);
        context.stroke_rect(x, y, width, height);
    }
}

fn point_visible((x, y): Point, (min, max): (Point, Point), margin: f64) -> bool {
    x + margin >= min.0 && x - margin <= max.0 && y + margin >= min.1 && y - margin <= max.1
}

fn segment_visible(start: Point, end: Point, (min, max): (Point, Point)) -> bool {
    start.0.max(end.0) >= min.0 - 3.0
        && start.0.min(end.0) <= max.0 + 3.0
        && start.1.max(end.1) >= min.1 - 3.0
        && start.1.min(end.1) <= max.1 + 3.0
}

fn circle(context: &Context, (x, y): Point, radius: f64) {
    context.begin_path();
    let _ = context.arc(x, y, radius, 0.0, std::f64::consts::TAU);
}

fn line(context: &Context, from: Point, to: Point) {
    context.move_to(from.0, from.1);
    context.line_to(to.0, to.1);
}

fn paint_grid(context: &Context, (min, max): (Point, Point), zoom: f64) {
    let step = if zoom < 0.5 {
        100.0
    } else if zoom < 1.0 {
        50.0
    } else {
        25.0
    };
    let min = (min.0.max(-5000.0), min.1.max(-5000.0));
    let max = (max.0.min(5000.0), max.1.min(5000.0));
    if min.0 > max.0 || min.1 > max.1 {
        return;
    }
    context.begin_path();
    let mut x = (min.0 / step).ceil() * step;
    while x <= max.0 {
        line(context, (x, min.1), (x, max.1));
        x += step;
    }
    let mut y = (min.1 / step).ceil() * step;
    while y <= max.1 {
        line(context, (min.0, y), (max.0, y));
        y += step;
    }
    context.set_stroke_style_str("#555");
    context.set_line_width(1.0);
    context.stroke();
}

fn paint_connections(context: &Context, bounds: (Point, Point), connections: &[PaintedConnection]) {
    let dash = js_sys::Array::of2(&4.into(), &3.into());
    let solid = js_sys::Array::new();
    context.set_line_cap("round");

    for group in connections.chunk_by(|a, b| a.solid == b.solid && a.colors == b.colors) {
        let style = &group[0];
        let visible = group
            .iter()
            .filter(|edge| segment_visible(edge.from, edge.to, bounds));
        let _ = context.set_line_dash(if style.solid { &solid } else { &dash });
        context.set_line_width(if style.solid { 3.0 } else { 2.0 });
        let (start, end) = style.colors;
        if start == end {
            context.begin_path();
            context.set_stroke_style_str(start);
            for edge in visible {
                line(context, edge.from, edge.to);
            }
            context.stroke();
        } else {
            for edge in visible {
                context.begin_path();
                let gradient =
                    context.create_linear_gradient(edge.from.0, edge.from.1, edge.to.0, edge.to.1);
                let _ = gradient.add_color_stop(0.0, start);
                let _ = gradient.add_color_stop(1.0, end);
                context.set_stroke_style_canvas_gradient(&gradient);
                line(context, edge.from, edge.to);
                context.stroke();
            }
        }
    }
    let _ = context.set_line_dash(&solid);
}

fn node_color(kind: PassiveNodeType) -> &'static str {
    match kind {
        PassiveNodeType::Attack => "#8b1e1e",
        PassiveNodeType::Life => "#386641",
        PassiveNodeType::Spell => "#533ea9",
        PassiveNodeType::Armor => "#5e5e5e",
        PassiveNodeType::Critical => "#ea6110",
        PassiveNodeType::Mana => "#3e5ba9",
        PassiveNodeType::Gold => "goldenrod",
        PassiveNodeType::Physical => "#2e2929",
        PassiveNodeType::Poison => "#98bb1b",
        PassiveNodeType::Fire => "#da5011",
        PassiveNodeType::Storm => "#dac611",
        PassiveNodeType::Status => "#3ea9a4",
        PassiveNodeType::Utility => "#973ea9",
    }
}

fn fill_gradient(context: &Context, r: f64, center: f64, stops: &[(f32, &str)]) {
    if let Ok(gradient) =
        context.create_radial_gradient(center * r, center * r, 0.0, center * r, center * r, r)
    {
        for &(offset, color) in stops {
            let _ = gradient.add_color_stop(offset, color);
        }
        circle(context, (0.0, 0.0), r);
        context.set_fill_style_canvas_gradient(&gradient);
        context.fill();
    }
}

fn paint_body(body: Body, scale: f64, quality: GraphicsQuality) -> Option<Sprite> {
    use MetaStatus::*;
    use PurchaseStatus::*;

    let r = radius(body.size);
    let (sprite, context) = Sprite::new(r + 23.0, scale)?;
    let color = status_color(body.status.purchase_status, body.status.meta_status);
    let blur = match (body.status.purchase_status, body.status.meta_status) {
        (Inactive, Normal) => 0.0,
        (Purchased, Ascended | Locked) => 6.0,
        (Purchased, Normal) | (Purchaseable, Ascended) => 4.0,
        _ => 2.0,
    };
    let glow = match quality {
        GraphicsQuality::High => blur * 2.0,
        GraphicsQuality::Medium => blur,
        GraphicsQuality::Low => 0.0,
    };
    context.set_shadow_color(color);
    context.set_shadow_blur(glow * sprite.scale);
    context.set_stroke_style_str(color);
    if body.root {
        circle(&context, (0.0, 0.0), r + 5.0);
        context.set_fill_style_str("black");
        context.set_line_width(2.0);
        context.fill();
        context.stroke();
    }
    circle(&context, (0.0, 0.0), r);
    context.set_fill_style_str(node_color(body.kind));
    context.set_line_width(3.0);
    context.fill();
    context.stroke();
    context.set_shadow_color("transparent");
    fill_gradient(
        &context,
        r,
        0.0,
        &[
            (0.2, "transparent"),
            (0.7, "rgba(0, 0, 0, 0.5)"),
            (1.0, "rgba(0, 0, 0, 0.8)"),
        ],
    );
    if body.socket {
        fill_gradient(
            &context,
            r - 1.5,
            -0.4,
            &[(0.0, "#afafaf"), (0.7, "#303030"), (1.0, "#141414")],
        );
        fill_gradient(
            &context,
            r - 6.0,
            0.2,
            &[(0.0, "#474747"), (0.7, "#303030"), (1.0, "#141414")],
        );
        context.set_fill_style_str("rgba(255,255,255,0.4)");
        context.set_font("16px sans-serif");
        context.set_text_align("center");
        context.set_text_baseline("middle");
        let _ = context.fill_text("+", 0.0, 0.0);
    }
    adjust_pixels(&sprite, &context, body.status.into(), None);
    Some(sprite)
}

fn paint_icon(
    image: &HtmlImageElement,
    style: IconStyle,
    scale: f64,
    quality: GraphicsQuality,
) -> Option<Sprite> {
    let r = radius(style.size) - 8.0;
    let (sprite, context) = Sprite::new(r, scale)?;
    let width = f64::from(image.natural_width());
    let height = f64::from(image.natural_height());
    // ViewBox-only SVGs can report a fallback intrinsic size that differs
    // from their raster source. Scale the full image and let the sprite's
    // square backing store crop it around the center.
    let cover = 2.0 * r / width.min(height);
    let width = width * cover;
    let height = height * cover;
    context
        .draw_image_with_html_image_element_and_dw_and_dh(
            image,
            -width / 2.0,
            -height / 2.0,
            width,
            height,
        )
        .ok()?;
    adjust_pixels(&sprite, &context, style.tone, Some(style.invert));
    if quality.uses_heavy_effects() {
        let (shadowed, context) = Sprite::new(r + 7.0, scale)?;
        context.set_shadow_color("black");
        context.set_shadow_offset_x(2.0 * shadowed.scale);
        context.set_shadow_offset_y(2.0 * shadowed.scale);
        context.set_shadow_blur(2.0 * shadowed.scale);
        sprite.draw(&context, (0.0, 0.0), 1.0);
        return Some(shadowed);
    }
    Some(sprite)
}

// Apply color transforms to cached pixels so icons also work in browsers
// without CanvasRenderingContext2D.filter.
fn adjust_pixels(sprite: &Sprite, context: &Context, tone: Tone, icon_inverted: Option<bool>) {
    if tone == Tone::Full && icon_inverted != Some(true) {
        return;
    }
    let (brightness, mut saturation) = match tone {
        Tone::Full => (1.0, 1.0),
        Tone::Available => (1.0, 0.5),
        Tone::Inactive => (0.3, 0.2),
        Tone::Locked => (0.3, 0.5),
    };
    let (mut gain, offset) = if icon_inverted == Some(true) {
        (-brightness, 255.0 * brightness)
    } else {
        (brightness, 0.0)
    };
    // Locked icons have an additional tint before inversion.
    if tone == Tone::Locked && icon_inverted.is_some() {
        gain *= 0.3;
        saturation *= 0.5;
    }
    let width = sprite.canvas.width();
    let height = sprite.canvas.height();
    let Ok(data) = context.get_image_data(0.0, 0.0, f64::from(width), f64::from(height)) else {
        return;
    };
    let mut pixels = data.data().0;
    for pixel in pixels.chunks_exact_mut(4).filter(|pixel| pixel[3] != 0) {
        let gray =
            0.213 * f64::from(pixel[0]) + 0.715 * f64::from(pixel[1]) + 0.072 * f64::from(pixel[2]);
        for channel in &mut pixel[..3] {
            let value = gray + (f64::from(*channel) - gray) * saturation;
            *channel = (value * gain + offset).round() as u8;
        }
    }
    if let Ok(data) = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels), width, height) {
        let _ = context.put_image_data(&data, 0.0, 0.0);
    }
}
