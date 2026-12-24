use gpui::{AppContext as _, Context, RenderImage, Task};
use std::{
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

const AT_ONCE: usize = 3;
const KEPT: usize = 80;
const LARGEST: u32 = 8192;
const PLAIN: u8 = 12;
const PAPER: [u8; 3] = [0xdc, 0xde, 0xdb];
const SLATE: [u8; 3] = [0x5c, 0x64, 0x6b];
const BRIGHT: f32 = 0.72;

type Extent = (u32, u32);

#[derive(Clone)]
pub struct Picture {
    pub image: Arc<RenderImage>,
    pub extent: Extent,
    pub mat: Option<u32>,
}

struct Print<V> {
    picture: Option<Picture>,
    room: Extent,
    version: V,
    since: Instant,
}

pub struct Pictures<V> {
    prints: HashMap<PathBuf, Print<V>>,
    coming: HashMap<PathBuf, Task<()>>,
    pub retired: Vec<Arc<RenderImage>>,
}

impl<V> Default for Pictures<V> {
    fn default() -> Self {
        Self {
            prints: HashMap::new(),
            coming: HashMap::new(),
            retired: vec![],
        }
    }
}

impl<V: Clone + PartialEq + 'static> Pictures<V> {
    pub fn get(&self, path: &Path) -> Option<(Option<&Picture>, Instant)> {
        let print = self.prints.get(path)?;
        Some((print.picture.as_ref(), print.since))
    }

    fn put(&mut self, path: PathBuf, picture: Option<Picture>, room: Extent, version: V) {
        self.coming.remove(&path);
        let old = self.prints.remove(&path);
        let shown = old.as_ref().is_some_and(|old| old.picture.is_some());
        let since = old.as_ref().filter(|_| shown).map(|old| old.since);
        let print = Print {
            picture,
            room,
            version,
            since: since.unwrap_or_else(Instant::now),
        };
        self.prints.insert(path, print);
        self.retire(old);
    }

    fn retire(&mut self, print: Option<Print<V>>) {
        let picture = print.and_then(|print| print.picture);
        self.retired.extend(picture.map(|picture| picture.image));
    }

    fn forget(&mut self, wanted: &[(PathBuf, V)]) {
        if self.prints.len() <= KEPT + wanted.len() {
            return;
        }
        let far = self
            .prints
            .keys()
            .filter(|path| !wanted.iter().any(|(near, _)| near == *path));
        for path in far.cloned().collect::<Vec<_>>() {
            let print = self.prints.remove(&path);
            self.retire(print);
        }
    }

    pub fn develop<T: 'static>(
        &mut self,
        wanted: &[(PathBuf, V)],
        room: Extent,
        load: fn(&Path) -> Option<Vec<u8>>,
        arrive: for<'t> fn(&'t mut T, &mut Context<T>) -> &'t mut Self,
        cx: &mut Context<T>,
    ) {
        self.forget(wanted);
        for (path, version) in wanted {
            if self.coming.len() >= AT_ONCE {
                return;
            }
            let known = self.prints.get(path);
            if known.is_some_and(|print| print.room == room && print.version == *version)
                || self.coming.contains_key(path)
            {
                continue;
            }
            let file = path.clone();
            let made = cx.background_spawn(async move { picture(&load(&file)?, room) });
            let (file, version) = (path.clone(), version.clone());
            let task = cx.spawn(async move |this, cx| {
                let picture = made.await;
                let _ = this.update(cx, |this, cx| {
                    arrive(this, cx).put(file, picture, room, version);
                });
            });
            self.coming.insert(path.clone(), task);
        }
    }
}

fn picture(png: &[u8], room: Extent) -> Option<Picture> {
    let mut reader = image::ImageReader::with_format(Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(LARGEST);
    limits.max_image_height = Some(LARGEST);
    reader.limits(limits);
    let mut source = reader.decode().ok()?.into_rgba8();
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
    Some(Picture {
        image: Arc::new(image),
        extent,
        mat,
    })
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
        let print = picture(&png(&page), (320, 200)).unwrap();
        assert_eq!((print.extent, print.mat), ((150, 200), Some(0xece2cb)));
        assert_eq!(print.image.as_bytes(0).unwrap()[..4], [203, 226, 236, 255]);
        let scene = RgbaImage::from_fn(160, 100, |x, _| Rgba([x as u8, 0, 0, 255]));
        assert_eq!(picture(&png(&scene), (320, 200)).unwrap().mat, None);
        let ink = |color: u8| {
            let text = RgbaImage::from_fn(90, 120, |x, y| match (x, y) {
                (40..50, 50..70) => Rgba([color, color, color, 255]),
                _ => Rgba([0; 4]),
            });
            let print = picture(&png(&text), (320, 200)).unwrap();
            print.mat.unwrap().to_be_bytes()[1..].to_vec()
        };
        assert_eq!((ink(0), ink(255)), (PAPER.to_vec(), SLATE.to_vec()));
        assert!(picture(b"not a picture", (320, 200)).is_none());
    }
}
