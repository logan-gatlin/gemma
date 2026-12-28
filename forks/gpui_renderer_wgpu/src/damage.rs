use crate::{WgpuAtlas, wgpu_renderer::instance_bytes};
use gpui::{Bounds, PlacedStack, Point, Primitive, ScaledPixels, Scene, StackCut};
use gpui_util::collections::{FxHashMap, FxHasher};
use std::{
    hash::Hasher,
    rc::{Rc, Weak},
};

const SIDE: usize = 64;

#[derive(Default)]
pub(crate) struct Retained {
    scale: Option<f32>,
    image: Option<wgpu::TextureView>,
    damage: Damage,
}

pub(crate) struct Repaint {
    pub view: wgpu::TextureView,
    pub changes: Option<Changes>,
    by: Point<i32>,
}

impl Repaint {
    pub fn shift(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::Texture) -> bool {
        if self.by == Point::default() {
            return false;
        }
        let mut source = self.view.texture().as_image_copy();
        let mut screen = target.as_image_copy();
        let origin = |p: Point<i32>| wgpu::Origin3d {
            x: p.x.max(0) as u32,
            y: p.y.max(0) as u32,
            z: 0,
        };
        source.origin = origin(-self.by);
        screen.origin = origin(self.by);
        let mut size = target.size();
        size.width -= self.by.x.unsigned_abs();
        size.height -= self.by.y.unsigned_abs();
        encoder.copy_texture_to_texture(source, screen, size);
        true
    }
}

pub(crate) struct Changes {
    pub areas: Vec<[u32; 4]>,
    pub stacks: Vec<PlacedStack>,
}

pub(crate) struct Comparison {
    pub unchanged: bool,
    size: wgpu::Extent3d,
    tiles: Vec<FxHasher>,
}

impl Retained {
    pub fn compare(
        &self,
        atlas: &WgpuAtlas,
        scene: &Scene,
        config: &wgpu::SurfaceConfiguration,
    ) -> Option<Comparison> {
        let image = self.image.as_ref()?.texture();
        let size = image.size();
        if scene.stacks.len() < 16
            || self.scale != Some(scene.canvas_scale)
            || self.damage.grid.origin != scene.canvas_origin.map(|v| v % 65536)
            || size.width != config.width
            || size.height != config.height
            || image.format() != config.format
        {
            return None;
        }
        let tiles = Damage::measure(scene, atlas, size, &self.damage.grid);
        let unchanged = tiles
            .iter()
            .map(Hasher::finish)
            .eq(self.damage.saved.iter().copied());
        Some(Comparison {
            unchanged,
            size,
            tiles,
        })
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        atlas: &WgpuAtlas,
        scene: &Scene,
        target: &wgpu::Texture,
        comparison: Option<Comparison>,
    ) -> Option<Repaint> {
        let stacks = &scene.stacks;
        if stacks.len() < 16 || !target.usage().contains(wgpu::TextureUsages::COPY_DST) {
            *self = Self::default();
            return None;
        }
        let origin = scene.canvas_origin.map(|v| v % 65536);
        if self.scale.replace(scene.canvas_scale) != Some(scene.canvas_scale) {
            self.image = None;
            return None;
        }
        let size = target.size();
        let by = origin - self.damage.grid.origin;
        if by != Point::default()
            && (!target.usage().contains(wgpu::TextureUsages::COPY_SRC)
                || by.x.unsigned_abs() >= size.width
                || by.y.unsigned_abs() >= size.height)
        {
            self.damage.grid = Grid::new(origin, size);
            self.image = None;
            return None;
        }
        let grid = Grid::new(origin, size);
        let tiles = comparison
            .filter(|c| c.size == size)
            .map(|c| c.tiles)
            .unwrap_or_else(|| Damage::measure(scene, atlas, size, &grid));
        let areas = self.damage.update(scene, size, grid, tiles);
        let pixels: u32 = areas.iter().map(|[_, _, w, h]| w * h).sum();
        if pixels >= size.width * size.height / 2 {
            self.image = None;
            return None;
        }
        let partial = self.image.as_ref().is_some_and(|image| {
            image.texture().size() == size && image.texture().format() == target.format()
        });
        if !partial {
            let image = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("retained"),
                texture_binding_view_dimension: None,
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: target.format(),
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.image = Some(image.create_view(&Default::default()));
        }
        let changes = partial.then(|| Changes {
            areas,
            stacks: stacks
                .iter()
                .filter(|s| self.damage.changed(s))
                .cloned()
                .collect(),
        });
        Some(Repaint {
            view: self.image.clone()?,
            changes,
            by: if partial { by } else { Point::default() },
        })
    }
}

