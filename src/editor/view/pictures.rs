use super::{Faces, Glimpse};
use crate::editor::{
    disk::{TIMEOUT, single},
    project_preview::{contents, preview},
    workspace::Workspace,
};
use futures::future::{Either, select};
use gpui::{Context, RenderImage, Task};
use image::{
    ImageDecoder as _,
    metadata::Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH},
};
use resvg::{tiny_skia, usvg};
use std::{
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

const AT_ONCE: usize = 3;
const LATE: Duration = Duration::from_secs(2);
const AGAIN: Duration = Duration::from_millis(250);
const KEPT: usize = 80;
const LARGEST: u32 = 8192;
const PLAIN: u8 = 12;
const PAPER: [u8; 3] = [0xdc, 0xde, 0xdb];
const SLATE: [u8; 3] = [0x5c, 0x64, 0x6b];
const BRIGHT: f32 = 0.72;
const SMALLEST: u32 = 80;
const TINTS: [u32; 6] = [0x8bd7f3, 0xff5638, 0xffc52e, 0xb79cff, 0x43c08c, 0xff932e];

type Extent = (u32, u32);

#[derive(Clone)]
pub struct Picture {
    pub image: Arc<RenderImage>,
    pub extent: Extent,
    pub mat: Option<u32>,
    pub less: Vec<Arc<RenderImage>>,
    pub tint: Option<u32>,
}

impl Picture {
    pub fn near(&self, wide: f32) -> &Arc<RenderImage> {
        let fits = |image: &&Arc<RenderImage>| image.size(0).width.0 as f32 >= wide;
        self.less.iter().rev().find(fits).unwrap_or(&self.image)
    }

    pub fn lessen(&mut self) {
        let bytes = self.image.as_bytes(0).unwrap_or_default().to_vec();
        let (wide, high) = self.extent;
        let Some(mut picture) = image::RgbaImage::from_raw(wide, high, bytes) else {
            return;
        };
        while picture.width() > SMALLEST && picture.height() > 2 {
            let (wide, high) = (picture.width() / 2, picture.height() / 2);
            picture = image::imageops::thumbnail(&picture, wide, high);
            let frame = image::Frame::new(picture.clone());
            self.less.push(Arc::new(RenderImage::new(vec![frame])));
        }
        self.tint = tint(&picture);
    }
}

fn tint(picture: &image::RgbaImage) -> Option<u32> {
    let mut shares = [0.; TINTS.len()];
    for image::Rgba([b, g, r, _]) in picture.pixels() {
        let [r, g, b] = [r, g, b].map(|v| f32::from(*v) / 255.);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let strong = (most - least) * most;
        let near = |paint: &u32| {
            let [_, pr, pg, pb] = paint.to_be_bytes().map(|v| f32::from(v) / 255.);
            let turn = |r: f32, g: f32, b: f32| {
                let (x, y) = (r - (g + b) / 2., (g - b) * 0.866);
                y.atan2(x)
            };
            let far = (turn(r, g, b) - turn(pr, pg, pb)).abs();
            far.min(std::f32::consts::TAU - far)
        };
        let nearest = (0..TINTS.len()).min_by(|a, b| near(&TINTS[*a]).total_cmp(&near(&TINTS[*b])));
        shares[nearest?] += strong;
    }
    let most = (0..TINTS.len()).max_by(|a, b| shares[*a].total_cmp(&shares[*b]))?;
    (shares[most] > 0.02 * (picture.width() * picture.height()) as f32).then_some(TINTS[most])
}

pub fn tinted(path: &Path) -> u32 {
    let text = path.as_os_str().as_encoded_bytes().iter();
    let sum = text.fold(7_u32, |sum, byte| sum.wrapping_mul(31) ^ u32::from(*byte));
    TINTS[(sum >> 3) as usize % TINTS.len()]
}

pub enum Likeness {
    Picture(Picture),
    Map(Arc<Glimpse>),
}

impl Likeness {
    pub fn mat(&self) -> Option<u32> {
        match self {
            Self::Picture(picture) => picture.mat,
            Self::Map(_) => None,
        }
    }

    pub fn extent(&self) -> Option<Extent> {
        match self {
            Self::Picture(picture) => Some(picture.extent),
            Self::Map(_) => None,
        }
    }
}

pub fn project(path: &Path, faces: &Faces, room: Extent, spare: f32) -> Option<Likeness> {
    likeness(preview(path), || contents(path), faces, room, spare)
}

pub fn likeness(
    png: Option<Vec<u8>>,
    contents: impl FnOnce() -> Option<Workspace>,
    faces: &Faces,
    room: Extent,
    spare: f32,
) -> Option<Likeness> {
    if let Some(picture) = png.and_then(|png| cut(png, room, spare)) {
        return Some(Likeness::Picture(picture));
    }
    let map = Glimpse::of(contents().filter(|_| faces.known())?, faces)?;
    Some(Likeness::Map(Arc::new(map)))
}

struct Print<V> {
    likeness: Option<Likeness>,
    room: Extent,
    faces: Arc<Faces>,
    version: V,
    since: Instant,
}

pub struct Pictures<V> {
    prints: HashMap<PathBuf, Print<V>>,
    coming: HashMap<PathBuf, Coming>,
}

struct Coming {
    _task: Task<()>,
    late: bool,
}

impl<V> Default for Pictures<V> {
    fn default() -> Self {
        Self {
            prints: HashMap::new(),
            coming: HashMap::new(),
        }
    }
}

impl<V: Clone + Send + PartialEq + 'static> Pictures<V> {
    pub fn get(&self, path: &Path) -> Option<(Option<&Likeness>, Instant)> {
        let print = self.prints.get(path)?;
        Some((print.likeness.as_ref(), print.since))
    }

    pub fn current(&self, path: &Path, version: &V) -> Option<(Option<&Likeness>, Instant)> {
        let print = self.prints.get(path)?;
        (print.version == *version).then_some((print.likeness.as_ref(), print.since))
    }

    pub fn give_up(&mut self) {
        self.coming.clear();
    }

    pub fn renamed(&mut self, former: &Path, path: &Path) {
        if let Some(print) = self.prints.remove(former) {
            self.prints.insert(path.to_owned(), print);
        }
    }

    pub fn put(
        &mut self,
        path: PathBuf,
        version: V,
        room: Extent,
        faces: Arc<Faces>,
        likeness: Option<Likeness>,
    ) {
        self.coming.remove(&path);
        let since = self
            .prints
            .get(&path)
            .filter(|old| old.likeness.is_some())
            .map_or_else(Instant::now, |old| old.since);
        self.prints.insert(
            path,
            Print {
                likeness,
                room,
                faces,
                version,
                since,
            },
        );
    }

    fn forget(&mut self, wanted: &[(PathBuf, V, Extent)]) {
        if self.prints.len() <= KEPT + wanted.len() {
            return;
        }
        self.prints
            .retain(|path, _| wanted.iter().any(|(near, ..)| near == path));
    }

    pub fn develop<T: 'static>(
        &mut self,
        wanted: &[(PathBuf, V, Extent)],
        faces: &Arc<Faces>,
        load: fn(&Path, &V, &Faces, Extent) -> Option<Likeness>,
        arrive: for<'t> fn(&'t mut T, &mut Context<T>) -> &'t mut Self,
        cx: &mut Context<T>,
    ) {
        self.forget(wanted);
        for (path, version, room) in wanted {
            let room = *room;
            if self.coming.values().filter(|coming| !coming.late).count() >= AT_ONCE {
                return;
            }
            let known = self.prints.get(path).is_some_and(|print| {
                let same = print.room == room && print.version == *version;
                let own = matches!(print.likeness, Some(Likeness::Picture(_)));
                same && (own || Arc::ptr_eq(&print.faces, faces))
            });
            if known || self.coming.contains_key(path) {
                continue;
            }
            let (file, faces, version) = (path.clone(), faces.clone(), version.clone());
            let task = cx.spawn(async move |this, cx| {
                let (executor, own) = (cx.background_executor().clone(), file.clone());
                let late = executor.timer(LATE);
                let (known, source) = (faces.clone(), version.clone());
                let made = single(executor.timer(TIMEOUT), own, true, move |file| {
                    load(file, &source, &known, room)
                });
                let made = match select(Box::pin(made), late).await {
                    Either::Left((made, _)) => made,
                    Either::Right(((), made)) => {
                        let _ = this.update(cx, |this, cx| {
                            if let Some(coming) = arrive(this, cx).coming.get_mut(&file) {
                                coming.late = true;
                            }
                        });
                        made.await
                    }
                };
                let Some(likeness) = made else {
                    executor.timer(AGAIN).await;
                    let _ = this.update(cx, |this, cx| {
                        arrive(this, cx).coming.remove(&file);
                    });
                    return;
                };
                let _ = this.update(cx, |this, cx| {
                    arrive(this, cx).put(file, version, room, faces, likeness);
                });
            });
            let coming = Coming {
                _task: task,
                late: false,
            };
            self.coming.insert(path.clone(), coming);
        }
    }
}

