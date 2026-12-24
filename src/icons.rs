mod coverage;

use gpui::{AssetSource, RenderImage, SharedString};
use resvg::{tiny_skia, usvg};
use std::{
    borrow::Cow,
    sync::{Arc, LazyLock},
};

#[derive(rust_embed::RustEmbed)]
#[folder = "assets/icons/"]
pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::get(path).map(|file| file.data))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter(|name| name.starts_with(path))
            .map(|name| name.into_owned().into())
            .collect())
    }
}

pub fn node(icon: &str, accent: u32) -> Result<Arc<RenderImage>, String> {
    const SIZE: u32 = 36;
    render(icon, accent, SIZE, SIZE).map_err(|e| format!("icon: {e}"))
}

pub fn render(
    icon: &str,
    accent: u32,
    width: u32,
    height: u32,
) -> Result<Arc<RenderImage>, String> {
    let icon = icon.trim();
    let svg = if icon.starts_with("<svg") && !icon.split('>').next().unwrap().contains("xmlns=") {
        Cow::Owned(icon.replacen("<svg", r#"<svg xmlns="http://www.w3.org/2000/svg""#, 1))
    } else {
        Cow::Borrowed(icon)
    };
    let mut options = usvg::Options {
        style_sheet: Some(format!("svg {{ color: #{accent:06x}; }}")),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _| None),
            resolve_data: Box::new(|_, _, _| None),
        },
        ..Default::default()
    };
    if svg.contains("<text") {
        static FONTS: LazyLock<Arc<usvg::fontdb::Database>> = LazyLock::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        });
        options.fontdb = FONTS.clone();
    }
    let fit = |size: usvg::Size| {
        let (w, h) = (size.width(), size.height());
        let scale = (width as f32 / w).min(height as f32 / h);
        let dx = (width as f32 - w * scale) / 2.;
        let dy = (height as f32 - h * scale) / 2.;
        tiny_skia::Transform::from_row(scale, 0., 0., scale, dx, dy)
    };
    if let Some(pixmap) = coverage::render(&svg, &options, (width, height), fit) {
        return Ok(texture(pixmap));
    }
    let tree = usvg::Tree::from_str(&svg, &options).map_err(|e| e.to_string())?;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or("invalid SVG dimensions")?;
    resvg::render(&tree, fit(tree.size()), &mut pixmap.as_mut());
    Ok(texture(pixmap))
}

pub fn texture(pixmap: tiny_skia::Pixmap) -> Arc<RenderImage> {
    let (width, height) = (pixmap.width(), pixmap.height());
    let mut bytes = pixmap.take();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        let [r, g, b, alpha] = *pixel;
        match alpha {
            0 => (),
            255 => *pixel = [b, g, r, alpha],
            a => {
                let channel =
                    |c: u8| ((u16::from(c) * 255 + u16::from(a / 2)) / u16::from(a)) as u8;
                *pixel = [channel(b), channel(g), channel(r), alpha];
            }
        }
    }
    let bgra = image::RgbaImage::from_raw(width, height, bytes).unwrap();
    Arc::new(RenderImage::new(vec![image::Frame::new(bgra)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_controls_have_visible_artwork() {
        for file in Icons::iter() {
            let asset = Icons::get(&file).unwrap();
            let image = node(std::str::from_utf8(&asset.data).unwrap(), 0xabcdef).unwrap();
            let (pixels, _) = image.as_bytes(0).unwrap().as_chunks::<4>();
            assert!(pixels.iter().any(|p| p[3] != 0), "{file}");
            assert!(pixels.iter().any(|p| p[3] == 0), "{file}");
        }
    }

    #[test]
    fn inline_svg_is_centered_preserving_aspect_ratio_and_colors() {
        let image = node(
            r##"<svg viewBox="0 0 20 10">
          <path fill="currentColor" d="M0 0h10v10H0Z"/>
          <path fill="#ff0088" d="M10 0h10v10H10Z"/>
        </svg>"##,
            0xabcdef,
        )
        .unwrap();
        let bytes = image.as_bytes(0).unwrap();
        let side = image.size(0).width.0 as usize;
        let pixel = |x: usize, y: usize| {
            let i = 4 * (y * side + x);
            &bytes[i..i + 4]
        };
        assert_eq!(pixel(side / 4, side / 2), &[0xef, 0xcd, 0xab, 255]);
        assert_eq!(pixel(3 * side / 4, side / 2), &[0x88, 0, 0xff, 255]);
        assert_eq!(pixel(side / 2, side / 8)[3], 0);
        assert_eq!(pixel(side / 2, 7 * side / 8)[3], 0);
    }
}
