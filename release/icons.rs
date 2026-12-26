use image::{
    ExtendedColorType,
    codecs::ico::{IcoEncoder, IcoFrame},
};
use resvg::{tiny_skia, usvg};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(env::args_os().nth(1).unwrap());
    let svg = include_str!("../assets/icon.svg");
    let tree = usvg::Tree::from_str(svg, &Default::default(), &Default::default())?;
    let draw = |size: u32| {
        let scale = size as f32 / tree.size().width();
        let mut image = tiny_skia::Pixmap::new(size, size).unwrap();
        let fit = tiny_skia::Transform::from_scale(scale, scale);
        resvg::render(&tree, fit, &mut image.as_mut());
        image
    };
    if out.extension().is_some_and(|ext| ext == "ico") {
        let mut frames = Vec::new();
        for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
            let png = draw(size).encode_png()?;
            frames.push(IcoFrame::with_encoded(
                png,
                size,
                size,
                ExtendedColorType::Rgba8,
            )?);
        }
        IcoEncoder::new(fs::File::create(out)?).encode_images(&frames)?;
    } else {
        fs::create_dir_all(&out)?;
        for size in [16, 32, 128, 256, 512] {
            let path = |suffix: &str| out.join(format!("icon_{size}x{size}{suffix}.png"));
            draw(size).save_png(path(""))?;
            draw(size * 2).save_png(path("@2x"))?;
        }
    }
    Ok(())
}
