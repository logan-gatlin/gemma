// Changed for Gemma from gpui_renderer_wgpu 0.3.0.

use crate::wgpu_renderer::{edition, instance_bytes};
use anyhow::{Context as _, Result, ensure};
use gpui::{
    AtlasTextureId, DrawOrder, LetterCut, LetterCuts, MonochromeSprite, PathCurve, PathPaint,
    PathTile, PathTiles, PlacedStack, PolychromeSprite, Pose, PrimitiveKind, Quad, Scene, Shadow,
    Stencil, SubpixelSprite, Underline,
};
use smallvec::SmallVec;
use std::{
    array::from_fn,
    cmp::Reverse,
    mem::{self, size_of},
    num::NonZeroU64,
    ops::Range,
    rc::Rc,
};

pub(crate) const POSING_SHADERS: &str = concat!(
    include_str!("shaders.wgsl"),
    include_str!("shaders_storage.wgsl"),
    include_str!("shaders_posing.wgsl"),
);

const SHADOWS: usize = PrimitiveKind::Shadow as usize;
const QUADS: usize = PrimitiveKind::Quad as usize;
const PAINTS: usize = PrimitiveKind::Path as usize;
const LETTERS: usize = PrimitiveKind::MonochromeSprite as usize;
const COLUMNS: [usize; 4] = [SHADOWS, QUADS, PAINTS, LETTERS];
pub const TILES: usize = 7;
pub const CURVES: usize = 8;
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