pub fn picture(bytes: Vec<u8>, room: Extent) -> Option<Picture> {
    cut(bytes, room, 0.)
}

fn cut(bytes: Vec<u8>, room: Extent, spare: f32) -> Option<Picture> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes));
    reader = reader.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(LARGEST);
    limits.max_image_height = Some(LARGEST);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let turned = decoder.orientation().ok()?;
    let mut source = image::DynamicImage::from_decoder(decoder).ok()?;
    let (wide, high) = match turned {
        Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH => (room.1, room.0),
        _ => room,
    };
    let own = [source.width(), source.height()];
    let share = own[0] as f32 * high as f32 / (own[1] as f32 * wide as f32);
    if share.min(1. / share) >= 1. - spare {
        let kept = [share.recip().min(1.), share.min(1.)];
        let [width, height] = [0, 1].map(|i| (own[i] as f32 * kept[i]).round().max(1.) as u32);
        source = source.crop_imm((own[0] - width) / 2, (own[1] - height) / 2, width, height);
    }
    let (width, height) = (2 * wide, 2 * high);
    if source.width() > width || source.height() > height {
        source = source.thumbnail(width, height);
    }
    source.apply_orientation(turned);
    Some(developed(source, room))
}

pub fn drawing(text: &str, room: Extent) -> Option<Picture> {
    let fonts = crate::fonts::drawn();
    let resolvers = usvg::Resolvers {
        font: &fonts,
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(text, &usvg::Options::default(), &resolvers).ok()?;
    let own = tree.size();
    let scale = 2. * (room.0 as f32 / own.width()).min(room.1 as f32 / own.height());
    let side = |own: f32| (own * scale).round().max(1.) as u32;
    let mut paper = tiny_skia::Pixmap::new(side(own.width()), side(own.height()))?;
    let fit = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, fit, &mut paper.as_mut());
    let (width, height) = (paper.width(), paper.height());
    let paper = image::RgbaImage::from_raw(width, height, paper.take_demultiplied())?;
    Some(developed(paper.into(), room))
}

