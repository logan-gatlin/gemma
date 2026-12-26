// Changed for Gemma from gpui_renderer_wgpu 0.3.0.

use crate::wgpu_renderer::{edition, instance_bytes};
use anyhow::{Context as _, Result, ensure};
use gpui::{
    AtlasTextureId, DrawOrder, LetterCut, LetterCuts, MonochromeSprite, PathCurve, PathPaint,
    PathTile, PathTiles, PlacedLetters, PolychromeSprite, Pose, PrimitiveKind, Quad, Scene, Shadow,
    Stencil, SubpixelSprite, Underline,
};
use smallvec::SmallVec;
use std::{mem::size_of, num::NonZeroU64, ops::Range, rc::Rc};

pub(crate) const POSING_SHADERS: &str = concat!(
    include_str!("shaders.wgsl"),
    include_str!("shaders_storage.wgsl"),
    include_str!("shaders_posing.wgsl"),
);

const SHADOWS: usize = PrimitiveKind::Shadow as usize;
const QUADS: usize = PrimitiveKind::Quad as usize;
const PAINTS: usize = PrimitiveKind::Path as usize;
const LETTERS: usize = PrimitiveKind::MonochromeSprite as usize;
pub(crate) const TILES: usize = 7;
const CURVES: usize = 8;
const NAMES: usize = 9;

const STRIDES: [usize; 10] = [
    size_of::<Shadow>(),
    size_of::<Quad>(),
    size_of::<PathPaint>(),
    size_of::<Underline>(),
    size_of::<MonochromeSprite>(),
    size_of::<SubpixelSprite>(),
    size_of::<PolychromeSprite>(),
    size_of::<PathTile>(),
    size_of::<PathCurve>(),
    size_of::<u32>(),
];

const PASSES: [&str; 8] = [
    "pose_shadows",
    "pose_quads",
    "pose_paints",
    "pose_underlines",
    "pose_mono_sprites",
    "pose_mono_sprites",
    "pose_poly_sprites",
    "pose_path_tiles",
];

const GROUP: u32 = 64;

pub(crate) fn poses(limits: &wgpu::Limits) -> bool {
    limits.max_storage_buffers_per_shader_stage >= 6
        && limits.max_compute_invocations_per_workgroup >= GROUP
}

pub(crate) struct Batch {
    pub kind: PrimitiveKind,
    pub texture: Option<AtlasTextureId>,
    pub range: Range<u32>,
}

struct List {
    buffer: wgpu::Buffer,
    stride: usize,
    capacity: usize,
    len: usize,
    new: Vec<u8>,
}

impl List {
    fn add<T>(&mut self, records: &[T]) -> u32 {
        let place = self.len as u32;
        self.new
            .extend_from_slice(unsafe { instance_bytes(records) });
        self.len += records.len();
        place
    }

    fn write(&mut self, queue: &wgpu::Queue) {
        if !self.new.is_empty() {
            let start = self.len * self.stride - self.new.len();
            queue.write_buffer(&self.buffer, start as u64, &self.new);
            self.new.clear();
        }
    }
}

#[repr(C)]
struct Run {
    start: u32,
    first: u32,
    named: u32,
    pose: u32,
}

#[derive(Default)]
struct Runs {
    list: Vec<Run>,
    count: u32,
}

impl Runs {
    fn add(&mut self, range: Range<u32>, named: u32, pose: u32) {
        if range.is_empty() {
            return;
        }
        let start = self.count;
        self.count += range.end - range.start;
        if let Some(last) = self.list.last()
            && (last.named, last.pose) == (named, pose)
            && last.first + start - last.start == range.start
        {
            return;
        }
        self.list.push(Run {
            start,
            first: range.start,
            named,
            pose,
        });
    }
}

#[derive(Clone, Copy)]
struct Editions {
    records: u64,
    paths: u64,
}

struct Piece {
    order: DrawOrder,
    kind: PrimitiveKind,
    texture: Option<AtlasTextureId>,
    pose: u32,
    range: Range<u32>,
    only: u32,
}

impl Piece {
    fn key(&self) -> (DrawOrder, PrimitiveKind, u32) {
        let texture = self.texture.map_or(0, |texture| texture.index);
        (self.order, self.kind, texture)
    }
}