const SPACES: [usize; 10] = [
    1 << 10,
    1 << 14,
    1 << 12,
    1 << 10,
    1 << 13,
    1 << 10,
    1 << 10,
    1 << 16,
    1 << 18,
    1 << 15,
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

const RECORDS: usize = 0;
const PATHS: usize = 1;

const GROUP: u32 = 64;
const LARGE: usize = 1 << 16;
const COPIED: wgpu::BufferUsages = wgpu::BufferUsages::COPY_DST.union(wgpu::BufferUsages::COPY_SRC);

pub(crate) fn poses(limits: &wgpu::Limits) -> bool {
    limits.max_storage_buffers_per_shader_stage >= 6
        && limits.max_compute_invocations_per_workgroup >= GROUP
}

pub(crate) struct Batch {
    pub kind: PrimitiveKind,
    pub texture: Option<AtlasTextureId>,
    pub range: Range<u32>,
}

struct Holes {
    list: Vec<Range<u32>>,
    next: usize,
}

impl Holes {
    fn around(mut used: Vec<Range<u32>>, end: u32) -> Self {
        used.sort_unstable_by_key(|used| used.start);
        used.push(end..end);
        let mut start = 0;
        let mut list = Vec::new();
        for used in used {
            if start < used.start {
                list.push(start..used.start);
            }
            start = start.max(used.end);
        }
        list.sort_unstable_by_key(|hole| Reverse(hole.end - hole.start));
        Self { list, next: 0 }
    }

    fn take(&mut self, count: u32) -> Option<u32> {
        if count == 0 {
            return Some(0);
        }
        loop {
            let hole = self.list.get_mut(self.next)?;
            if hole.end - hole.start >= count {
                hole.start += count;
                return Some(hole.start - count);
            }
            self.next += 1;
        }
    }

    fn room(&self, count: usize) -> Option<u32> {
        let mut holes = self.list.iter().skip(self.next);
        let wide = holes.find(|hole| hole.len() >= count);
        wide.map_or((count == 0).then_some(0), |hole| Some(hole.start))
    }

    fn total(&self) -> usize {
        self.list.iter().map(Range::len).sum()
    }
}

struct List {
    stride: usize,
    capacity: usize,
    most: usize,
    holes: Holes,
    full: bool,
    new: Vec<u8>,
    spans: Vec<(usize, usize)>,
}

impl List {
    fn new(stride: usize, space: usize, largest: u64) -> Self {
        let most = largest as usize / stride;
        let capacity = most.min(space);
        Self {
            stride,
            capacity,
            most,
            holes: Holes::around(Vec::new(), capacity as u32),
            full: false,
            new: Vec::new(),
            spans: Vec::new(),
        }
    }

    fn grow(&mut self) -> bool {
        let old = self.capacity;
        self.capacity = (2 * old).min(self.most);
        let new = old as u32..self.capacity as u32;
        self.full &= new.is_empty();
        self.holes.list.insert(self.holes.next, new);
        old < self.capacity
    }

    fn room(&mut self, count: usize) -> Option<u32> {
        let place = self.holes.room(count);
        self.full |= place.is_none();
        place
    }

    fn put<T>(&mut self, place: u32, records: &[T]) {
        if records.is_empty() {
            return;
        }
        let (start, end) = (place as usize * self.stride, self.new.len());
        let follows = |&(last, from): &(usize, usize)| last + end - from == start;
        if !self.spans.last().is_some_and(follows) {
            self.spans.push((start, end));
        }
        self.new
            .extend_from_slice(unsafe { instance_bytes(records) });
    }

    fn size(&self) -> u64 {
        (self.capacity * self.stride) as u64
    }

    fn sent(&self) -> impl Iterator<Item = (usize, &[u8])> {
        let ends = self.spans.iter().skip(1).map(|(_, end)| *end);
        let ends = ends.chain([self.new.len()]);
        let spans = self.spans.iter().zip(ends);
        spans.map(|(&(start, from), end)| (start, &self.new[from..end]))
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

    fn spread(&mut self, tiles: &[[u32; 2]], number: u32) {
        let shift = self.count.wrapping_sub(tiles[0][0]);
        let paths = tiles.windows(2).zip(number..);
        let filled = paths.filter(|(ends, _)| ends[1][0] > ends[0][0]);
        self.list.extend(filled.map(|(ends, pose)| Run {
            start: ends[0][0].wrapping_add(shift),
            first: ends[0][1],
            named: 0,
            pose,
        }));
        self.count = tiles[tiles.len() - 1][0].wrapping_add(shift);
    }
}

#[derive(Clone)]
struct Piece {
    order: DrawOrder,
    kind: PrimitiveKind,
    texture: Option<AtlasTextureId>,
    pose: u32,
    part: u32,
    range: Range<u32>,
    only: u32,
}

impl Piece {
    fn key(&self) -> (DrawOrder, PrimitiveKind, u32) {
        let texture = self.texture.map_or(0, |texture| texture.index);
        (self.order, self.kind, texture)
    }
}

pub struct Rooms {
    lists: [List; 10],
    editions: [u64; 2],
    tiles: Vec<PathTile>,
}

pub(crate) struct Posing {
    rooms: Rooms,
    buffers: [wgpu::Buffer; 10],
    frame: wgpu::Buffer,
    posed: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    passes: [wgpu::ComputePipeline; 8],
    pub(super) limits: wgpu::Limits,
    runs: [Runs; 8],
}

struct Copy {
    list: usize,
    from: u64,
    to: u64,
    size: u64,
}

pub(crate) struct Posed {
    copies: Vec<Copy>,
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

fn group(list: usize) -> usize {
    if [TILES, CURVES].contains(&list) {
        PATHS
    } else {
        RECORDS
    }
}

fn counts(stencil: &Stencil) -> [usize; 4] {
    [
        stencil.shadows.len(),
        stencil.quads.len(),
        stencil.paths.borrow().len(),
        stencil.letters.len(),
    ]
}

fn stencils(stacks: &[PlacedStack]) -> impl Iterator<Item = &Stencil> {
    let parts = stacks.iter().flat_map(|placed| &placed.stack.parts);
    parts.map(|part| &*part.stencil)
}

fn named(stencil: &Stencil) -> usize {
    stencil.names.iter().map(Vec::len).sum()
}

fn pieces(scene: &Scene, stacks: &[PlacedStack]) -> Vec<Piece> {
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
                part: 0,
                range: start..end,
                only: 0,
            });
            start = end;
        }
    }
    use PrimitiveKind::*;
    let count = stacks.iter().map(|s| s.cut.pieces.len()).sum::<usize>();
    let mut pieces = Vec::with_capacity(count + 256);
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
    for (pose, placed) in (1..).zip(stacks) {
        pieces.extend(placed.cut.pieces.iter().map(|piece| Piece {
            order: placed.lowest + piece.order,
            kind: piece.kind,
            texture: piece.texture,
            pose,
            part: piece.part,
            range: piece.range.clone(),
            only: piece.only,
        }));
    }
    pieces
}