#[derive(Default)]
struct Grid {
    origin: Point<i32>,
    inset: Point<usize>,
    columns: usize,
    rows: usize,
}

impl Grid {
    fn new(origin: Point<i32>, size: wgpu::Extent3d) -> Self {
        let inset = origin.map(|v| (-v).rem_euclid(SIDE as i32) as usize);
        Self {
            origin,
            inset,
            columns: (size.width as usize + inset.x).div_ceil(SIDE),
            rows: (size.height as usize + inset.y).div_ceil(SIDE),
        }
    }

    fn tiles(&self, bounds: Bounds<ScaledPixels>) -> impl Iterator<Item = usize> + use<> {
        let bounds = bounds.dilate(ScaledPixels(2.)) + self.inset.map(|v| ScaledPixels(v as f32));
        let columns = self.columns;
        let left = bounds.left().0 as usize / SIDE;
        let right = columns.min(bounds.right().0.ceil() as usize / SIDE + 1);
        let top = bounds.top().0 as usize / SIDE;
        let bottom = self.rows.min(bounds.bottom().0.ceil() as usize / SIDE + 1);
        (top..bottom).flat_map(move |y| y * columns + left..y * columns + right)
    }

    fn start(&self, col: usize, row: usize) -> Point<i32> {
        gpui::point(
            (col * SIDE) as i32 - self.inset.x as i32,
            (row * SIDE) as i32 - self.inset.y as i32,
        )
    }

    fn previous(&self, last: &Self, size: wgpu::Extent3d, index: usize) -> Option<usize> {
        let by = self.origin - last.origin;
        let at = self.start(index % self.columns, index / self.columns);
        let from = at - by;
        let exposed = |start: i32, change: i32, limit: u32| {
            change > 0 && start < 0 || change < 0 && start + SIDE as i32 > limit as i32
        };
        if exposed(from.x, by.x, size.width) || exposed(from.y, by.y, size.height) {
            return None;
        }
        let col = (from.x + last.inset.x as i32) as usize / SIDE;
        let row = (from.y + last.inset.y as i32) as usize / SIDE;
        (col < last.columns && row < last.rows).then(|| row * last.columns + col)
    }

    fn areas(&self, dirty: &[bool], size: wgpu::Extent3d) -> Vec<[u32; 4]> {
        let mut changes = Vec::new();
        for (y, row) in dirty.chunks(self.columns).enumerate() {
            let mut x = 0;
            for run in row.chunk_by(|a, b| a == b) {
                if run[0] {
                    let start = self.start(x, y).map(|n| n.max(0) as u32);
                    let end = self.start(x + run.len(), y + 1).map(|n| n as u32);
                    changes.push([
                        start.x,
                        start.y,
                        size.width.min(end.x) - start.x,
                        size.height.min(end.y) - start.y,
                    ]);
                }
                x += run.len();
            }
        }
        changes
    }
}

#[derive(Default)]
struct Damage {
    grid: Grid,
    saved: Vec<u64>,
    dirty: Vec<bool>,
    cuts: Vec<Weak<StackCut>>,
}

impl Damage {
    fn changed(&self, stack: &PlacedStack) -> bool {
        self.grid.tiles(stack.bounds).any(|n| self.dirty[n])
    }

