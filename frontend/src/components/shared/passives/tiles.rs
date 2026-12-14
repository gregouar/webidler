use std::collections::HashMap;

use leptos::{
    prelude::*,
    web_sys::{HtmlCanvasElement, HtmlElement, wasm_bindgen::JsCast},
};

use super::painter::{
    Bounds, PaintArea, PaintStyle, PaintedConnection, PaintedNode, Painter, Point, Viewport,
    context_2d,
};

const TILE_PIXELS: u32 = 512;
// Rasterize past the clip so effects and antialiasing continue across tile edges.
const BLEED: u32 = 4;
const MAX_TILES: usize = 96;
const PREFETCH_BUDGET_MS: f64 = 3.0;
const CELL_SIZE: f64 = 512.0;
const MAX_INDEX_CELLS: i64 = 64;

type TileId = (i32, i32);

#[derive(Clone, Copy, PartialEq)]
struct TileRange {
    min: TileId,
    max: TileId,
}

impl TileRange {
    fn visible((x, y): Point, (width, height): (u32, u32)) -> Self {
        Self::covering(
            (
                (-x, -y),
                (f64::from(width) - x - 1.0, f64::from(height) - y - 1.0),
            ),
            f64::from(TILE_PIXELS),
        )
    }

    fn covering(((left, top), (right, bottom)): Bounds, step: f64) -> Self {
        Self {
            min: ((left / step).floor() as i32, (top / step).floor() as i32),
            max: (
                (right / step).floor() as i32,
                (bottom / step).floor() as i32,
            ),
        }
    }

    fn contains(self, (x, y): TileId) -> bool {
        (self.min.0..=self.max.0).contains(&x) && (self.min.1..=self.max.1).contains(&y)
    }

    fn iter(self) -> impl Iterator<Item = TileId> {
        (self.min.1..=self.max.1).flat_map(move |y| (self.min.0..=self.max.0).map(move |x| (x, y)))
    }

    fn expanded(self) -> Self {
        Self {
            min: (self.min.0.saturating_sub(1), self.min.1.saturating_sub(1)),
            max: (self.max.0.saturating_add(1), self.max.1.saturating_add(1)),
        }
    }

    fn small(self) -> bool {
        let width = i64::from(self.max.0) - i64::from(self.min.0) + 1;
        let height = i64::from(self.max.1) - i64::from(self.min.1) + 1;
        width.saturating_mul(height) <= MAX_INDEX_CELLS
    }
}

// Keep paint order identical to the full scene. Large bounds go in a separate
// list so a long editor connection cannot generate an unbounded cell list.
#[derive(Default)]
struct SpatialIndex {
    bounds: Vec<Bounds>,
    cells: HashMap<TileId, Vec<usize>>,
    large: Vec<usize>,
}

impl SpatialIndex {
    fn new(bounds: impl Iterator<Item = Bounds>) -> Self {
        let mut index = Self::default();
        for bounds in bounds {
            let id = index.bounds.len();
            index.bounds.push(bounds);
            let cells = TileRange::covering(bounds, CELL_SIZE);
            if cells.small() {
                for cell in cells.iter() {
                    index.cells.entry(cell).or_default().push(id);
                }
            } else {
                index.large.push(id);
            }
        }
        index
    }