pub(crate) fn split(scene: &Scene) -> Option<[Scene; 2]> {
    let mut ordered = pieces(scene, &scene.stacks);
    ordered.sort_by_key(Piece::key);
    let divided = ordered.len() == 1;
    if let [piece] = ordered.as_mut_slice() {
        if piece.range.len() < 2 {
            return None;
        }
        let mut rest = piece.clone();
        rest.range.start += piece.range.len() as u32 / 2;
        piece.range.end = rest.range.start;
        ordered.push(rest);
    }
    if ordered.is_empty() {
        return None;
    }
    let half = |pieces: &[Piece]| {
        let mut part = Scene::default();
        let mut cuts = vec![Vec::new(); scene.stacks.len()];
        for piece in pieces {
            if let Some(index) = piece.pose.checked_sub(1) {
                let index = index as usize;
                cuts[index].push(gpui::StackPiece {
                    order: piece.order - scene.stacks[index].lowest,
                    kind: piece.kind,
                    texture: piece.texture,
                    part: piece.part,
                    range: piece.range.clone(),
                    only: piece.only,
                });
                continue;
            }
            let range = piece.range.start as usize..piece.range.end as usize;
            use PrimitiveKind::*;
            match piece.kind {
                Quad => part.quads.extend_from_slice(&scene.quads[range]),
                Shadow => part.shadows.extend_from_slice(&scene.shadows[range]),
                Path => part.paths.extend_from_slice(&scene.paths[range]),
                Underline => part.underlines.extend_from_slice(&scene.underlines[range]),
                MonochromeSprite => part
                    .monochrome_sprites
                    .extend_from_slice(&scene.monochrome_sprites[range]),
                SubpixelSprite => part
                    .subpixel_sprites
                    .extend_from_slice(&scene.subpixel_sprites[range]),
                PolychromeSprite => part
                    .polychrome_sprites
                    .extend_from_slice(&scene.polychrome_sprites[range]),
                Surface | NativeView => unreachable!(),
            }
        }
        for (stack, pieces) in scene.stacks.iter().zip(cuts) {
            if !pieces.is_empty() {
                let mut stack = stack.clone();
                if divided || pieces.len() != stack.cut.pieces.len() {
                    Rc::make_mut(&mut stack.cut).pieces = pieces;
                }
                part.stacks.push(stack);
            }
        }
        part
    };
    let (first, last) = ordered.split_at(ordered.len() / 2);
    Some([half(first), half(last)])
}

fn arranged(pieces: &mut [Piece]) -> Vec<u32> {
    let mut kinds = SmallVec::<[(PrimitiveKind, u32); 16]>::new();
    let mut last = 0;
    for piece in pieces.iter() {
        let (order, kind, texture) = piece.key();
        last = last.max(order);
        if !kinds.contains(&(kind, texture)) {
            kinds.push((kind, texture));
        }
    }
    let rooms = (last as usize + 1) * kinds.len();
    if rooms > 4 * pieces.len() {
        pieces.sort_by_key(Piece::key);
        return (0..pieces.len() as u32).collect();
    }
    kinds.sort_unstable();
    let room = |piece: &Piece| {
        let (order, kind, texture) = piece.key();
        let place = kinds.iter().position(|known| *known == (kind, texture));
        order as usize * kinds.len() + place.unwrap_or_default()
    };
    let mut starts = vec![0u32; rooms + 1];
    let places: Vec<_> = pieces.iter().map(room).collect();
    for place in &places {
        starts[place + 1] += 1;
    }
    for place in 0..rooms {
        starts[place + 1] += starts[place];
    }
    let mut order = vec![0u32; pieces.len()];
    for (number, place) in places.iter().enumerate() {
        order[starts[*place] as usize] = number as u32;
        starts[*place] += 1;
    }
    order
}

