use image::{Rgb, RgbImage, imageops};
use resvg::{tiny_skia, usvg};
use std::path::Path;

const GAP: u32 = 16;
const LABEL: u32 = 26;
const LIMIT: u32 = 2000;
const PAGE: Rgb<u8> = Rgb([0x26, 0x2a, 0x33]);

fn arrange(sizes: &[(u32, u32)], width: u32) -> (Vec<(u32, u32)>, (u32, u32)) {
    let (mut x, mut y, mut tallest, mut widest) = (GAP, GAP, 0, 0);
    let mut spots = vec![];
    for &(w, h) in sizes {
        if x > GAP && x + w + GAP > width {
            (x, y) = (GAP, y + tallest + LABEL + GAP);
            tallest = 0;
        }
        spots.push((x, y));
        x += w + GAP;
        widest = widest.max(x);
        tallest = tallest.max(h);
    }
    (spots, (widest, y + tallest + LABEL + GAP))
}

pub fn save(dir: &Path, names: &[&str]) -> Result<(), String> {
    let load = |name: &&str| {
        let path = super::file(dir, name);
        image::open(&path)
            .map(|image| image.into_rgb8())
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    let mut images = names.iter().map(load).collect::<Result<Vec<_>, _>>()?;
    let mut scale = 1f32;
    let (spots, page) = loop {
        let scaled = |v: u32| ((v as f32 * scale) as u32).max(1);
        let sizes: Vec<_> = images
            .iter()
            .map(|image| (scaled(image.width()), scaled(image.height())))
            .collect();
        let (spots, page) = arrange(&sizes, LIMIT);
        if page.0.max(page.1) <= LIMIT || scale < 0.1 {
            if scale < 1. {
                for (image, (w, h)) in images.iter_mut().zip(sizes) {
                    *image = imageops::resize(image, w, h, imageops::FilterType::Triangle);
                }
            }
            break (spots, page);
        }
        scale *= 0.95;
    };
    let mut sheet = RgbImage::from_pixel(page.0, page.1, PAGE);
    for ((image, &(x, y)), name) in images.iter().zip(&spots).zip(names) {
        write(&mut sheet, name, x, y);
        imageops::replace(&mut sheet, image, x.into(), (y + LABEL).into());
    }
    let path = dir.join("sheet.png");
    sheet
        .save(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn write(sheet: &mut RgbImage, text: &str, x: u32, y: u32) {
    let mut fonts = usvg::fontdb::Database::new();
    for font in crate::fonts::all() {
        fonts.load_font_data(font.into_owned());
    }
    let fonts = usvg::FontdbResolver::new(move || fonts);
    let resolvers = usvg::Resolvers {
        font: &fonts,
        ..Default::default()
    };
    let width = sheet.width() - x;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{LABEL}"><text
        x="2" y="18" font-family="Noto Sans" font-size="15" fill="#e8ecf4">{text}</text></svg>"##
    );
    let Ok(tree) = usvg::Tree::from_str(&svg, &Default::default(), &resolvers) else {
        return;
    };
    let mut line = tiny_skia::Pixmap::new(width, LABEL).unwrap();
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut line.as_mut());
    for (i, ink) in line.pixels().iter().enumerate() {
        let i = i as u32;
        let below = sheet.get_pixel_mut(x + i % width, y + i / width);
        for (old, new) in below.0.iter_mut().zip([ink.red(), ink.green(), ink.blue()]) {
            *old = new + (u16::from(*old) * u16::from(255 - ink.alpha()) / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_wrap_and_leave_room_for_labels() {
        let (spots, page) = arrange(&[(40, 30), (40, 50), (40, 10)], 130);
        assert_eq!(spots[0], (GAP, GAP));
        assert_eq!(spots[1], (2 * GAP + 40, GAP));
        assert_eq!(spots[2], (GAP, 2 * GAP + 50 + LABEL));
        assert_eq!(page, (3 * GAP + 80, 3 * GAP + 60 + 2 * LABEL));
    }
}
