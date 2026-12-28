use crate::{WgpuAtlas, wgpu_renderer::instance_bytes};
use gpui::{Bounds, PlacedStack, Primitive, ScaledPixels, Scene, StackCut};
use gpui_util::collections::{FxHashMap, FxHasher};
use std::{
    hash::Hasher,
    rc::{Rc, Weak},
};

const SIDE: usize = 64;

#[derive(Default)]
pub(crate) struct Retained {
    anchors: Vec<(gpui::Point<f32>, f32)>,
    image: Option<wgpu::TextureView>,
    damage: Damage,
}

pub(crate) struct Repaint {
    pub view: wgpu::TextureView,
    pub changes: Option<Changes>,
}

pub(crate) struct Changes {
    pub areas: Vec<[u32; 4]>,
    pub stacks: Vec<PlacedStack>,
}

impl Retained {
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        atlas: &WgpuAtlas,
        scene: &Scene,
        target: &wgpu::Texture,
    ) -> Option<Repaint> {
        let stacks = &scene.stacks;
        if stacks.len() < 16 || !target.usage().contains(wgpu::TextureUsages::COPY_DST) {
            *self = Self::default();
            return None;
        }
        let positions = stacks.iter().map(|s| (s.pose.whole, s.pose.scale));
        let steady = positions
            .clone()
            .zip(&self.anchors)
            .any(|(at, last)| at == *last);
        self.anchors.clear();
        self.anchors.extend(positions);
        if !steady {
            self.image = None;
            return None;
        }
        let size = target.size();
        let areas = self.damage.update(scene, atlas, size);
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
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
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
        })
    }
}

#[derive(Default)]
struct Damage {
    columns: usize,
    rows: usize,
    saved: Vec<u64>,
    dirty: Vec<bool>,
    cuts: Vec<Weak<StackCut>>,
}

impl Damage {
    fn tiles(&self, bounds: Bounds<ScaledPixels>) -> impl Iterator<Item = usize> + use<> {
        let bounds = bounds.dilate(ScaledPixels(2.));
        let columns = self.columns;
        let left = bounds.left().0 as usize / SIDE;
        let right = columns.min(bounds.right().0.ceil() as usize / SIDE + 1);
        let top = bounds.top().0 as usize / SIDE;
        let bottom = self.rows.min(bounds.bottom().0.ceil() as usize / SIDE + 1);
        (top..bottom).flat_map(move |y| y * columns + left..y * columns + right)
    }

    fn changed(&self, stack: &PlacedStack) -> bool {
        self.tiles(stack.bounds).any(|n| self.dirty[n])
    }

    fn update(&mut self, scene: &Scene, atlas: &WgpuAtlas, size: wgpu::Extent3d) -> Vec<[u32; 4]> {
        self.columns = (size.width as usize).div_ceil(SIDE);
        self.rows = (size.height as usize).div_ceil(SIDE);
        let mut tiles = vec![FxHasher::default(); self.columns * self.rows];
        let mut add = |bounds, key: FxHasher| {
            for n in self.tiles(bounds) {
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
                    let mut key = FxHasher::default();
                    match &primitive {
                        Primitive::MonochromeSprite(s) => key.write_u64(texture(s.tile.texture_id)),
                        Primitive::SubpixelSprite(s) => key.write_u64(texture(s.tile.texture_id)),
                        Primitive::PolychromeSprite(s) => key.write_u64(texture(s.tile.texture_id)),
                        _ => {}
                    }
                    key.write_u8(primitive.kind() as u8);
                    key.write(unsafe { instance_bytes(std::slice::from_ref(item)) });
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
            key.write(unsafe { instance_bytes(std::slice::from_ref(&stack.pose)) });
            for part in &stack.stack.parts {
                key.write_u64(part.stencil.revision.get());
            }
            add(stack.bounds, key);
        }
        self.cuts.clear();
        self.cuts
            .extend(scene.stacks.iter().map(|stack| Rc::downgrade(&stack.cut)));
        self.dirty.clear();
        self.saved.resize(tiles.len(), 0);
        for (last, now) in self.saved.iter_mut().zip(tiles) {
            self.dirty.push(*last != now.finish());
            *last = now.finish();
        }
        let mut changes = Vec::new();
        for (y, row) in self.dirty.chunks(self.columns).enumerate() {
            let y = (y * SIDE) as u32;
            let mut x = 0;
            for run in row.chunk_by(|a, b| a == b) {
                let width = (run.len() * SIDE) as u32;
                if run[0] {
                    changes.push([
                        x,
                        y,
                        width.min(size.width - x),
                        (SIDE as u32).min(size.height - y),
                    ]);
                }
                x += width;
            }
        }
        changes
    }
}
