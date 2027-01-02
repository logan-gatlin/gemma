use super::{Failure, Interrupt, Maker, Paint, Paper, Picture, SRGB, half_pixel, light, rows};
use image::{
    ExtendedColorType, ImageEncoder as _, Rgb,
    codecs::{
        bmp::BmpEncoder, gif::GifEncoder, hdr::HdrEncoder, ico::IcoEncoder, qoi::QoiEncoder,
        tga::TgaEncoder, webp::WebPEncoder,
    },
};
use std::io::{self, Cursor, Seek as _, Write};
use tiff::{
    encoder::{Compression, Rational, TiffEncoder, colortype},
    tags::{ResolutionUnit, Tag},
};
use zune_core::{bit_depth::BitDepth, colorspace::ColorSpace, options::EncoderOptions};

pub(super) fn transparent(picture: &Picture) -> bool {
    match Paint::of(picture) {
        Paint::Rgba16f => picture
            .pixels
            .as_chunks::<8>()
            .0
            .iter()
            .any(|p| p[6..] != super::f16::ONE.to_le_bytes()),
        _ => picture
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] != 255),
    }
}

fn linear(picture: &Picture) -> impl Iterator<Item = [f32; 4]> {
    let deep = Paint::of(picture) == Paint::Rgba16f;
    picture
        .pixels
        .chunks_exact(if deep { 8 } else { 4 })
        .map(move |p| {
            if deep {
                let [r, g, b, a] = half_pixel(p);
                if a > 0. {
                    [r / a, g / a, b / a, a]
                } else {
                    [0.; 4]
                }
            } else {
                [
                    light(p[0]),
                    light(p[1]),
                    light(p[2]),
                    f32::from(p[3]) / 255.,
                ]
            }
        })
}

fn tiff(picture: &Picture, options: Paper, out: &mut impl Write) -> Result<(), Failure> {
    let mut buffer = Cursor::new(Vec::new());
    let mut file =
        TiffEncoder::new(&mut buffer)?.with_compression(Compression::Deflate(Default::default()));
    macro_rules! page {
        ($format:ty, $values:expr) => {{
            let mut page = file.new_image::<$format>(picture.width, picture.height)?;
            page.encoder().write_tag(Tag::ExtraSamples, &[2u16][..])?;
            if let Some(rate) = options.rate() {
                page.encoder()
                    .write_tag(Tag::ImageDescription, rate.as_str())?;
            }
            if !options.float {
                page.encoder().write_tag(Tag::IccProfile, SRGB)?;
            }
            if let Some(ppi) = options.ppi {
                page.resolution(
                    ResolutionUnit::Inch,
                    Rational {
                        n: u32::from(ppi),
                        d: 1,
                    },
                );
            }
            page.write_data($values)?;
        }};
    }
    if options.float {
        let data: Vec<_> = linear(picture).flatten().collect();
        page!(colortype::RGBA32Float, &data);
    } else {
        let mut data = vec![];
        rows(picture, false, options.sixteen, true, &mut data)?;
        if options.sixteen {
            let words: Vec<_> = data
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_be_bytes)
                .collect();
            page!(colortype::RGBA16, &words);
        } else {
            page!(colortype::RGBA8, &data);
        }
    }
    Ok(out.write_all(buffer.get_ref())?)
}

