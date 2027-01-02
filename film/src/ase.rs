mod blend;

use flate2::read::ZlibDecoder;
use std::{collections::HashMap, fs::File, io::Read, path::Path, sync::Arc};

const BROKEN: &str = "This Aseprite file is damaged or too large.";
const MAX: usize = 128 << 20;
type Color = [u8; 4];
type Palette = [Color; 256];
pub type Image = (u32, u32, Vec<u8>);

struct Data<'a>(&'a [u8]);
impl<'a> Data<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (part, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(part)
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn word(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn long(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
    }
    fn name(&mut self) -> Option<()> {
        let size = self.word()?;
        self.take(size.into())?;
        Some(())
    }
    fn packet(&mut self) -> Option<Self> {
        let size = self.long()?.checked_sub(4)?;
        Some(Self(self.take(size)?))
    }
    fn pixels(&self, n: usize) -> Option<Vec<u8>> {
        if n > MAX {
            return None;
        }
        let mut pixels = Vec::new();
        ZlibDecoder::new(self.0)
            .take(n as u64 + 1)
            .read_to_end(&mut pixels)
            .ok()?;
        (pixels.len() == n).then_some(pixels)
    }
}

struct Layer {
    flags: u16,
    parent: Option<usize>,
    group: bool,
    tiles: Option<usize>,
    opacity: u8,
    mode: u16,
}
struct Cel {
    x: i32,
    y: i32,
    opacity: u8,
    z: i32,
    image: Arc<Bitmap>,
}
struct Bitmap {
    w: usize,
    h: usize,
    tiles: Option<[usize; 4]>,
    packed: bool,
    data: Vec<u8>,
}
struct Tiles {
    w: usize,
    h: usize,
    empty: usize,
    data: Vec<u8>,
}
struct Frame {
    end: f64,
    palette: Arc<Palette>,
    cels: HashMap<usize, Cel>,
}

pub struct Sprite {
    pub width: usize,
    pub height: usize,
    w: usize,
    h: usize,
    depth: usize,
    transparent: u8,
    layers: Vec<Layer>,
    frames: Vec<Frame>,
    tiles: Vec<Tiles>,
    groups: bool,
}

pub fn first(path: &Path) -> Option<Result<Image, String>> {
    Some(Sprite::open(path)?.and_then(|s| Ok((s.width as u32, s.height as u32, s.draw(0)?))))
}

impl Sprite {
    pub fn open(path: &Path) -> Option<Result<Self, String>> {
        let mut file = File::open(path).ok()?;
        let mut header = [0; 128];
        file.read_exact(&mut header).ok()?;
        if header[4..6] != [0xe0, 0xa5] {
            return None;
        }
        let mut bytes = Vec::new();
        file.take(MAX as u64 + 1).read_to_end(&mut bytes).ok()?;
        Some(Self::parse(Data(&header), Data(&bytes)).ok_or_else(|| BROKEN.into()))
    }