pub fn developed(source: image::DynamicImage, room: Extent) -> Picture {
    let mut source = shown(source).into_rgba8();
    back(&mut source);
    let extent = fit(source.dimensions(), room);
    let mut pixels = if extent == source.dimensions() {
        source
    } else {
        image::imageops::resize(
            &source,
            extent.0,
            extent.1,
            image::imageops::FilterType::CatmullRom,
        )
    };
    let mat = edge(&pixels);
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let image = RenderImage::new(vec![image::Frame::new(pixels)]);
    Picture {
        image: Arc::new(image),
        extent,
        mat,
        less: vec![],
        tint: None,
    }
}

fn shown(source: image::DynamicImage) -> image::DynamicImage {
    use image::DynamicImage::{ImageRgb32F, ImageRgba32F};
    if !matches!(source, ImageRgb32F(_) | ImageRgba32F(_)) {
        return source;
    }
    let mut source = source.into_rgba32f();
    for image::Rgba([r, g, b, alpha]) in source.pixels_mut() {
        for light in [r, g, b] {
            let one = *light / alpha.max(1e-5);
            *light = if one <= 0.003_130_8 {
                12.92 * one
            } else {
                1.055 * one.powf(1. / 2.4) - 0.055
            };
        }
    }
    source.into()
}