pub(crate) struct Posing {
    lists: [List; 10],
    editions: Editions,
    frame: wgpu::Buffer,
    posed: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    passes: [wgpu::ComputePipeline; 8],
    limits: wgpu::Limits,
    runs: [Runs; 8],
}

pub(crate) struct Posed {
    pub batches: Vec<Batch>,
    pub counts: [u32; 8],
    runs: [Range<u64>; 8],
    poses: Range<u64>,
    letters: Range<u64>,
    instances: [Range<u64>; 8],
}

fn storage(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("posing"),
        size,
        usage: usage | wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

fn part(buffer: &wgpu::Buffer, range: Range<u64>) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer,
        offset: range.start,
        size: NonZeroU64::new(range.end - range.start),
    })
}

fn of_paths(list: usize) -> bool {
    [TILES, CURVES].contains(&list)
}

fn growth(scene: &Scene, editions: Editions) -> [usize; 10] {
    let mut sums = [
        scene.shadows.len(),
        scene.quads.len(),
        scene.paths.len(),
        scene.underlines.len(),
        scene.monochrome_sprites.len() + scene.subpixel_sprites.len(),
        0,
        scene.polychrome_sprites.len(),
        0,
        0,
        0,
    ];
    let cut = |sums: &mut [usize; 10], path: &PathTiles| {
        if path.place(editions.paths).is_none() {
            let [tiles, curves] = path.counts();
            sums[TILES] += tiles;
            sums[CURVES] += curves;
        }
    };
    for path in &scene.paths {
        cut(&mut sums, &path.tiles);
    }
    for placed in &scene.stencils {
        let stencil = &placed.stencil;
        if stencil.cuts.get() != editions.paths {
            let paths = stencil.paths.borrow();
            for path in paths.iter().filter_map(|path| path.cut.as_ref()) {
                cut(&mut sums, &path.tiles);
            }
        }
        if stencil.place.get().0 != editions.records {
            sums[SHADOWS] += stencil.shadows.len();
            sums[QUADS] += stencil.quads.len();
            sums[PAINTS] += stencil.paths.borrow().len();
            sums[LETTERS] += stencil.letters.len();
            sums[NAMES] += stencil.names.iter().map(Vec::len).sum::<usize>();
        }
    }
    sums
}

fn pieces(scene: &Scene) -> Vec<Piece> {
    fn live<T>(
        pieces: &mut Vec<Piece>,
        kind: PrimitiveKind,
        parts: &[T],
        place: impl Fn(&T) -> (DrawOrder, Option<AtlasTextureId>),
    ) {
        let mut start = 0;
        for run in parts.chunk_by(|a, b| place(a) == place(b)) {
            let (order, texture) = place(&run[0]);
            let end = start + run.len() as u32;
            pieces.push(Piece {
                order,
                kind,
                texture,
                pose: 0,
                range: start..end,
                only: 0,
            });
            start = end;
        }
    }
    use PrimitiveKind::*;
    let mut pieces = Vec::new();
    live(&mut pieces, Shadow, &scene.shadows, |part| {
        (part.order, None)
    });
    live(&mut pieces, Quad, &scene.quads, |part| (part.order, None));
    live(&mut pieces, Path, &scene.paths, |part| (part.order, None));
    live(&mut pieces, Underline, &scene.underlines, |part| {
        (part.order, None)
    });
    live(
        &mut pieces,
        MonochromeSprite,
        &scene.monochrome_sprites,
        |part| (part.order, Some(part.tile.texture_id)),
    );
    live(
        &mut pieces,
        SubpixelSprite,
        &scene.subpixel_sprites,
        |part| (part.order, Some(part.tile.texture_id)),
    );
    live(
        &mut pieces,
        PolychromeSprite,
        &scene.polychrome_sprites,
        |part| (part.order, Some(part.tile.texture_id)),
    );
    for (pose, placed) in (1..).zip(&scene.stencils) {
        let stencil = &placed.stencil;
        let letters = placed.letters.as_ref();
        let textures = letters.map_or(&[][..], |letters| &letters.textures);
        let mut starts = [0; 4];
        for (order, ends) in (placed.lowest..).zip(&stencil.layers) {
            for column in 0..4 {
                let range = starts[column]..ends[column];
                if range.is_empty() {
                    continue;
                }
                let kind = match Stencil::KINDS[column] {
                    MonochromeSprite if placed.subpixel => SubpixelSprite,
                    kind => kind,
                };
                let mut add = |texture| {
                    pieces.push(Piece {
                        order,
                        kind,
                        texture,
                        pose,
                        range: range.clone(),
                        only: match texture {
                            Some(texture) if textures.len() > 1 => texture.index + 1,
                            _ => 0,
                        },
                    })
                };
                if column == 3 {
                    textures.iter().for_each(|texture| add(Some(*texture)));
                } else {
                    add(None);
                }
            }
            starts = *ends;
        }
    }
    pieces.sort_by_key(Piece::key);
    pieces
}