    fn parse(mut head: Data, mut data: Data) -> Option<Self> {
        if data.0.len() > MAX || head.long()? != 128 + data.0.len() {
            return None;
        }
        head.word()?;
        let count = head.word()?;
        let (w, h) = (head.word()? as usize, head.word()? as usize);
        let depth = match head.word()? {
            8 => 1,
            16 => 2,
            32 => 4,
            _ => return None,
        };
        let flags = head.long()?;
        let speed = head.word()?.max(1);
        head.take(8)?;
        let transparent = head.byte()?;
        head.take(5)?;
        let (x, y) = (head.byte()? as usize, head.byte()? as usize);
        let (width, height) = if x * y == 0 { (w, h) } else { (w * x, h * y) };
        if count == 0
            || width * height == 0
            || width.max(height) > 32768
            || width * height > MAX / 4
        {
            return None;
        }
        let mut sprite = Self {
            width,
            height,
            w,
            h,
            depth,
            transparent,
            layers: vec![],
            frames: vec![],
            tiles: vec![],
            groups: flags & 2 != 0,
        };
        let mut groups = Vec::new();
        let mut palette = Arc::new([[0; 4]; 256]);
        let mut modern = false;
        let mut ms = 0u64;
        let mut budget = MAX * 2;
        for _ in 0..count {
            let mut frame = data.packet()?;
            if frame.word()? != 0xf1fa {
                return None;
            }
            let old = frame.word()?;
            let delay = frame.word()?;
            ms += u64::from(if delay == 0 { speed } else { delay });
            frame.take(2)?;
            let chunks = match frame.long()? {
                0 => usize::from(old),
                n => n,
            };
            let mut cels = HashMap::new();
            for _ in 0..chunks {
                let mut chunk = frame.packet()?;
                match chunk.word()? {
                    0x2004 => {
                        if sprite.layers.len() >= 65536 {
                            return None;
                        }
                        let (bits, kind, level) =
                            (chunk.word()?, chunk.word()?, chunk.word()? as usize);
                        if level > groups.len() || level > 64 || kind > 2 {
                            return None;
                        }
                        groups.truncate(level);
                        let parent = groups.last().copied();
                        if kind == 1 {
                            groups.push(sprite.layers.len());
                        }
                        chunk.take(4)?;
                        let mode = chunk.word()?;
                        let opacity = chunk.byte()?;
                        chunk.take(3)?;
                        chunk.name()?;
                        let tiles = if kind == 2 { Some(chunk.long()?) } else { None };
                        sprite.layers.push(Layer {
                            flags: bits,
                            parent,
                            group: kind == 1,
                            tiles,
                            mode,
                            opacity: if flags & 1 == 0 { 255 } else { opacity },
                        });
                    }
                    0x2005 => {
                        budget = budget.checked_sub(128)?;
                        let layer = chunk.word()? as usize;
                        sprite.layers.get(layer)?;
                        let (x, y) = (chunk.word()? as i16 as i32, chunk.word()? as i16 as i32);
                        let (opacity, kind, z) =
                            (chunk.byte()?, chunk.word()?, chunk.word()? as i16 as i32);
                        chunk.take(5)?;
                        let image = if kind == 1 {
                            sprite
                                .frames
                                .get(chunk.word()? as usize)?
                                .cels
                                .get(&layer)?
                                .image
                                .clone()
                        } else {
                            let (w, h) = (chunk.word()? as usize, chunk.word()? as usize);
                            let tiles = if kind == 3 {
                                if chunk.word()? != 32 {
                                    return None;
                                }
                                let masks =
                                    [chunk.long()?, chunk.long()?, chunk.long()?, chunk.long()?];
                                chunk.take(10)?;
                                Some(masks)
                            } else {
                                None
                            };
                            let size = w * h * if tiles.is_some() { 4 } else { depth };
                            if size > MAX {
                                return None;
                            }
                            let data = match kind {
                                0 => chunk.take(size)?.to_vec(),
                                2 | 3 => chunk.0.to_vec(),
                                _ => return None,
                            };
                            Arc::new(Bitmap {
                                w,
                                h,
                                tiles,
                                data,
                                packed: kind != 0,
                            })
                        };
                        cels.insert(
                            layer,
                            Cel {
                                x,
                                y,
                                opacity,
                                z,
                                image,
                            },
                        );
                    }
                    0x2023 => {
                        chunk.long()?;
                        let flags = chunk.long()?;
                        let count = chunk.long()?;
                        let (w, h) = (chunk.word()? as usize, chunk.word()? as usize);
                        chunk.take(16)?;
                        chunk.name()?;
                        if flags & 1 != 0 {
                            chunk.take(8)?;
                        }
                        if flags & 2 == 0 || w * h == 0 {
                            return None;
                        }
                        let size = (w * h * depth).checked_mul(count)?;
                        budget = budget.checked_sub(size)?;
                        let n = chunk.long()?;
                        let data = Data(chunk.take(n)?).pixels(size)?;
                        sprite.tiles.push(Tiles {
                            w,
                            h,
                            empty: if flags & 4 != 0 { 0 } else { u32::MAX as usize },
                            data,
                        });
                    }
                    0x2019 => {
                        modern = true;
                        chunk.long()?;
                        let (start, end) = (chunk.long()?, chunk.long()?);
                        chunk.take(8)?;
                        let colors = Arc::make_mut(&mut palette);
                        for color in colors.get_mut(start..=end.min(255))? {
                            let named = chunk.word()? & 1 != 0;
                            *color = chunk.take(4)?.try_into().ok()?;
                            if named {
                                chunk.name()?;
                            }
                        }
                    }
                    kind @ (4 | 17) if !modern => {
                        let mut at = 0;
                        let colors = Arc::make_mut(&mut palette);
                        for _ in 0..chunk.word()? {
                            at += chunk.byte()? as usize;
                            let n = match chunk.byte()? {
                                0 => 256,
                                n => n as usize,
                            };
                            for color in colors.get_mut(at..at + n)? {
                                let scale = |v: u8| if kind == 4 { v } else { (v << 2) | (v >> 4) };
                                *color = [
                                    scale(chunk.byte()?),
                                    scale(chunk.byte()?),
                                    scale(chunk.byte()?),
                                    255,
                                ];
                            }
                            at += n;
                        }
                    }
                    _ => {}
                }
            }
            sprite.frames.push(Frame {
                end: ms as f64 / 1000.,
                palette: palette.clone(),
                cels,
            });
        }
        Some(sprite)
    }