fn back(artwork: &mut image::RgbaImage) {
    let (mut light, mut ink) = (0., 0.);
    for image::Rgba([r, g, b, alpha]) in artwork.pixels() {
        let alpha = f32::from(*alpha) / 255.;
        let bright = 0.2126 * f32::from(*r) + 0.7152 * f32::from(*g) + 0.0722 * f32::from(*b);
        light += f64::from(bright / 255. * alpha);
        ink += f64::from(alpha);
    }
    if ink >= f64::from(artwork.width()) * f64::from(artwork.height()) {
        return;
    }
    let bright = ink > 0. && light / ink > f64::from(BRIGHT);
    let behind = if bright { SLATE } else { PAPER };
    for pixel in artwork.pixels_mut() {
        let alpha = u32::from(pixel.0[3]);
        for (own, behind) in pixel.0.iter_mut().zip(behind) {
            let both = u32::from(*own) * alpha + u32::from(behind) * (255 - alpha);
            *own = ((both + 127) / 255) as u8;
        }
        pixel.0[3] = 255;
    }
}

fn fit((width, height): Extent, room: Extent) -> Extent {
    let scale = (room.0 as f32 / width as f32).min(room.1 as f32 / height as f32);
    let near = |v: u32, room: u32| {
        let v = (v as f32 * scale).round() as u32;
        if v.abs_diff(room) * 50 <= room {
            room.max(1)
        } else {
            v.max(1)
        }
    };
    (near(width, room.0), near(height, room.1))
}

fn edge(picture: &image::RgbaImage) -> Option<u32> {
    let (width, height) = picture.dimensions();
    let first = picture.get_pixel(0, 0).0;
    let level = (0..width).flat_map(|x| [(x, 0), (x, height - 1)]);
    let upright = (0..height).flat_map(|y| [(0, y), (width - 1, y)]);
    let same = |(x, y)| {
        let pixel = picture.get_pixel(x, y).0;
        pixel.iter().zip(first).all(|(a, b)| a.abs_diff(b) <= PLAIN)
    };
    let [r, g, b, alpha] = first.map(u32::from);
    (alpha == 255 && level.chain(upright).all(same)).then_some(r << 16 | g << 8 | b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn png(picture: &RgbaImage) -> Vec<u8> {
        let mut bytes = Cursor::new(vec![]);
        picture
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn every_shape_keeps_its_composition() {
        let room = (320, 200);
        assert_eq!(fit((1280, 800), room), room);
        assert_eq!(fit((1280, 806), room), room);
        assert_eq!(fit((900, 1200), room), (150, 200));
        assert_eq!(fit((2000, 200), room), (320, 32));
        assert_eq!(fit((9000, 1), room), (320, 1));
        assert_eq!(fit((80, 50), room), room);
    }

    #[test]
    fn a_page_goes_on_around_itself_and_a_scene_does_not() {
        let page = RgbaImage::from_fn(90, 120, |x, y| match (x, y) {
            (40..50, 50..70) => Rgba([10, 20, 30, 255]),
            _ => Rgba([236, 226, 203, 255]),
        });
        let print = picture(png(&page), (320, 200)).unwrap();
        assert_eq!((print.extent, print.mat), ((150, 200), Some(0xece2cb)));
        assert_eq!(print.image.as_bytes(0).unwrap()[..4], [203, 226, 236, 255]);
        let scene = RgbaImage::from_fn(160, 100, |x, _| Rgba([x as u8, 0, 0, 255]));
        assert_eq!(picture(png(&scene), (320, 200)).unwrap().mat, None);
        let ink = |color: u8| {
            let text = RgbaImage::from_fn(90, 120, |x, y| match (x, y) {
                (40..50, 50..70) => Rgba([color, color, color, 255]),
                _ => Rgba([0; 4]),
            });
            let print = picture(png(&text), (320, 200)).unwrap();
            print.mat.unwrap().to_be_bytes()[1..].to_vec()
        };
        assert_eq!((ink(0), ink(255)), (PAPER.to_vec(), SLATE.to_vec()));
        assert!(picture(b"not a picture".to_vec(), (320, 200)).is_none());
    }
}
