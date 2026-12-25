use image::{ExtendedColorType, imageops::FilterType};
use resvg::{
    tiny_skia::{Color, Pixmap, PixmapPaint, PixmapRef, Transform},
    usvg,
};
use std::{fmt::Write as _, path::Path, sync::Mutex, thread};

type Size = (u32, u32);

const GAP: u32 = 16;
const LABEL: u32 = 26;
const LIMIT: u32 = 2000;

fn arrange(sizes: &[Size], width: u32) -> (Vec<Size>, Size) {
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

fn fit(sizes: &[Size]) -> (Vec<Size>, Vec<Size>, Size) {
    let mut scale = 1f32;
    loop {
        let scaled = |v: u32| ((v as f32 * scale) as u32).max(1);
        let small: Vec<_> = sizes.iter().map(|&(w, h)| (scaled(w), scaled(h))).collect();
        let (spots, page) = arrange(&small, LIMIT);
        if page.0.max(page.1) <= LIMIT || scale < 0.1 {
            return (small, spots, page);
        }
        scale *= 0.95;
    }
}

pub fn save(from: &Path, cards: &[(&str, Size)], to: &Path) -> Result<(), String> {
    let sizes: Vec<_> = cards.iter().map(|card| card.1).collect();
    let (sizes, spots, page) = fit(&sizes);
    let mut sheet = Pixmap::new(page.0, page.1).ok_or("The sheet has no size")?;
    sheet.fill(Color::from_rgba8(0x26, 0x2a, 0x33, 0xff));
    let sheet = Mutex::new(sheet);
    let next = Mutex::new(cards.iter().zip(sizes).zip(&spots));
    let paste = || -> Result<(), String> {
        loop {
            let Some((((name, _), (w, h)), &(x, y))) = next.lock().unwrap().next() else {
                return Ok(());
            };
            let path = super::file(from, name);
            let image = image::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let image = if (image.width(), image.height()) == (w, h) {
                image
            } else {
                image.resize_exact(w, h, FilterType::Triangle)
            };
            let image = image.into_rgba8();
            let image = PixmapRef::from_bytes(&image, w, h).ok_or("A node has no size")?;
            let (paint, (x, y)) = (PixmapPaint::default(), (x as i32, (y + LABEL) as i32));
            let mut sheet = sheet.lock().unwrap();
            sheet.draw_pixmap(x, y, image, &paint, Transform::identity(), None);
        }
    };
    let cores = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        let hands: Vec<_> = (0..cores.min(cards.len()))
            .map(|_| scope.spawn(paste))
            .collect();
        hands.into_iter().try_for_each(|hand| hand.join().unwrap())
    })?;
    let mut sheet = sheet.into_inner().unwrap();
    label(&mut sheet, cards, &spots)?;
    let path = to.join("sheet.png");
    image::save_buffer(
        &path,
        sheet.data(),
        page.0,
        page.1,
        ExtendedColorType::Rgba8,
    )
    .map_err(|e| format!("{}: {e}", path.display()))
}

fn label(sheet: &mut Pixmap, cards: &[(&str, Size)], spots: &[Size]) -> Result<(), String> {
    let (width, height) = (sheet.width(), sheet.height());
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" font-size="15" fill="#e8ecf4">"##
    );
    for ((name, _), (x, y)) in cards.iter().zip(spots) {
        let _ = write!(svg, r#"<text x="{}" y="{}">{name}</text>"#, x + 2, y + 18);
    }
    svg += "</svg>";
    let fonts = crate::fonts::drawn();
    let resolvers = usvg::Resolvers {
        font: &fonts,
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(&svg, &Default::default(), &resolvers);
    let tree = tree.map_err(|e| format!("The labels: {e}"))?;
    resvg::render(&tree, Transform::identity(), &mut sheet.as_mut());
    Ok(())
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