    fn query(&self, ((left, top), (right, bottom)): Bounds) -> Vec<usize> {
        let cells = TileRange::covering(((left, top), (right, bottom)), CELL_SIZE);
        let mut ids = if cells.small() {
            let mut ids = self.large.clone();
            for cell in cells.iter() {
                if let Some(matches) = self.cells.get(&cell) {
                    ids.extend_from_slice(matches);
                }
            }
            ids.sort_unstable();
            ids.dedup();
            ids
        } else {
            (0..self.bounds.len()).collect()
        };
        ids.retain(|&id| {
            let ((x0, y0), (x1, y1)) = self.bounds[id];
            x1 >= left && y1 >= top && x0 <= right && y0 <= bottom
        });
        ids
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Scale {
    ratio: Point,
    css: f64,
    zoom: f64,
}

impl Scale {
    fn new(viewport: Viewport) -> Self {
        Self {
            ratio: viewport.pixel_ratio(),
            css: viewport.camera.scale(viewport.size),
            zoom: viewport.camera.zoom,
        }
    }

    fn area(self, (x, y): TileId) -> PaintArea {
        let device_scale = (self.ratio.0 * self.css, self.ratio.1 * self.css);
        let pixels = TILE_PIXELS + 2 * BLEED;
        let left = f64::from(x) * f64::from(TILE_PIXELS) - f64::from(BLEED);
        let top = f64::from(y) * f64::from(TILE_PIXELS) - f64::from(BLEED);
        PaintArea {
            bounds: (
                (left / device_scale.0, top / device_scale.1),
                (
                    (left + f64::from(pixels)) / device_scale.0,
                    (top + f64::from(pixels)) / device_scale.1,
                ),
            ),
            pixels: (pixels, pixels),
            device_scale,
            css_scale: self.css,
            zoom: self.zoom,
        }
    }
}

struct TileSurface {
    element: HtmlElement,
    canvas: HtmlCanvasElement,
    mounted: bool,
}

impl TileSurface {
    fn new((x, y): TileId) -> Option<Self> {
        let element: HtmlElement = document().create_element("div").ok()?.dyn_into().ok()?;
        let canvas: HtmlCanvasElement =
            document().create_element("canvas").ok()?.dyn_into().ok()?;
        let pixels = TILE_PIXELS + 2 * BLEED;
        element.style().set_css_text(&format!(
            "position:absolute;overflow:hidden;left:{}px;top:{}px;width:{TILE_PIXELS}px;height:{TILE_PIXELS}px",
            i64::from(x) * i64::from(TILE_PIXELS),
            i64::from(y) * i64::from(TILE_PIXELS),
        ));
        HtmlElement::style(&canvas).set_css_text(&format!(
            "position:absolute;display:block;max-width:none;left:-{BLEED}px;top:-{BLEED}px;width:{pixels}px;height:{pixels}px",
        ));
        canvas.set_width(pixels);
        canvas.set_height(pixels);
        element.append_child(&canvas).ok()?;
        Some(Self {
            element,
            canvas,
            mounted: false,
        })
    }

    fn mount(&mut self, parent: &HtmlElement) {
        if !self.mounted {
            self.mounted = parent.append_child(&self.element).is_ok();
        }
    }

    fn unmount(&mut self) {
        if self.mounted {
            self.element.remove();
            self.mounted = false;
        }
    }
}

#[derive(Default)]
struct Tile {
    surface: Option<TileSurface>,
    nodes: Vec<PaintedNode>,
    edges: Vec<PaintedConnection>,
    style: Option<PaintStyle>,
    needs_check: bool,
    icon_changed: bool,
    last_used: u64,
}

impl Tile {
    fn unmount(&mut self) {
        if let Some(surface) = self.surface.as_mut() {
            surface.unmount();
        }
    }
}

#[derive(Default)]
pub(super) struct Tiles {
    tiles: HashMap<TileId, Tile>,
    node_index: SpatialIndex,
    edge_index: SpatialIndex,
    painter: Painter,
    scale: Option<Scale>,
    origin: Option<Point>,
    direction: Point,
    visible: Option<TileRange>,
    frame: u64,
    work_pending: bool,
}

pub(super) struct TileScene<'a> {
    pub nodes: &'a [PaintedNode],
    pub edges: &'a [PaintedConnection],
    pub style: PaintStyle,
    pub redraw_icon: Callback<String>,
}

impl Tiles {
    pub fn index_nodes(&mut self, nodes: &[PaintedNode]) {
        self.node_index = SpatialIndex::new(nodes.iter().map(PaintedNode::bounds));
    }

    pub fn index_edges(&mut self, edges: &[PaintedConnection]) {
        self.edge_index = SpatialIndex::new(edges.iter().copied().map(PaintedConnection::bounds));
    }

    pub fn invalidate(&mut self) {
        for tile in self.tiles.values_mut() {
            tile.needs_check = true;
        }
        self.work_pending = true;
    }

    pub fn invalidate_icon(&mut self, icon: &str) -> bool {
        let mut found = false;
        for tile in self.tiles.values_mut() {
            if tile.nodes.iter().any(|node| node.specs.icon == icon) {
                tile.needs_check = true;
                tile.icon_changed = true;
                found = true;
            }
        }
        self.work_pending |= found;
        found
    }