    pub fn seconds(&self) -> f64 {
        self.frames.last().unwrap().end
    }
    pub fn rate(&self) -> f64 {
        self.frames.len() as f64 / self.seconds()
    }
    pub fn at(&self, t: f64) -> (usize, f64, f64) {
        let n = self
            .frames
            .partition_point(|f| f.end <= t)
            .min(self.frames.len() - 1);
        let start = if n == 0 {
            -crate::reader::END
        } else {
            self.frames[n - 1].end
        };
        let end = if n + 1 == self.frames.len() {
            crate::reader::END
        } else {
            self.frames[n].end
        };
        (n, start, end)
    }

    pub fn draw(&self, n: usize) -> Result<Vec<u8>, String> {
        let mut pixels = vec![[0; 4]; self.w * self.h];
        self.compose(&self.frames[n], None, &mut pixels, &mut (MAX * 2))
            .ok_or(BROKEN)?;
        if self.w == self.width && self.h == self.height {
            return Ok(pixels.into_flattened());
        }
        let mut out = Vec::with_capacity(self.width * self.height * 4);
        for y in 0..self.height {
            for x in 0..self.width {
                out.extend(pixels[(y * self.h / self.height) * self.w + x * self.w / self.width]);
            }
        }
        Ok(out)
    }

    fn compose(
        &self,
        frame: &Frame,
        parent: Option<usize>,
        pixels: &mut [Color],
        budget: &mut usize,
    ) -> Option<()> {
        let mut layers = self
            .layers
            .iter()
            .enumerate()
            .filter(|(_, l)| l.parent == parent && l.flags & 65 == 1)
            .collect::<Vec<_>>();
        layers.sort_by_key(|(i, _)| {
            let z = frame.cels.get(i).map_or(0, |c| c.z);
            (*i as i32 + z, z)
        });
        for (i, layer) in layers {
            if layer.group {
                *budget = budget.checked_sub(self.layers.len() + pixels.len() * 4)?;
                if self.groups {
                    let mut group = vec![[0; 4]; pixels.len()];
                    self.compose(frame, Some(i), &mut group, budget)?;
                    for (dst, src) in pixels.iter_mut().zip(group) {
                        blend::over(dst, src, layer.opacity, layer.mode);
                    }
                } else {
                    self.compose(frame, Some(i), pixels, budget)?;
                }
                continue;
            }
            let Some(cel) = frame.cels.get(&i) else {
                continue;
            };
            let image = &cel.image;
            let packed = image.w * image.h * if image.tiles.is_some() { 4 } else { self.depth };
            *budget = budget.checked_sub(packed)?;
            let raw;
            let data = if image.packed {
                raw = Data(&image.data).pixels(packed)?;
                &raw
            } else {
                &image.data
            };
            let tiles = match layer.tiles {
                Some(id) => Some(self.tiles.get(id)?),
                None => None,
            };
            let (tw, th) = tiles.map_or((1, 1), |s| (s.w, s.h));
            let opacity = blend::product(layer.opacity, cel.opacity);
            let clip = |at: i32, len: usize, n: usize| {
                (at.max(0) as usize)..((at as i64 + len as i64).max(0) as usize).min(n)
            };
            let rows = clip(cel.y, image.h * th, self.h);
            let columns = clip(cel.x, image.w * tw, self.w);
            *budget = budget.checked_sub(rows.len() * columns.len())?;
            for y in rows {
                for x in columns.clone() {
                    let (u, v) = ((x as i32 - cel.x) as usize, (y as i32 - cel.y) as usize);
                    let (bytes, at) = if let Some(set) = tiles {
                        let [mask, flip_x, flip_y, diagonal] = image.tiles?;
                        let at = 4 * (v / th * image.w + u / tw);
                        let tile =
                            u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize;
                        if tile & mask == set.empty || tile == set.empty {
                            continue;
                        }
                        let (mut a, mut b) = (u % tw, v % th);
                        if tile & flip_x != 0 {
                            a = tw - 1 - a;
                        }
                        if tile & flip_y != 0 {
                            b = th - 1 - b;
                        }
                        if tile & diagonal != 0 {
                            std::mem::swap(&mut a, &mut b);
                        }
                        if a >= tw || b >= th {
                            continue;
                        }
                        (
                            &set.data,
                            (tile & mask)
                                .checked_mul(tw * th)?
                                .checked_add(b * tw + a)?,
                        )
                    } else {
                        (data, v * image.w + u)
                    };
                    let at = at.checked_mul(self.depth)?;
                    let src = match bytes.get(at..)?.get(..self.depth)? {
                        &[index] if index == self.transparent && layer.flags & 8 == 0 => continue,
                        &[index] => frame.palette[index as usize],
                        &[l, a] => [l, l, l, a],
                        rgba => rgba.try_into().ok()?,
                    };
                    blend::over(&mut pixels[y * self.w + x], src, opacity, layer.mode);
                }
            }
        }
        Some(())
    }
}