    fn measure(
        scene: &Scene,
        atlas: &WgpuAtlas,
        size: wgpu::Extent3d,
        grid: &Grid,
    ) -> Vec<FxHasher> {
        let origin = grid.origin;
        let fixed = |key: &mut FxHasher| {
            key.write_i32(origin.x);
            key.write_i32(origin.y);
        };
        let shift = |key: &mut FxHasher, at: &mut Point<ScaledPixels>| {
            key.write_u64((f64::from(at.x.0) - f64::from(origin.x)).to_bits());
            key.write_u64((f64::from(at.y.0) - f64::from(origin.y)).to_bits());
            *at = Point::default();
        };
        let mask = |key: &mut FxHasher, bounds: &mut Bounds<ScaledPixels>| {
            let full = bounds.left().0 <= 0.
                && bounds.top().0 <= 0.
                && bounds.right().0 >= size.width as f32
                && bounds.bottom().0 >= size.height as f32;
            key.write_u8(full as u8);
            if !full {
                shift(key, &mut bounds.origin);
            }
        };
        let mut tiles = vec![FxHasher::default(); grid.columns * grid.rows];
        let mut add = |bounds, key: FxHasher| {
            for n in grid.tiles(bounds) {
                tiles[n].write_u64(key.finish());
            }
        };
        let mut textures = FxHashMap::default();
        let mut texture = |id| {
            *textures.entry(id).or_insert_with(|| {
                atlas
                    .get_texture_info(id)
                    .map_or(u64::MAX, |t| t.generation)
            })
        };
        macro_rules! record {
            ($items:expr) => {
                for item in $items {
                    let primitive = Primitive::from(*item);
                    let mut item = *item;
                    let mut key = FxHasher::default();
                    mask(&mut key, &mut item.content_mask.bounds);
                    let at = &mut item.bounds.origin;
                    if let Primitive::Quad(q) = &primitive
                        && q.background.as_solid().is_some()
                        && q.border_widths == Default::default()
                        && q.corner_radii == Default::default()
                    {
                        let wide =
                            q.bounds.left().0 <= 0. && q.bounds.right().0 >= size.width as f32;
                        let tall =
                            q.bounds.top().0 <= 0. && q.bounds.bottom().0 >= size.height as f32;
                        key.write_u8(wide as u8 | ((tall as u8) << 1));
                        if wide {
                            at.x = ScaledPixels(origin.x as f32);
                        }
                        if tall {
                            at.y = ScaledPixels(origin.y as f32);
                        }
                    }
                    shift(&mut key, at);
                    match &primitive {
                        Primitive::Shadow(_) => fixed(&mut key),
                        Primitive::MonochromeSprite(s) => {
                            key.write_u64(texture(s.tile.texture_id));
                            if s.transformation != gpui::TransformationMatrix::unit() {
                                fixed(&mut key);
                            }
                        }
                        Primitive::SubpixelSprite(s) => {
                            key.write_u64(texture(s.tile.texture_id));
                            if s.transformation != gpui::TransformationMatrix::unit() {
                                fixed(&mut key);
                            }
                        }
                        Primitive::PolychromeSprite(s) => key.write_u64(texture(s.tile.texture_id)),
                        _ => {}
                    }
                    key.write_u8(primitive.kind() as u8);
                    key.write(unsafe { instance_bytes(std::slice::from_ref(&item)) });
                    add(primitive.clipped_bounds(), key);
                }
            };
        }
        record!(&scene.quads);
        record!(&scene.shadows);
        record!(&scene.underlines);
        record!(&scene.monochrome_sprites);
        record!(&scene.subpixel_sprites);
        record!(&scene.polychrome_sprites);
        for path in &scene.paths {
            let mut key = FxHasher::default();
            key.write_u8(gpui::PrimitiveKind::Path as u8);
            key.write_u32(path.order);
            fixed(&mut key);
            key.write(unsafe { instance_bytes(std::slice::from_ref(&path.paint)) });
            key.write_u64(*path.tiles.geometry_hash.get_or_init(|| {
                let mut hash = FxHasher::default();
                hash.write(unsafe { instance_bytes(path.tiles.tiles()) });
                hash.write(unsafe { instance_bytes(path.tiles.curves()) });
                hash.finish()
            }));
            add(Primitive::from(path.clone()).clipped_bounds(), key);
        }
        for stack in &scene.stacks {
            let mut key = FxHasher::default();
            key.write_u32(stack.lowest);
            key.write_usize(Rc::as_ptr(&stack.cut) as usize);
            let mut pose = stack.pose;
            pose.whole -= origin.map(|v| v as f32);
            mask(&mut key, &mut pose.mask);
            mask(&mut key, &mut pose.clip);
            key.write(unsafe { instance_bytes(std::slice::from_ref(&pose)) });
            for part in &stack.stack.parts {
                key.write_u64(part.stencil.revision.get());
            }
            add(stack.bounds, key);
        }
        tiles
    }

    fn update(
        &mut self,
        scene: &Scene,
        size: wgpu::Extent3d,
        grid: Grid,
        tiles: Vec<FxHasher>,
    ) -> Vec<[u32; 4]> {
        self.cuts.clear();
        self.cuts
            .extend(scene.stacks.iter().map(|stack| Rc::downgrade(&stack.cut)));
        self.dirty.clear();
        let mut next = Vec::with_capacity(tiles.len());
        for (i, tile) in tiles.into_iter().enumerate() {
            let previous = if grid.origin == self.grid.origin {
                self.saved.get(i)
            } else {
                grid.previous(&self.grid, size, i)
                    .and_then(|n| self.saved.get(n))
            };
            let hash = tile.finish();
            self.dirty.push(previous != Some(&hash));
            next.push(hash);
        }
        self.grid = grid;
        self.saved = next;
        self.grid.areas(&self.dirty, size)
    }
}