    pub fn update(
        &mut self,
        parent: &HtmlElement,
        viewport: Viewport,
        scene: TileScene<'_>,
    ) -> bool {
        let scale = Scale::new(viewport);
        let (ratio_x, ratio_y) = scale.ratio;
        let (x, y) = viewport.camera.screen(viewport.size, (0.0, 0.0));
        let origin = ((x * ratio_x).round(), (y * ratio_y).round());
        if self.scale != Some(scale) {
            self.tiles.values_mut().for_each(Tile::unmount);
            self.tiles.clear();
            self.scale = Some(scale);
            self.visible = None;
            self.origin = None;
            self.direction = (0.0, 0.0);
        }
        if self.origin != Some(origin) {
            if let Some(previous) = self.origin {
                // World tiles move opposite to the camera.
                self.direction = (previous.0 - origin.0, previous.1 - origin.1);
            }
            self.origin = Some(origin);
            // Convert the shared integer tile grid to CSS pixels once so
            // fractional DPR does not introduce gaps between adjacent tiles.
            let _ = parent.style().set_property(
                "transform",
                &format!(
                    "translate3d({}px, {}px, 0) scale({}, {})",
                    origin.0 / ratio_x,
                    origin.1 / ratio_y,
                    1.0 / ratio_x,
                    1.0 / ratio_y,
                ),
            );
        }

        let visible = TileRange::visible(origin, viewport.pixels);
        let changed = self.visible != Some(visible);
        if !changed && !self.work_pending {
            return false;
        }
        self.visible = Some(visible);
        self.frame += 1;
        if changed {
            for (&id, tile) in &mut self.tiles {
                if !visible.contains(id) {
                    tile.unmount();
                }
            }
        }

        let performance = window().performance();
        let start = performance.as_ref().map(|clock| clock.now());
        for id in visible.iter() {
            if let Some(surface) = self
                .prepare(id, scale, &scene)
                .and_then(|tile| tile.surface.as_mut())
            {
                surface.mount(parent);
            }
        }

        let warm = visible.expanded();
        let center = (
            (f64::from(visible.min.0) + f64::from(visible.max.0)) / 2.0,
            (f64::from(visible.min.1) + f64::from(visible.max.1)) / 2.0,
        );
        let mut pending = warm
            .iter()
            .filter(|id| !visible.contains(*id))
            .filter(|id| self.tiles.get(id).is_none_or(|tile| tile.needs_check))
            .collect::<Vec<_>>();
        let distance = |&(x, y): &TileId| {
            (f64::from(x) - center.0).powi(2) + (f64::from(y) - center.1).powi(2)
        };
        let ahead = |&(x, y): &TileId| {
            let dx = x - x.clamp(visible.min.0, visible.max.0);
            let dy = y - y.clamp(visible.min.1, visible.max.1);
            f64::from(dx) * self.direction.0 + f64::from(dy) * self.direction.1
        };
        pending.sort_unstable_by(|a, b| {
            ahead(b)
                .total_cmp(&ahead(a))
                .then_with(|| distance(a).total_cmp(&distance(b)))
        });
        self.work_pending = false;
        for id in pending {
            let out_of_time = performance
                .as_ref()
                .zip(start)
                .is_some_and(|(clock, start)| clock.now() - start >= PREFETCH_BUDGET_MS);
            if out_of_time {
                self.work_pending = true;
                break;
            }
            self.prepare(id, scale, &scene);
        }

        if self.tiles.len() > MAX_TILES {
            let mut old = self
                .tiles
                .iter()
                .filter(|(id, _)| !visible.contains(**id))
                .map(|(&id, tile)| (warm.contains(id), tile.last_used, id))
                .collect::<Vec<_>>();
            old.sort_unstable();
            for (_, _, id) in old.into_iter().take(self.tiles.len() - MAX_TILES) {
                self.tiles.remove(&id);
            }
        }
        self.work_pending
    }

    fn prepare(&mut self, id: TileId, scale: Scale, scene: &TileScene<'_>) -> Option<&mut Tile> {
        let tile = self.tiles.entry(id).or_insert_with(|| Tile {
            needs_check: true,
            ..Tile::default()
        });
        tile.last_used = self.frame;
        if !tile.needs_check {
            return Some(tile);
        }

        let area = scale.area(id);
        let node_ids = self.node_index.query(area.bounds);
        let edge_ids = self.edge_index.query(area.bounds);
        let nodes = node_ids.iter().map(|&id| &scene.nodes[id]);
        let edges = edge_ids.iter().map(|&id| scene.edges[id]);
        let mut style = scene.style;
        style.pressed = style
            .pressed
            .filter(|&id| nodes.clone().any(|node| node.id == id));
        if tile.icon_changed
            || tile.style != Some(style)
            || !tile.nodes.iter().eq(nodes.clone())
            || !tile.edges.iter().copied().eq(edges.clone())
        {
            let nodes = nodes.cloned().collect::<Vec<_>>();
            let edges = edges.collect::<Vec<_>>();
            if !style.show_grid && nodes.is_empty() && edges.is_empty() {
                tile.unmount();
                tile.surface = None;
            } else {
                if tile.surface.is_none() {
                    tile.surface = TileSurface::new(id);
                }
                let context = context_2d(&tile.surface.as_ref()?.canvas)?;
                self.painter
                    .paint_tree(&context, area, &nodes, &edges, style, scene.redraw_icon);
            }
            tile.nodes = nodes;
            tile.edges = edges;
            tile.style = Some(style);
            tile.icon_changed = false;
        }
        tile.needs_check = false;
        Some(tile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_tiles_follow_integer_pixel_boundaries() {
        let size = (TILE_PIXELS, TILE_PIXELS);
        assert!(TileRange::visible((0.0, 0.0), size).iter().eq([(0, 0)]));
        assert!(
            TileRange::visible((1.0, 0.0), size)
                .iter()
                .eq([(-1, 0), (0, 0)])
        );
        assert!(
            TileRange::visible((-1.0, 0.0), size)
                .iter()
                .eq([(0, 0), (1, 0)])
        );
    }

    #[test]
    fn spatial_query_keeps_crossing_edges_and_source_order() {
        let bounds = [
            ((-100_000.0, -2.0), (100_000.0, 2.0)),
            ((-10.0, -10.0), (10.0, 10.0)),
            ((-100.0, -100.0), (-75.0, -75.0)),
        ];
        let index = SpatialIndex::new(bounds.into_iter());
        assert_eq!(index.query(((-10.0, -10.0), (10.0, 10.0))), [0, 1]);
    }
}