fn photoshop(
    picture: &Picture,
    options: Paper,
    psb: bool,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let (width, height) = (picture.width, picture.height);
    if !psb && (width > 30000 || height > 30000) {
        return Err("PSD allows up to 30,000 pixels per side.".into());
    }
    let large = options.sixteen;
    let mut data = vec![];
    rows(picture, false, large, true, &mut data)?;
    out.write_all(b"8BPS")?;
    out.write_all(&(if psb { 2u16 } else { 1u16 }).to_be_bytes())?;
    out.write_all(b"\0\0\0\0\0\0\0\x04")?;
    out.write_all(&height.to_be_bytes())?;
    out.write_all(&width.to_be_bytes())?;
    out.write_all(&(if large { 16u16 } else { 8u16 }).to_be_bytes())?;
    out.write_all(&3u16.to_be_bytes())?;
    out.write_all(&[0; 8])?;
    let step = if large { 2 } else { 1 };
    let plane = |channel: usize, out: &mut dyn Write| -> io::Result<()> {
        for pixel in data.chunks_exact(step * 4) {
            out.write_all(&pixel[channel * step..(channel + 1) * step])?;
        }
        Ok(())
    };
    let size = if psb { 8 } else { 4 };
    let length =
        |n: usize, out: &mut dyn Write| out.write_all(&(n as u64).to_be_bytes()[8 - size..]);
    if transparent(picture) {
        let channel = data.len() / 4 + 2;
        let block = 56 + 4 * (size + channel);
        length(block + size + 4, out)?;
        length(block, out)?;
        out.write_all(&(-1i16).to_be_bytes())?;
        out.write_all(&[0; 8])?;
        out.write_all(&height.to_be_bytes())?;
        out.write_all(&width.to_be_bytes())?;
        out.write_all(&4u16.to_be_bytes())?;
        for id in [0i16, 1, 2, -1] {
            out.write_all(&id.to_be_bytes())?;
            length(channel, out)?;
        }
        out.write_all(b"8BIMnorm\xff\0\0\0\0\0\0\x0c")?;
        out.write_all(&[0; 8])?;
        out.write_all(b"\x02L1\0")?;
        for channel in 0..4 {
            out.write_all(&[0; 2])?;
            plane(channel, out)?;
        }
        out.write_all(&[0; 4])?;
    } else {
        length(0, out)?;
    }
    out.write_all(&[0; 2])?;
    for channel in 0..4 {
        plane(channel, out)?;
    }
    Ok(())
}

fn encode(
    picture: &Picture,
    format: &str,
    data: &[u8],
    codec: &[&str],
    rate: Option<String>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let mut file = tempfile::tempfile()?;
    let mut encoder = Maker::start(
        gemma::helper("ffmpeg")
            .args(["-v", "error", "-f", "rawvideo", "-pix_fmt", format, "-s"])
            .arg(format!("{}x{}", picture.width, picture.height))
            .args(["-i", "-", "-frames:v", "1", "-c:v"])
            .args(codec)
            .args(["-f", "image2pipe", "pipe:1"])
            .stdout(file.try_clone()?),
        &Interrupt::default(),
    )?;
    encoder.feed(data)?;
    encoder.finish()?;
    if let Some(rate) = rate {
        file.seek(io::SeekFrom::Start(260))?;
        file.write_all(rate.as_bytes())?;
    }
    file.rewind()?;
    io::copy(&mut file, out)?;
    Ok(())
}