impl Rooms {
    pub fn new(largest: u64) -> Self {
        Self {
            lists: from_fn(|list| List::new(STRIDES[list], SPACES[list], largest)),
            editions: [edition(), edition()],
            tiles: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.editions = [edition(), edition()];
        for list in &mut self.lists {
            list.holes = Holes::around(Vec::new(), list.capacity as u32);
            list.full = false;
        }
        self.wrote();
    }

    pub fn sent(&self) -> impl Iterator<Item = (usize, usize, &[u8])> {
        let lists = self.lists.iter().enumerate();
        lists.flat_map(|(number, list)| list.sent().map(move |(at, new)| (number, at, new)))
    }

    pub fn wrote(&mut self) {
        for list in &mut self.lists {
            list.new.clear();
            list.spans.clear();
        }
    }

    fn sweep(&mut self, scene: &Scene, stacks: &[PlacedStack], swept: usize) {
        let old = mem::replace(&mut self.editions[swept], edition());
        let new = self.editions[swept];
        let mut used: [Vec<Range<u32>>; 10] = Default::default();
        let mut keep = |list: usize, start: u32, count: usize| {
            used[list].push(start..start + count as u32);
        };
        if swept == PATHS {
            let mut stay = |path: &PathTiles| {
                if let Some(places) = path.place(old) {
                    let counts = path.counts();
                    keep(TILES, places[0], counts[0]);
                    keep(CURVES, places[1], counts[1]);
                    path.place.set((new, places));
                }
            };
            scene.paths.iter().for_each(|path| stay(&path.tiles));
            for stencil in stencils(stacks) {
                let paths = stencil.paths.borrow();
                let cuts = paths.iter().filter_map(|path| path.cut.as_ref());
                cuts.for_each(|cut| stay(&cut.tiles));
            }
        } else {
            for stencil in stencils(stacks) {
                let (known, places) = stencil.place.get();
                if known == old {
                    let records = COLUMNS.into_iter().zip(places[0]);
                    for ((list, start), count) in records.zip(counts(stencil)) {
                        keep(list, start, count);
                    }
                    keep(NAMES, places[1][0], named(stencil));
                    stencil.place.set((new, places));
                }
            }
        }
        for (kind, (list, used)) in self.lists.iter_mut().zip(used).enumerate() {
            if group(kind) == swept {
                list.holes = Holes::around(used, list.capacity as u32);
                list.full = false;
            }
        }
    }

    fn take<const N: usize>(&mut self, wanted: [(usize, usize); N]) -> Option<[u32; N]> {
        for (list, count) in wanted {
            self.lists[list].room(count)?;
        }
        let mut places = [0; N];
        for (place, (list, count)) in places.iter_mut().zip(wanted) {
            *place = self.lists[list].holes.take(count as u32)?;
        }
        Some(places)
    }

    fn put_path(&mut self, path: &PathTiles) -> Option<Range<u32>> {
        let edition = self.editions[PATHS];
        let [tiles, curves] = path.counts();
        if path.place(edition).is_none() {
            let places = self.take([(TILES, tiles), (CURVES, curves)])?;
            self.tiles.clear();
            self.tiles.extend(path.tiles().iter().map(|tile| PathTile {
                curve_start: places[1] + tile.curve_start,
                ..*tile
            }));
            self.lists[TILES].put(places[0], &self.tiles);
            self.lists[CURVES].put(places[1], path.curves());
            path.place.set((edition, places));
        }
        let [first, _] = path.place(edition)?;
        Some(first..first + tiles as u32)
    }

    fn put_stencil(&mut self, stencil: &Stencil) -> Option<()> {
        let paths = stencil.paths.borrow();
        if stencil.cuts.get() != self.editions[PATHS] {
            let mut tiles = stencil.tiles.borrow_mut();
            tiles.clear();
            let mut before = 0;
            for name in &stencil.names[PAINTS] {
                let placed = match &paths[Stencil::record(*name)].cut {
                    Some(cut) => self.put_path(&cut.tiles)?,
                    None => 0..0,
                };
                tiles.push([before, placed.start]);
                before += placed.end - placed.start;
            }
            tiles.push([before, 0]);
            stencil.cuts.set(self.editions[PATHS]);
        }
        let (known, places) = stencil.place.get();
        let known = known == self.editions[RECORDS];
        if known && !stencil.recut.get() {
            return Some(());
        }
        let paints: Vec<_> = paths.iter().map(|path| path.paint).collect();
        if known {
            self.lists[PAINTS].put(places[0][2], &paints);
            stencil.recut.set(false);
            return Some(());
        }
        let [shadows, quads, painted, letters] = counts(stencil);
        let [shadows, quads, painted, letters, mut start] = self.take([
            (SHADOWS, shadows),
            (QUADS, quads),
            (PAINTS, painted),
            (LETTERS, letters),
            (NAMES, named(stencil)),
        ])?;
        let records = [shadows, quads, painted, letters];
        let lists = &mut self.lists;
        lists[SHADOWS].put(shadows, &stencil.shadows);
        lists[QUADS].put(quads, &stencil.quads);
        lists[PAINTS].put(painted, &paints);
        lists[LETTERS].put(letters, &stencil.letters);
        let mut starts = [0; 4];
        for (column, names) in stencil.names.iter().enumerate() {
            let names: Vec<_> = names.iter().map(|name| records[column] + name).collect();
            lists[NAMES].put(start, &names);
            starts[column] = start;
            start += names.len() as u32;
        }
        stencil.recut.set(false);
        let places = [records, starts];
        stencil.place.set((self.editions[RECORDS], places));
        Some(())
    }

    fn put(&mut self, scene: &Scene, stacks: &[PlacedStack]) -> Option<[u32; 7]> {
        for stencil in stencils(stacks) {
            self.put_stencil(stencil)?;
        }
        for path in &scene.paths {
            self.put_path(&path.tiles)?;
        }
        const UNDERLINES: usize = PrimitiveKind::Underline as usize;
        const PICTURES: usize = PrimitiveKind::PolychromeSprite as usize;
        let lists = &mut self.lists;
        let (letters, subpixel) = (&scene.monochrome_sprites, &scene.subpixel_sprites);
        let paints: Vec<_> = scene.paths.iter().map(|path| path.paint).collect();
        let shadows = lists[SHADOWS].room(scene.shadows.len())?;
        let quads = lists[QUADS].room(scene.quads.len())?;
        let painted = lists[PAINTS].room(paints.len())?;
        let underlines = lists[UNDERLINES].room(scene.underlines.len())?;
        let first = lists[LETTERS].room(letters.len() + subpixel.len())?;
        let pictures = lists[PICTURES].room(scene.polychrome_sprites.len())?;
        let second = first + letters.len() as u32;
        lists[SHADOWS].put(shadows, &scene.shadows);
        lists[QUADS].put(quads, &scene.quads);
        lists[PAINTS].put(painted, &paints);
        lists[UNDERLINES].put(underlines, &scene.underlines);
        lists[LETTERS].put(first, letters);
        lists[LETTERS].put(second, subpixel);
        lists[PICTURES].put(pictures, &scene.polychrome_sprites);
        Some([shadows, quads, painted, underlines, first, second, pictures])
    }

    pub fn make_room(&mut self, scene: &Scene, stacks: &[PlacedStack]) -> Result<[u32; 7]> {
        let (mut swept, mut packed) = ([false; 2], false);
        loop {
            if let Some(live) = self.put(scene, stacks) {
                return Ok(live);
            }
            let full = self.lists.iter().position(|list| list.full);
            let full = full.context("no list is full")?;
            let first = !mem::replace(&mut swept[group(full)], true);
            if first {
                self.sweep(scene, stacks, group(full));
            }
            let list = &mut self.lists[full];
            let roomy = first && list.holes.total() > list.capacity / 4;
            if !roomy && !list.grow() && !first {
                let most = list.capacity;
                ensure!(!packed, "scene too large for {most} records");
                packed = true;
                self.clear();
            }
        }
    }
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
        let limits = device.limits();
        let largest = limits.max_storage_buffer_binding_size;
        let rooms = Rooms::new(largest.min(limits.max_buffer_size));
        let buffers = (rooms.lists.each_ref()).map(|list| storage(device, list.size(), COPIED));
        Self {
            rooms,
            buffers,
            frame: storage(device, 1 << 20, COPIED),
            posed: storage(device, 1 << 23, wgpu::BufferUsages::empty()),
            layout,
            passes,
            limits,
            runs: Default::default(),
        }
    }