impl Posing {
    pub fn new(device: &wgpu::Device) -> Self {
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage {
                    read_only: binding != 3,
                },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("posing"),
            entries: &[0, 1, 2, 3, 4, 5].map(entry),
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("posing"),
            source: wgpu::ShaderSource::Wgsl(POSING_SHADERS.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("posing"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let passes = PASSES.map(|name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(name),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        });
        let lists = STRIDES.map(|stride| {
            let capacity = 1024;
            let size = (capacity * stride) as u64;
            List {
                buffer: storage(device, size, wgpu::BufferUsages::COPY_DST),
                stride,
                capacity,
                len: 0,
                new: Vec::new(),
            }
        });
        Self {
            lists,
            editions: Editions {
                records: edition(),
                paths: edition(),
            },
            frame: storage(device, 1 << 20, wgpu::BufferUsages::COPY_DST),
            posed: storage(device, 1 << 22, wgpu::BufferUsages::empty()),
            layout,
            passes,
            limits: device.limits(),
            runs: Default::default(),
        }
    }

    fn make_room(&mut self, device: &wgpu::Device, scene: &Scene) -> Result<()> {
        let new = growth(scene, self.editions);
        let mut full = [false; 2];
        for (kind, (list, new)) in self.lists.iter().zip(new).enumerate() {
            full[usize::from(of_paths(kind))] |= list.len + new > list.capacity;
        }
        if full == [false; 2] {
            return Ok(());
        }
        if full[0] {
            self.editions.records = edition();
        }
        if full[1] {
            self.editions.paths = edition();
        }
        let largest = self.limits.max_storage_buffer_binding_size;
        let largest = largest.min(self.limits.max_buffer_size) as usize;
        let all = self.lists.iter_mut().zip(growth(scene, self.editions));
        for (kind, (list, needed)) in all.enumerate() {
            if !full[usize::from(of_paths(kind))] {
                continue;
            }
            list.len = 0;
            let most = largest / list.stride;
            ensure!(
                needed <= most,
                "scene too large: {needed} records of {} bytes",
                list.stride
            );
            let wanted = (2 * needed).min(most);
            if wanted > list.capacity {
                list.capacity = wanted;
                let size = (wanted * list.stride) as u64;
                list.buffer = storage(device, size, wgpu::BufferUsages::COPY_DST);
            }
        }
        Ok(())
    }

    fn write(&mut self, queue: &wgpu::Queue, scene: &Scene) -> [u32; 7] {
        let (editions, lists) = (self.editions, &mut self.lists);
        let starts = [TILES, CURVES].map(|list| lists[list].len as u32);
        let (mut tiles, mut curves) = (Vec::new(), Vec::new());
        for placed in &scene.stencils {
            let stencil = &placed.stencil;
            let paths = stencil.paths.borrow();
            if stencil.cuts.replace(editions.paths) != editions.paths {
                let placed = paths.iter().map(|path| {
                    let path = &path.cut.as_ref()?.tiles;
                    path.put(editions.paths, starts, &mut tiles, &mut curves);
                    let first = path.place(editions.paths)?;
                    Some(first..first + path.counts()[0] as u32)
                });
                *stencil.tiles.borrow_mut() = placed.map(Option::unwrap_or_default).collect();
            }
            let (known, place) = stencil.place.get();
            let known = known == editions.records;
            if !stencil.recut.take() && known {
                continue;
            }
            let paints: Vec<_> = paths.iter().map(|path| path.paint).collect();
            if known {
                let start = place[2] as usize * STRIDES[PAINTS];
                let paints = unsafe { instance_bytes(&paints) };
                queue.write_buffer(&lists[PAINTS].buffer, start as u64, paints);
                continue;
            }
            let records = [
                lists[SHADOWS].add(&stencil.shadows),
                lists[QUADS].add(&stencil.quads),
                lists[PAINTS].add(&paints),
                lists[LETTERS].add(&stencil.letters),
            ];
            let mut names = (0..4).map(|column| {
                let names = stencil.names[column].iter();
                let names: Vec<_> = names.map(|name| records[column] + name).collect();
                lists[NAMES].add(&names)
            });
            let mut place = [(); 4].map(|()| names.next().unwrap_or_default());
            place[2] = records[2];
            stencil.place.set((editions.records, place));
        }
        for path in &scene.paths {
            (path.tiles).put(editions.paths, starts, &mut tiles, &mut curves);
        }
        lists[TILES].add(&tiles);
        lists[CURVES].add(&curves);
        let kept = lists.each_ref().map(|list| list.len);
        let paints: Vec<_> = scene.paths.iter().map(|path| path.paint).collect();
        let live = [
            lists[SHADOWS].add(&scene.shadows),
            lists[QUADS].add(&scene.quads),
            lists[PAINTS].add(&paints),
            lists[PrimitiveKind::Underline as usize].add(&scene.underlines),
            lists[LETTERS].add(&scene.monochrome_sprites),
            lists[LETTERS].add(&scene.subpixel_sprites),
            lists[PrimitiveKind::PolychromeSprite as usize].add(&scene.polychrome_sprites),
        ];
        for (list, kept) in lists.iter_mut().zip(kept) {
            list.write(queue);
            list.len = kept;
        }
        live
    }

    fn line_up(&mut self, scene: &Scene, live: [u32; 7]) -> Vec<Batch> {
        let edition = self.editions.paths;
        let runs = &mut self.runs;
        for runs in runs.iter_mut() {
            runs.list.clear();
            runs.count = 0;
        }
        let mut batches = Vec::<Batch>::new();
        for piece in pieces(scene) {
            let kind = piece.kind as usize;
            let drawn = if kind == PAINTS { TILES } else { kind };
            let start = runs[drawn].count;
            let parts = piece.range.start as usize..piece.range.end as usize;
            let from = |first: u32| first + piece.range.start..first + piece.range.end;
            let mut path = |paint: u32, tiles: Range<u32>| {
                let number = runs[PAINTS].count;
                runs[PAINTS].add(paint..paint + 1, 0, piece.pose);
                runs[TILES].add(tiles, 0, number);
            };
            if let Some(placed) = piece.pose.checked_sub(1) {
                let placed = &scene.stencils[placed as usize];
                let stencil = &placed.stencil;
                let column = if kind < 3 { kind } else { 3 };
                let first = stencil.place.get().1[column];
                let names = &stencil.names[column][parts];
                if kind == PAINTS {
                    let tiles = stencil.tiles.borrow();
                    for name in names {
                        path(first + name, tiles[Stencil::record(*name)].clone());
                    }
                } else {
                    runs[kind].add(from(first), 1 + piece.only, piece.pose);
                }
            } else if kind == PAINTS {
                for (paint, painted) in from(live[kind]).zip(&scene.paths[parts]) {
                    let first = painted.tiles.place(edition).unwrap_or_default();
                    path(paint, first..first + painted.tiles.counts()[0] as u32);
                }
            } else {
                runs[kind].add(from(live[kind]), 0, 0);
            }
            let end = runs[drawn].count;
            match batches.last_mut() {
                Some(last) if last.kind == piece.kind && last.texture == piece.texture => {
                    last.range.end = end;
                }
                _ => batches.push(Batch {
                    kind: piece.kind,
                    texture: piece.texture,
                    range: start..end,
                }),
            }
        }
        batches
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
    ) -> Result<Posed> {
        self.make_room(device, scene)?;
        let live = self.write(queue, scene);
        let batches = self.line_up(scene, live);

        let mut poses = vec![Pose::default()];
        let mut letters = vec![LetterCut::BLANK];
        let mut tables = SmallVec::<[(*const LetterCuts, u32); 4]>::new();
        for placed in &scene.stencils {
            let mut pose = placed.pose;
            if let Some(PlacedLetters { cuts, .. }) = &placed.letters {
                let known = tables.iter().find(|(table, _)| *table == Rc::as_ptr(cuts));
                pose.letters = known.map(|(_, start)| *start).unwrap_or_else(|| {
                    let start = letters.len() as u32;
                    let cuts = cuts.list.borrow();
                    letters.extend(
                        cuts.iter()
                            .map(|cut| cut.flatten().unwrap_or(LetterCut::BLANK)),
                    );
                    start
                });
                tables.push((Rc::as_ptr(cuts), pose.letters));
            }
            poses.push(pose);
        }

        let alignment = u64::from(self.limits.min_storage_buffer_offset_alignment);
        let arrange = |end: &mut u64, size: usize| {
            let start = end.next_multiple_of(alignment);
            *end = start + (size as u64).max(256);
            start..start + size as u64
        };
        let counts = self.runs.each_ref().map(|runs| runs.count);
        let mut end = 0;
        let run_ranges = (self.runs.each_ref())
            .map(|runs| arrange(&mut end, runs.list.len() * size_of::<Run>()));
        let pose_range = arrange(&mut end, size_of::<Pose>() * poses.len());
        let letter_range = arrange(&mut end, size_of::<LetterCut>() * letters.len());
        if end > self.frame.size() {
            ensure!(
                end <= self.limits.max_buffer_size,
                "scene too large: {end} bytes of runs"
            );
            let size = (2 * end).min(self.limits.max_buffer_size);
            self.frame = storage(device, size, wgpu::BufferUsages::COPY_DST);
        }
        let end = end.next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT);
        let mut data = NonZeroU64::new(end)
            .and_then(|end| queue.write_buffer_with(&self.frame, 0, end))
            .context("could not write the runs of a frame")?;
        let mut put = |range: &Range<u64>, bytes: &[u8]| {
            let range = range.start as usize..range.end as usize;
            data.slice(range).copy_from_slice(bytes);
        };
        for (range, runs) in run_ranges.iter().zip(&self.runs) {
            put(range, unsafe { instance_bytes(&runs.list) });
        }
        put(&pose_range, unsafe { instance_bytes(&poses) });
        put(&letter_range, unsafe { instance_bytes(&letters) });
        drop(data);

        let mut end = 0;
        let mut strides = STRIDES.into_iter();
        let instances = counts.map(|count| {
            let stride = strides.next().unwrap_or_default();
            arrange(&mut end, count.max(1) as usize * stride)
        });
        let largest = u64::from(self.limits.max_storage_buffer_binding_size);
        let groups = self.limits.max_compute_workgroups_per_dimension;
        ensure!(
            end <= self.limits.max_buffer_size
                && instances
                    .iter()
                    .all(|range| range.end - range.start <= largest)
                && counts.iter().all(|count| count.div_ceil(GROUP) <= groups),
            "scene too large: {counts:?} instances"
        );
        if end > self.posed.size() {
            let size = (2 * end).min(self.limits.max_buffer_size);
            self.posed = storage(device, size, wgpu::BufferUsages::empty());
        }
        Ok(Posed {
            batches,
            counts,
            runs: run_ranges,
            poses: pose_range,
            letters: letter_range,
            instances,
        })
    }

    pub fn pose(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, posed: &Posed) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("posing"),
            timestamp_writes: None,
        });
        for (kind, count) in posed.counts.into_iter().enumerate() {
            if count == 0 {
                continue;
            }
            let list = if kind == PrimitiveKind::SubpixelSprite as usize {
                LETTERS
            } else {
                kind
            };
            let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("posing"),
                layout: &self.layout,
                entries: &[
                    entry(0, part(&self.frame, posed.runs[kind].clone())),
                    entry(1, part(&self.frame, posed.poses.clone())),
                    entry(2, self.lists[list].buffer.as_entire_binding()),
                    entry(3, self.instances(posed, kind)),
                    entry(4, part(&self.frame, posed.letters.clone())),
                    entry(5, self.lists[NAMES].buffer.as_entire_binding()),
                ],
            });
            pass.set_pipeline(&self.passes[kind]);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(count.div_ceil(GROUP), 1, 1);
        }
    }

    pub fn instances(&self, posed: &Posed, kind: usize) -> wgpu::BindingResource<'_> {
        part(&self.posed, posed.instances[kind].clone())
    }

    pub fn curves(&self) -> wgpu::BindingResource<'_> {
        self.lists[CURVES].buffer.as_entire_binding()
    }
}