pub(super) fn write(
    picture: &Picture,
    ending: &str,
    options: Paper,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let (width, height) = (picture.width, picture.height);
    match ending {
        "tif" | "tiff" => return tiff(picture, options, out),
        "psd" | "psb" => return photoshop(picture, options, ending == "psb", out),
        "pgm" | "pbm" => {
            let mut shades = linear(picture)
                .map(|[r, g, b, a]| super::display((0.2126 * r + 0.7152 * g + 0.0722 * b) * a));
            if ending == "pbm" {
                write!(out, "P4\n{width} {height}\n")?;
                let mut row = vec![0u8; width.div_ceil(8) as usize];
                for _ in 0..height {
                    row.fill(0);
                    for (x, shade) in shades.by_ref().take(width as usize).enumerate() {
                        if shade < 0.5 {
                            row[x / 8] |= 0x80 >> (x % 8);
                        }
                    }
                    out.write_all(&row)?;
                }
            } else {
                let maximum = if options.sixteen { 65535 } else { 255 };
                write!(out, "P5\n{width} {height}\n{maximum}\n")?;
                for shade in shades {
                    let value = ((maximum as f32 * shade).round() as u16).to_be_bytes();
                    out.write_all(&value[usize::from(!options.sixteen)..])?;
                }
            }
            return Ok(());
        }
        "dds" => {
            let mut header = [0u32; 31];
            let pitch = width * if options.sixteen { 8 } else { 4 };
            header[..5].copy_from_slice(&[124, 0x100f, height, width, pitch]);
            header[26] = 0x1000;
            if options.sixteen {
                header[18..21].copy_from_slice(&[32, 4, u32::from_le_bytes(*b"DX10")]);
            } else {
                header[18..26]
                    .copy_from_slice(&[32, 0x41, 0, 32, 255, 0xff00, 0xff0000, 0xff000000]);
            }
            out.write_all(b"DDS ")?;
            for word in header {
                out.write_all(&word.to_le_bytes())?;
            }
            if options.sixteen {
                for word in [10u32, 3, 0, 1, 1] {
                    out.write_all(&word.to_le_bytes())?;
                }
                for value in linear(picture).flatten() {
                    out.write_all(
                        &super::f16::from_f32(value.clamp(-65504., 65504.)).to_le_bytes(),
                    )?;
                }
            } else {
                rows(picture, false, false, true, out)?;
            }
            return Ok(());
        }
        "hdr" | "rgbe" => {
            let data: Vec<_> = linear(picture)
                .map(|[r, g, b, a]| Rgb([r * a, g * a, b * a]))
                .collect();
            HdrEncoder::new(out).encode(&data, width as usize, height as usize)?;
            return Ok(());
        }
        "pfm" => {
            write!(out, "PF\n{width} {height}\n-1.0\n")?;
            let samples: Vec<_> = linear(picture).collect();
            for row in samples.chunks_exact(width as usize).rev() {
                for &[r, g, b, a] in row {
                    for c in [r, g, b] {
                        out.write_all(&(c * a).to_le_bytes())?;
                    }
                }
            }
            return Ok(());
        }
        "ppm" | "pnm" | "pam" => {
            let alpha = ending == "pam";
            let maximum = if options.sixteen { 65535 } else { 255 };
            if alpha {
                write!(
                    out,
                    "P7\nWIDTH {width}\nHEIGHT {height}\nDEPTH 4\nMAXVAL {maximum}\nTUPLTYPE RGB_ALPHA\nENDHDR\n"
                )?;
            } else {
                write!(out, "P6\n{width} {height}\n{maximum}\n")?;
            }
            return Ok(rows(picture, !alpha, options.sixteen, alpha, out)?);
        }
        "jp2" | "j2k" | "j2c" | "jpc" | "jpx" => {
            let mut data = vec![];
            rows(picture, false, options.sixteen, true, &mut data)?;
            let format = if options.sixteen {
                for word in data.as_chunks_mut::<2>().0 {
                    word.reverse();
                }
                "rgba64le"
            } else {
                "rgba"
            };
            if matches!(ending, "jp2" | "jpx") {
                out.write_all(b"\0\0\0\x0cjP  \r\n\x87\n\0\0\0\x14ftypjp2 \0\0\0\0jp2 ")?;
                out.write_all(b"\0\0\0\x4fjp2h\0\0\0\x16ihdr")?;
                out.write_all(&height.to_be_bytes())?;
                out.write_all(&width.to_be_bytes())?;
                out.write_all(&[0, 4, if options.sixteen { 15 } else { 7 }, 7, 0, 0])?;
                out.write_all(b"\0\0\0\x0fcolr\x01\0\0\0\0\0\x10\0\0\0\x22cdef")?;
                for word in [4u16, 0, 0, 1, 1, 0, 2, 2, 0, 3, 3, 1, 0] {
                    out.write_all(&word.to_be_bytes())?;
                }
                out.write_all(b"\0\0\0\0jp2c")?;
            }
            return encode(
                picture,
                format,
                &data,
                &["jpeg2000", "-pred", "1", "-format", "j2k"],
                None,
                out,
            );
        }
        "dpx" => {
            let mut data = Vec::with_capacity(width as usize * height as usize * 6);
            for channel in [1, 2, 0] {
                for pixel in linear(picture) {
                    let light = super::display(pixel[channel] * pixel[3]);
                    data.extend(((light * 1023.).round() as u16).to_be_bytes());
                }
            }
            return encode(picture, "gbrp10be", &data, &["dpx"], options.rate(), out);
        }
        "jxl" => {
            let mut data = vec![];
            rows(picture, false, options.sixteen, true, &mut data)?;
            let depth = if options.sixteen {
                for pair in data.as_chunks_mut::<2>().0 {
                    *pair = u16::from_be_bytes(*pair).to_ne_bytes();
                }
                BitDepth::Sixteen
            } else {
                BitDepth::Eight
            };
            let options =
                EncoderOptions::new(width as usize, height as usize, ColorSpace::RGBA, depth);
            zune_jpegxl::JxlSimpleEncoder::new(&data, options)
                .encode(out)
                .map_err(|e| format!("JPEG XL could not be saved ({e:?})."))?;
            return Ok(());
        }
        _ => {}
    }
    let mut data = vec![];
    rows(picture, false, false, true, &mut data)?;
    let rgba = ExtendedColorType::Rgba8;
    match ending {
        "ase" | "aseprite" => super::ase::aseprite(width, height, &data, out)?,
        "avif" => super::avif(width, height, &data, options.quality.unwrap_or(90), out)?,
        "bmp" => BmpEncoder::new(out).write_image(&data, width, height, rgba)?,
        "qoi" => QoiEncoder::new(out).write_image(&data, width, height, rgba)?,
        "ico" => IcoEncoder::new(out).write_image(&data, width, height, rgba)?,
        "tga" => TgaEncoder::new(out).write_image(&data, width, height, rgba)?,
        "gif" => {
            for pixel in data.as_chunks_mut::<4>().0 {
                pixel[3] = if pixel[3] < 128 { 0 } else { 255 };
            }
            GifEncoder::new(out).encode(&data, width, height, rgba)?;
        }
        "webp" if options.quality.is_some() => encode(
            picture,
            "rgba",
            &data,
            &[
                "libwebp",
                "-quality",
                &options.quality.unwrap_or(90).to_string(),
            ],
            None,
            out,
        )?,
        "webp" => WebPEncoder::new_lossless(out).write_image(&data, width, height, rgba)?,
        _ => return Err(format!("Gemma cannot save a picture as .{ending}.").into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageFormat;

    #[test]
    fn lossless_pictures_keep_their_colors_and_alpha() {
        let picture = Picture {
            width: 2,
            height: 1,
            pixels: vec![32, 94, 150, 120, 220, 200, 120, 255],
        };
        for ending in ["bmp", "ico", "qoi", "tga", "tiff", "webp", "pam"] {
            let mut encoded = Vec::new();
            write(&picture, ending, Paper::default(), &mut encoded).unwrap();
            let format = ImageFormat::from_extension(ending).unwrap();
            let decoded = image::load_from_memory_with_format(&encoded, format).unwrap();
            assert_eq!(decoded.into_rgba8().as_raw(), &picture.pixels, "{ending}");
        }
    }

    #[test]
    fn gray_and_one_bit_rows_keep_their_last_pixel() {
        for ending in ["pbm", "pgm"] {
            let gray: Vec<u8> = (0..18)
                .map(|i| {
                    if ending == "pgm" {
                        i * 15
                    } else {
                        (i % 2) * 255
                    }
                })
                .collect();
            let picture = Picture {
                width: 9,
                height: 2,
                pixels: gray.iter().flat_map(|&c| [c, c, c, 255]).collect(),
            };
            let mut bytes = Vec::new();
            write(&picture, ending, Paper::default(), &mut bytes).unwrap();
            let read = image::load_from_memory(&bytes).unwrap();
            assert_eq!(read.into_luma8().into_raw(), gray);
        }
    }

    #[test]
    fn deep_pictures_open_with_their_light_and_opacity_even_with_a_wrong_name() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().join("picture.jpg");
        for ending in [
            "psd", "psb", "dds", "tiff", "jxl", "pfm", "tif", "jp2", "j2k", "dpx",
        ] {
            let floating = matches!(ending, "pfm" | "tif" | "dds");
            let alpha = if matches!(ending, "pfm" | "dpx") {
                1.
            } else {
                0.5
            };
            let red = if floating { 3. } else { 0.25 };
            let expected = [red, 0.125, 0.003, alpha];
            let pixels: Vec<_> = expected
                .map(super::super::f16::from_f32)
                .into_iter()
                .flat_map(|x| x.to_le_bytes())
                .collect();
            let picture = Picture {
                width: 16,
                height: 16,
                pixels: pixels.repeat(256),
            };
            let paper = Paper {
                sixteen: !floating || ending == "dds",
                float: floating,
                ..Paper::default()
            };
            let mut data = vec![];
            write(&picture, ending, paper, &mut data).unwrap();
            std::fs::write(&path, data).unwrap();
            let output = gemma::helper("gemma-film")
                .arg("image")
                .arg(&path)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{ending} {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(output.stdout.len(), 16 + 8 * 256, "{ending}");
            for (pixel, wanted) in output.stdout[12..20]
                .as_chunks::<2>()
                .0
                .iter()
                .zip(expected)
            {
                let read = super::super::f16::from_le_bytes(*pixel).to_f32();
                assert!((read - wanted).abs() < 0.001, "{ending} {read} != {wanted}");
            }
        }
    }
}