    fn line_up(&mut self, scene: &Scene, stacks: &[PlacedStack], live: [u32; 7]) -> Vec<Batch> {
        let edition = self.rooms.editions[PATHS];
        let runs = &mut self.runs;
        for runs in runs.iter_mut() {
            runs.list.clear();
            runs.count = 0;
        }
        let mut batches = Vec::<Batch>::new();
        let mut pieces = pieces(scene, stacks);
        for index in arranged(&mut pieces) {
            let piece = &pieces[index as usize];
            let kind = piece.kind as usize;
            let drawn = if kind == PAINTS { TILES } else { kind };
            let start = runs[drawn].count;
            let parts = piece.range.start as usize..piece.range.end as usize;
            let from = |first: u32| first + piece.range.start..first + piece.range.end;
            if let Some(placed) = piece.pose.checked_sub(1) {
                let stencil = &stacks[placed as usize].stack.parts[piece.part as usize].stencil;
                let column = if kind < 3 { kind } else { 3 };
                let [_, starts] = stencil.place.get().1;
                if kind == PAINTS {
                    let tiles = &stencil.tiles.borrow()[parts.start..=parts.end];
                    let number = runs[PAINTS].count;
                    runs[TILES].spread(tiles, number);
                }
                runs[kind].add(from(starts[column]), 1 + piece.only, piece.pose);
            } else if kind == PAINTS {
                for (paint, painted) in from(live[kind]).zip(&scene.paths[parts]) {
                    let [first, _] = painted.tiles.place(edition).unwrap_or_default();
                    let tiles = first..first + painted.tiles.counts()[0] as u32;
                    let number = runs[PAINTS].count;
                    runs[PAINTS].add(paint..paint + 1, 0, 0);
                    runs[TILES].add(tiles, 0, number);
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

    pub fn clear(&mut self) {
        self.rooms.clear();
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        stacks: &[PlacedStack],
    ) -> Result<Posed> {
        let live = self.rooms.make_room(scene, stacks)?;
        let batches = self.line_up(scene, stacks, live);

        let mut poses = vec![Pose::default()];
        let mut letters = vec![LetterCut::BLANK];
        let mut tables = SmallVec::<[(*const LetterCuts, u32); 4]>::new();
        for placed in stacks {
            let mut pose = placed.pose;
            if let Some(cuts) = &placed.letters {
                let known = tables.iter().find(|(table, _)| *table == Rc::as_ptr(cuts));
                pose.letters = known.map(|(_, start)| *start).unwrap_or_else(|| {
                    let start = letters.len() as u32;
                    tables.push((Rc::as_ptr(cuts), start));
                    let cuts = cuts.list.borrow();
                    letters.extend(
                        cuts.iter()
                            .map(|cut| cut.flatten().unwrap_or(LetterCut::BLANK)),
                    );
                    start
                });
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

        let mut end = 0;
        let run_ranges = (self.runs.each_ref())
            .map(|runs| arrange(&mut end, runs.list.len() * size_of::<Run>()));
        let pose_range = arrange(&mut end, size_of::<Pose>() * poses.len());
        let letter_range = arrange(&mut end, size_of::<LetterCut>() * letters.len());
        let most = self.limits.max_buffer_size;
        ensure!(
            end <= most
                && run_ranges
                    .iter()
                    .chain([&pose_range, &letter_range])
                    .all(|r| r.end - r.start <= largest),
            "scene too large: {end} bytes of runs"
        );
        let (mut copies, mut small) = (Vec::new(), Vec::new());
        for (buffer, list) in self.buffers.iter_mut().zip(&self.rooms.lists) {
            if buffer.size() < list.size() {
                let grown = storage(device, list.size(), COPIED);
                let mut encoder = device.create_command_encoder(&Default::default());
                encoder.copy_buffer_to_buffer(buffer, 0, &grown, 0, buffer.size());
                ensure!(
                    queue.submit([encoder.finish()]).is_some() || cfg!(target_family = "wasm"),
                    "buffer copy did not start"
                );
                *buffer = grown;
            }
        }
        for (list, to, bytes) in self.rooms.sent() {
            let (from, to, size) = (end, to as u64, bytes.len() as u64);
            if bytes.len() >= LARGE || end + size > most {
                queue.write_buffer(&self.buffers[list], to, bytes);
                continue;
            }
            end += size;
            small.push((from..end, bytes));
            copies.push(Copy {
                list,
                from,
                to,
                size,
            });
        }
        if end > self.frame.size() {
            self.frame = storage(device, (2 * end).min(most), COPIED);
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
        for (range, bytes) in small {
            put(&range, bytes);
        }
        drop(data);
        self.rooms.wrote();
        Ok(Posed {
            copies,
            batches,
            counts,
            runs: run_ranges,
            poses: pose_range,
            letters: letter_range,
            instances,
        })
    }

    pub fn pose(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, posed: &Posed) {
        for copy in &posed.copies {
            let list = &self.buffers[copy.list];
            encoder.copy_buffer_to_buffer(&self.frame, copy.from, list, copy.to, copy.size);
        }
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
                    entry(2, self.buffers[list].as_entire_binding()),
                    entry(3, self.instances(posed, kind)),
                    entry(4, part(&self.frame, posed.letters.clone())),
                    entry(5, self.buffers[NAMES].as_entire_binding()),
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
        self.buffers[CURVES].as_entire_binding()
    }
}
