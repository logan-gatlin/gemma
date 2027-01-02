use super::{Codec, Frame, Packet, Source};
use ffmpeg_sys_next::*;
use half::f16;
use image::{
    DynamicImage, ImageDecoder as _, ImageFormat, ImageReader, Rgba32FImage, metadata::Orientation,
};
use std::{
    collections::HashMap,
    error::Error,
    fs::File,
    io::{self, BufRead as _, BufReader, Read as _, Seek as _, SeekFrom, Write as _},
    path::Path,
    process::exit,
    thread,
    time::Duration,
};

pub(super) type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
pub(super) const BAD: &str = "This is not a picture Gemma can read, or the file is damaged";
const LARGE: &str = "The picture has more than 100 megapixels.";

pub fn play(mut words: impl Iterator<Item = std::ffi::OsString>) {
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(60));
        exit(1)
    });
    #[cfg(target_os = "linux")]
    unsafe {
        let limit = libc::rlimit {
            rlim_cur: 5 << 30,
            rlim_max: 5 << 30,
        };
        libc::setrlimit(libc::RLIMIT_AS, &limit);
    }
    let name = words.next().unwrap_or_default();
    let mut side = || words.next()?.to_str()?.parse::<u32>().ok();
    let room = side().zip(side());
    if let Err(error) =
        read(Path::new(&name), room.is_some()).and_then(|picture| show(picture, room))
    {
        eprintln!("{error}");
        exit(1)
    }
}

pub(super) fn pixels(width: u32, height: u32) -> Result<usize> {
    if width == 0 || height == 0 {
        return Err(BAD.into());
    }
    if u64::from(width) * u64::from(height) > 100_000_000 {
        return Err(LARGE.into());
    }
    Ok((width * height) as usize)
}

fn linear(sample: f32) -> f32 {
    if sample <= 0.04045 {
        sample / 12.92
    } else {
        ((sample + 0.055) / 1.055).powf(2.4)
    }
}

fn display(sample: f32) -> u8 {
    let value = if sample <= 0.0031308 {
        sample * 12.92
    } else {
        1.055 * sample.powf(1. / 2.4) - 0.055
    };
    (255. * value).round() as u8
}

fn show(picture: DynamicImage, room: Option<(u32, u32)>) -> Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let (width, height) = (picture.width(), picture.height());
    pixels(width, height)?;
    let light = matches!(
        picture,
        DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_)
    );
    if let Some((w, h)) = room {
        let small = picture.thumbnail(w.min(width), h.min(height));
        for n in [small.width(), small.height(), 0] {
            out.write_all(&n.to_le_bytes())?;
        }
        if light {
            for pixel in small.into_rgba32f().pixels() {
                let [r, g, b, a] = pixel.0;
                out.write_all(&[display(b), display(g), display(r), (a * 255.).round() as u8])?;
            }
        } else {
            let mut small = small.into_rgba8();
            small.pixels_mut().for_each(|p| p.0.swap(0, 2));
            out.write_all(&small)?;
        }
    } else {
        let deep = picture.color().bytes_per_pixel() > picture.color().channel_count();
        for n in [width, height, if deep { 8 } else { 4 }] {
            out.write_all(&n.to_le_bytes())?;
        }
        if deep {
            let mut peak = 0f32;
            let mut write = |[r, g, b, a]: [f32; 4]| -> Result<()> {
                if ![r, g, b, a].into_iter().all(f32::is_finite) {
                    return Err(BAD.into());
                }
                for c in [r, g, b] {
                    let value = if light { c } else { linear(c) } * a;
                    peak = peak.max(value);
                    out.write_all(&f16::from_f32(value.clamp(-65504., 65504.)).to_le_bytes())?;
                }
                out.write_all(&f16::from_f32(a.clamp(0., 1.)).to_le_bytes())?;
                Ok(())
            };
            if let DynamicImage::ImageRgb32F(rgb) = picture {
                for pixel in rgb.pixels() {
                    let [r, g, b] = pixel.0;
                    write([r, g, b, 1.])?;
                }
            } else {
                for pixel in picture.into_rgba32f().pixels() {
                    write(pixel.0)?;
                }
            }
            out.write_all(&peak.to_le_bytes())?;
        } else {
            out.write_all(&picture.into_rgba8())?;
        }
    }
    Ok(out.flush()?)
}

pub(super) fn floats(
    width: u32,
    height: u32,
    channels: usize,
    samples: &[f32],
) -> Result<DynamicImage> {
    let n = pixels(width, height)?;
    if !(1..=4).contains(&channels) || samples.len() != channels * n {
        return Err(BAD.into());
    }
    let mut rgba = Vec::with_capacity(4 * n);
    for s in samples.chunks_exact(channels) {
        if channels < 3 {
            rgba.extend([s[0]; 3]);
        } else {
            rgba.extend_from_slice(&s[..3]);
        }
        rgba.push(if channels.is_multiple_of(2) {
            s[channels - 1]
        } else {
            1.
        });
    }
    Ok(Rgba32FImage::from_raw(width, height, rgba)
        .ok_or(BAD)?
        .into())
}

fn embedded(path: &Path) -> Result<DynamicImage> {
    let source = rawler::rawsource::RawSource::new(path)?;
    let decoder = rawler::get_decoder(&source)?;
    let options = Default::default();
    let mut image = decoder
        .preview_image(&source, &options)
        .ok()
        .flatten()
        .or_else(|| decoder.full_image(&source, &options).ok().flatten())
        .or_else(|| decoder.thumbnail_image(&source, &options).ok().flatten())
        .ok_or(BAD)?;
    if let Ok(metadata) = decoder.raw_metadata(&source, &options)
        && let Some(turn) = metadata
            .exif
            .orientation
            .and_then(|n| Orientation::from_exif(n as u8))
    {
        image.apply_orientation(turn);
    }
    Ok(image)
}

fn exposure(path: &Path, rgb: &[f32], nikon: bool) -> Option<f32> {
    fn lights(samples: impl Iterator<Item = [f32; 3]>) -> Vec<f32> {
        let mut v: Vec<_> = samples
            .map(|[r, g, b]| 0.2126 * r + 0.7152 * g + 0.0722 * b)
            .collect();
        v.sort_unstable_by(f32::total_cmp);
        v
    }

    let jpeg = embedded(path).ok()?.into_rgb8();
    let pixels = jpeg.pixels();
    let step = (pixels.len() / 32768).max(1);
    let reference = lights(
        pixels
            .step_by(step)
            .map(|p| p.0.map(|c| linear(f32::from(c) / 255.))),
    );
    let samples = rgb.as_chunks::<3>().0;
    let raw = lights(
        samples
            .iter()
            .step_by((samples.len() / 32768).max(1))
            .copied(),
    );
    let mut ratios = vec![];
    let middle = if nikon { 50..90 } else { 40..65 };
    for q in middle {
        let camera = reference[q * reference.len() / 100];
        let value = raw[q * raw.len() / 100];
        if (0.02..0.85).contains(&camera) && value > 0.001 {
            ratios.push(camera / value);
        }
    }
    ratios.sort_unstable_by(f32::total_cmp);
    Some(ratios.get(ratios.len() / 2)?.clamp(0.5, 4.))
}

fn cr2_limit(file: &mut BufReader<File>) -> Option<u16> {
    let header = file.fill_buf().ok()?;
    if !header.starts_with(b"II*\0") {
        return None;
    }
    let at = u32::from_le_bytes(header.get(12..16)?.try_into().ok()?);
    file.seek(SeekFrom::Start(at.into())).ok()?;
    let mut count = [0; 2];
    file.read_exact(&mut count).ok()?;
    for _ in 0..u16::from_le_bytes(count).min(4096) {
        let mut tag = [0; 12];
        file.read_exact(&mut tag).ok()?;
        if tag[..8] != [0x11, 1, 4, 0, 1, 0, 0, 0] {
            continue;
        }
        let at = u32::from_le_bytes(tag[8..].try_into().ok()?);
        file.seek(SeekFrom::Start(at.into())).ok()?;
        let mut markers = file.fill_buf().ok()?.strip_prefix(&[0xff, 0xd8])?;
        while let &[0xff, kind, hi, lo, bits, ..] = markers {
            if kind == 0xc3 && (1..16).contains(&bits) {
                return Some((1 << bits) - 1);
            }
            if kind == 0xda {
                break;
            }
            markers = markers.get(2 + usize::from(u16::from_be_bytes([hi, lo]))..)?;
        }
        break;
    }
    None
}

fn raw(path: &Path, limit: Option<u16>) -> Result<DynamicImage> {
    use rawler::imgop::{
        develop::RawDevelop,
        render::{BayerDemosaic, ProcessingStep},
    };
    let raw = match rawler::decode_file(path) {
        Ok(raw) => raw,
        Err(error) if error.to_string().contains("HighEfficency") => {
            if let Ok(jpeg) = embedded(path)
                && jpeg.width().min(jpeg.height()) >= 1200
            {
                eprintln!("Camera JPEG");
                return Ok(jpeg);
            }
            return Err("This High Efficiency NEF has no large JPEG. Set RAW recording to Lossless compression on the camera.".into());
        }
        Err(error) => return Err(error.into()),
    };
    pixels(raw.width as u32, raw.height as u32)?;
    if let Some(limit) = limit
        && raw.cpp == 1
        && raw.whitelevel.0.iter().all(|&v| v <= u32::from(limit))
        && let rawler::RawImageData::Integer(samples) = &raw.data
        && samples.iter().any(|&v| v > limit)
    {
        return Err("The raw data in this CR2 picture is damaged.".into());
    }
    let turn = raw
        .orientation
        .and_then(|turn| Orientation::from_exif(turn.to_u16() as u8));
    let mut developer = RawDevelop::default()
        .without(ProcessingStep::AutoWhiteBalance)
        .without(ProcessingStep::TransferFunction)
        .without(ProcessingStep::ToneCurve)
        .without(ProcessingStep::Sharpen)
        .without(ProcessingStep::Denoise);
    developer.bayer_demosaic = BayerDemosaic::Rcd;
    let nikon = raw.make.starts_with("NIKON");
    let mut developed = developer.develop_image(raw)?;
    if developed.channels == 3
        && let Some(scale) = exposure(path, &developed.data, nikon)
    {
        for sample in &mut developed.data {
            *sample *= scale;
        }
    }
    let (width, height) = (developed.width as u32, developed.height as u32);
    let mut picture = if developed.channels == 3 {
        image::Rgb32FImage::from_raw(width, height, developed.data)
            .ok_or(BAD)?
            .into()
    } else {
        floats(width, height, developed.channels, &developed.data)?
    };
    if let Some(turn) = turn {
        picture.apply_orientation(turn);
    }
    Ok(picture)
}

fn jpeg_xl(path: &Path) -> Result<DynamicImage> {
    use jxl_oxide::{
        AllocTracker, JxlImage,
        color::{EnumColourEncoding, RenderingIntent},
    };
    let mut image = JxlImage::builder()
        .alloc_tracker(AllocTracker::with_limit(1 << 30))
        .open(path)?;
    let n = pixels(image.width(), image.height())?;
    image.request_color_encoding(EnumColourEncoding::srgb_linear(RenderingIntent::Relative));
    let first = image.render_frame(0)?;
    let mut stream = first.stream();
    let channels = stream.channels() as usize;
    if !(1..=4).contains(&channels) {
        return Err(BAD.into());
    }
    let mut samples = vec![0f32; channels * n];
    if stream.write_to_buffer(&mut samples) != samples.len() {
        return Err(BAD.into());
    }
    floats(stream.width(), stream.height(), channels, &samples)
}

fn pfm(mut file: BufReader<File>) -> Result<DynamicImage> {
    let mut header = String::new();
    for _ in 0..3 {
        file.by_ref().take(256).read_line(&mut header)?;
    }
    let mut fields = header.split_whitespace();
    let channels = if fields.next() == Some("PF") { 3 } else { 1 };
    let width = fields.next().ok_or(BAD)?.parse()?;
    let height = fields.next().ok_or(BAD)?.parse()?;
    let scale: f32 = fields.next().ok_or(BAD)?.parse()?;
    let count = pixels(width, height)? * channels;
    if scale == 0.
        || !scale.is_finite()
        || file.get_ref().metadata()?.len() < (count * 4 + header.len()) as u64
    {
        return Err(BAD.into());
    }
    let mut data = vec![0.; count];
    let row = channels * width as usize;
    let mut bytes = vec![0; row * 4];
    for line in data.chunks_mut(row).rev() {
        file.read_exact(&mut bytes)?;
        for (sample, &word) in line.iter_mut().zip(bytes.as_chunks::<4>().0) {
            *sample = scale.abs()
                * if scale < 0. {
                    f32::from_le_bytes(word)
                } else {
                    f32::from_be_bytes(word)
                };
        }
    }
    floats(width, height, channels, &data)
}

fn cineon(mut file: BufReader<File>) -> Result<DynamicImage> {
    let mut header = [0; 256];
    file.read_exact(&mut header)?;
    let number = |at| {
        let word = [header[at], header[at + 1], header[at + 2], header[at + 3]];
        if header[0] == 0x80 {
            u32::from_be_bytes(word)
        } else {
            u32::from_le_bytes(word)
        }
    };
    let (width, height) = (number(200), number(204));
    let n = pixels(width, height)?;
    if header[193] != 3 || !matches!(header[198], 10 | 16) || header[192] != 0 {
        return Err(
            "Gemma reads Cineon pictures with three 10- or 16-bit channels, left to right.".into(),
        );
    }
    if file.get_ref().metadata()?.len() < u64::from(number(4)) + 4 * n as u64 {
        return Err(BAD.into());
    }
    file.seek_relative(i64::from(number(4)) - 256)?;
    let level = |n: u32| 10f32.powf(((n & 1023) as f32 - 685.) / 300.);
    let black = level(95);
    let mut samples = Vec::with_capacity(n * 3);
    for _ in 0..n {
        if header[198] == 16 {
            for _ in 0..3 {
                let mut word = [0; 2];
                file.read_exact(&mut word)?;
                let value = if header[0] == 0x80 {
                    u16::from_be_bytes(word)
                } else {
                    u16::from_le_bytes(word)
                };
                samples.push((level(u32::from(value) >> 6) - black) / (1. - black));
            }
            continue;
        }
        let mut word = [0; 4];
        file.read_exact(&mut word)?;
        let rgb = if header[0] == 0x80 {
            u32::from_be_bytes(word)
        } else {
            u32::from_le_bytes(word)
        };
        samples.extend([22, 12, 2].map(|shift| (level(rgb >> shift) - black) / (1. - black)));
    }
    floats(width, height, 3, &samples)
}

fn raw_tiff(file: &mut BufReader<File>, little: bool, first: u32) -> io::Result<bool> {
    let short = |b: [u8; 2]| {
        if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        }
    };
    let long = |b: [u8; 4]| {
        if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        }
    };
    let mut directories = vec![first];
    for index in 0..17 {
        let Some(&offset) = directories.get(index) else {
            break;
        };
        file.seek(SeekFrom::Start(u64::from(offset)))?;
        let mut count = [0; 2];
        file.read_exact(&mut count)?;
        for _ in 0..short(count).min(4096) {
            let mut tag = [0; 12];
            file.read_exact(&mut tag)?;
            match short([tag[0], tag[1]]) {
                50706 | 33422 => return Ok(true),
                262 if matches!(short([tag[8], tag[9]]), 32803 | 34892) => return Ok(true),
                259 if short([tag[8], tag[9]]) == 34713 => return Ok(true),
                330 if index == 0 && directories.len() == 1 => {
                    let n = long(tag[4..8].try_into().unwrap());
                    let at = long(tag[8..].try_into().unwrap());
                    if n == 1 {
                        directories.push(at);
                    } else if n > 1 {
                        let here = file.stream_position()?;
                        file.seek(SeekFrom::Start(u64::from(at)))?;
                        for _ in 0..n.min(16) {
                            let mut entry = [0; 4];
                            file.read_exact(&mut entry)?;
                            directories.push(long(entry));
                        }
                        file.seek(SeekFrom::Start(here))?;
                    }
                }
                _ => {}
            }
        }
    }
    Ok(false)
}

fn read(path: &Path, preview: bool) -> Result<DynamicImage> {
    let mut file = BufReader::new(File::open(path)?);
    let info = file.get_ref().metadata()?;
    if !info.is_file() || info.len() > 1 << 30 {
        return Err("Gemma reads pictures up to one gigabyte.".into());
    }
    let head = file.fill_buf()?;
    if head.len() < 8 {
        return Err(BAD.into());
    }
    if let Some(picture) = crate::ase::first(path) {
        let (width, height, data) = picture?;
        return Ok(image::RgbaImage::from_raw(width, height, data)
            .ok_or(BAD)?
            .into());
    }
    if head.starts_with(b"DDS |\0\0\0")
        && head.get(84..88) == Some(b"DX10")
        && head.get(128..136) == Some(b"\x0a\0\0\0\x03\0\0\0")
    {
        let height = u32::from_le_bytes(head[12..16].try_into()?);
        let width = u32::from_le_bytes(head[16..20].try_into()?);
        let n = pixels(width, height)?;
        if info.len() < 148 + n as u64 * 8 {
            return Err(BAD.into());
        }
        file.seek(SeekFrom::Start(148))?;
        let mut row = vec![0; width as usize * 8];
        let mut data = Vec::with_capacity(n * 4);
        for _ in 0..height {
            file.read_exact(&mut row)?;
            data.extend(
                row.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&v| f16::from_le_bytes(v).to_f32()),
            );
        }
        return Ok(image::Rgba32FImage::from_raw(width, height, data)
            .ok_or(BAD)?
            .into());
    }
    if head.starts_with(b"8BPS") {
        return super::still_psd::read(file).or_else(|_| compressed(path));
    }
    if head.starts_with(b"PF\n") || head.starts_with(b"Pf\n") {
        return pfm(file);
    }
    if matches!(&head[..4], b"\x80\x2a\x5f\xd7" | b"\xd7\x5f\x2a\x80") {
        return cineon(file);
    }
    if head.starts_with(b"\xff\x0a") || head[4..].starts_with(b"JXL ") {
        return jpeg_xl(path);
    }
    let tiff = head.starts_with(b"II*\0") || head.starts_with(b"MM\0*");
    let cr2 = tiff && head[8..].starts_with(b"CR\x02");
    let mut camera = head.starts_with(b"FUJIFILM")
        || head[4..].starts_with(b"ftypcrx ")
        || head.starts_with(b"IIRO")
        || head.starts_with(b"IIRS")
        || head.starts_with(b"MMOR")
        || head.starts_with(b"IIU\0")
        || cr2;
    if tiff && !camera {
        let little = head[0] == b'I';
        let first = head[4..8].try_into().unwrap();
        let first = if little {
            u32::from_le_bytes(first)
        } else {
            u32::from_be_bytes(first)
        };
        camera = raw_tiff(&mut file, little, first).unwrap_or(false);
        file.rewind()?;
    }
    if camera {
        if preview && let Ok(picture) = embedded(path) {
            return Ok(picture);
        }
        return raw(path, if cr2 { cr2_limit(&mut file) } else { None });
    }
    let head = file.fill_buf()?;
    let tga = head.len() >= 18
        && head[1] <= 1
        && matches!(head[2],1..=3|9..=11)
        && matches!(head[16], 8 | 15 | 16 | 24 | 32);
    let format = image::guess_format(head)
        .ok()
        .or_else(|| tga.then_some(ImageFormat::Tga));
    if let Some(format) = format.filter(|f| {
        matches!(
            f,
            ImageFormat::Tiff
                | ImageFormat::Ico
                | ImageFormat::Pnm
                | ImageFormat::Tga
                | ImageFormat::Qoi
        )
    }) {
        let mut input = ImageReader::with_format(file, format);
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(1 << 30);
        input.limits(limits);
        if let Ok(mut decoder) = input.into_decoder() {
            let (w, h) = decoder.dimensions();
            pixels(w, h)?;
            let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
            if let Ok(mut image) = DynamicImage::from_decoder(decoder) {
                image.apply_orientation(turn);
                return Ok(image);
            }
        }
        if format == ImageFormat::Qoi {
            return Err("The QOI picture is cut off or damaged.".into());
        }
    }
    compressed(path)
}

type Tile = image::ImageBuffer<image::Rgba<u16>, Vec<u16>>;

fn rgba(frame: Frame) -> Result<Tile> {
    unsafe {
        let (w, h) = ((*frame.0).width, (*frame.0).height);
        pixels(w as u32, h as u32)?;
        if (*frame.0).format == AVPixelFormat::AV_PIX_FMT_RGBA as i32 {
            let mut tile = Tile::new(w as u32, h as u32);
            for (y, row) in tile.chunks_exact_mut(w as usize * 4).enumerate() {
                let offset = y as isize * (*frame.0).linesize[0] as isize;
                let data = std::slice::from_raw_parts((*frame.0).data[0].offset(offset), row.len());
                for (sample, &v) in row.iter_mut().zip(data) {
                    *sample = u16::from(v) * 257;
                }
            }
            return Ok(tile);
        }
        let output = Frame::new();
        (*output.0).width = w;
        (*output.0).height = h;
        (*output.0).format = AVPixelFormat::AV_PIX_FMT_RGBA64LE as i32;
        let mut scaler = sws_alloc_context();
        if scaler.is_null() {
            return Err(BAD.into());
        }
        let ok = sws_scale_frame(scaler, output.0, frame.0);
        sws_free_context(&mut scaler);
        if ok < 0 {
            return Err(BAD.into());
        }
        let mut tile = Tile::new(w as u32, h as u32);
        let bytes = av_image_copy_to_buffer(
            tile.as_mut_ptr().cast(),
            w * h * 8,
            (*output.0).data.as_ptr().cast(),
            (*output.0).linesize.as_ptr(),
            AVPixelFormat::AV_PIX_FMT_RGBA64LE,
            w,
            h,
            1,
        );
        if bytes != w * h * 8 {
            return Err(BAD.into());
        }
        Ok(tile)
    }
}

fn rotation(data: *const AVPacketSideData, count: i32) -> i32 {
    unsafe {
        let matrix =
            av_packet_side_data_get(data, count, AVPacketSideDataType::AV_PKT_DATA_DISPLAYMATRIX);
        matrix
            .as_ref()
            .filter(|item| item.size >= 36)
            .map_or(0, |item| {
                (-av_display_rotation_get(item.data.cast()) / 90.).round() as i32 & 3
            })
    }
}

fn tile(stream: *mut AVStream, packet: &Packet) -> Result<Tile> {
    let codec = unsafe {
        let id = (*(*stream).codecpar).codec_id;
        let codec = avcodec_find_decoder(id);
        if codec.is_null() {
            return Err(BAD.into());
        }
        let decoder = Codec::new(codec, stream);
        (*decoder.0).max_pixels = 100_000_000;
        (*decoder.0).thread_count = 2;
        decoder.open().ok_or(BAD)?
    };
    rgba(codec.only(packet).ok_or(BAD)?)
}

fn compressed(path: &Path) -> Result<DynamicImage> {
    let source = Source::open(path).map_err(|_| BAD)?;
    let mut tiles: HashMap<i32, Vec<(i64, i64)>> = HashMap::new();
    let mut turn = 0;
    let mut canvas = None;
    let mut alpha = None;
    let mut first = None;
    unsafe {
        let format = &*source.format;
        for i in 0..format.nb_stream_groups as usize {
            let group = &**format.stream_groups.add(i);
            if group.type_ != AVStreamGroupParamsType::AV_STREAM_GROUP_PARAMS_TILE_GRID {
                continue;
            }
            let grid = group.params.tile_grid.as_ref().ok_or(BAD)?;
            let (w, h) = (grid.width as u32, grid.height as u32);
            pixels(w, h)?;
            if !(1..=4096).contains(&grid.nb_tiles) {
                return Err(BAD.into());
            }
            for n in 0..grid.nb_tiles as usize {
                let offset = &*grid.offsets.add(n);
                if offset.idx >= group.nb_entries {
                    return Err(BAD.into());
                }
                let entry = &**group.entries.add(offset.idx as usize);
                if entry.type_ != AVStreamGroupEntryType::AV_STREAM_GROUP_ENTRY_STREAM {
                    return Err(BAD.into());
                }
                let stream = entry.__bindgen_anon_1.stream.as_ref().ok_or(BAD)?;
                let x = i64::from(offset.horizontal) - i64::from(grid.horizontal_offset);
                let y = i64::from(offset.vertical) - i64::from(grid.vertical_offset);
                tiles.entry(stream.index).or_default().push((x, y));
            }
            turn = rotation(grid.coded_side_data, grid.nb_coded_side_data);
            canvas = Some(Tile::new(w, h));
            break;
        }
        if tiles.is_empty() {
            let index = av_find_best_stream(
                source.format,
                AVMediaType::AVMEDIA_TYPE_VIDEO,
                -1,
                -1,
                std::ptr::null_mut(),
                0,
            );
            let stream = *source.streams().get(index as usize).ok_or(BAD)?;
            let codec = &*(*stream).codecpar;
            turn = rotation(codec.coded_side_data, codec.nb_coded_side_data);
            tiles.insert(index, vec![(0, 0)]);
            if codec.codec_id == AVCodecID::AV_CODEC_ID_AV1 {
                for &other in source.streams() {
                    let info = &*(*other).codecpar;
                    if other != stream
                        && info.codec_id == codec.codec_id
                        && info.width == codec.width
                        && info.height == codec.height
                        && matches!(info.format, n if n == AVPixelFormat::AV_PIX_FMT_GRAY8 as i32 || n == AVPixelFormat::AV_PIX_FMT_GRAY10LE as i32 || n == AVPixelFormat::AV_PIX_FMT_GRAY12LE as i32)
                    {
                        alpha = Some((*other).index);
                        tiles.insert((*other).index, vec![]);
                        break;
                    }
                }
            }
        }
        let packet = Packet::new();
        let mut opacity = None;
        while !tiles.is_empty() {
            if av_read_frame(source.format, packet.0) < 0 {
                return Err(BAD.into());
            }
            let index = (*packet.0).stream_index;
            if let Some(places) = tiles.remove(&index) {
                let plane = tile(*source.streams().get(index as usize).ok_or(BAD)?, &packet)?;
                if Some(index) == alpha {
                    opacity = Some(plane);
                } else if let Some(ref mut target) = canvas {
                    for (x, y) in places {
                        image::imageops::replace(target, &plane, x, y);
                    }
                } else {
                    first = Some(plane);
                }
            }
            av_packet_unref(packet.0);
        }
        if let (Some(first), Some(opacity)) = (&mut first, opacity) {
            if opacity.dimensions() != first.dimensions() {
                return Err(BAD.into());
            }
            for (color, a) in first.pixels_mut().zip(opacity.pixels()) {
                color[3] = a[0];
            }
        }
    }
    let image = DynamicImage::ImageRgba16(canvas.or(first).ok_or(BAD)?);
    Ok(match turn {
        1 => image.rotate90(),
        2 => image.rotate180(),
        3 => image.rotate270(),
        _ => image,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn a_camera_name_does_not_make_a_tiff_raw_and_a_short_qoi_fails() {
        let image = image::RgbImage::from_raw(2, 1, b"NIKON!".to_vec()).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("picture.nef");
        let mut data = Cursor::new(vec![]);
        image.write_to(&mut data, ImageFormat::Tiff).unwrap();
        std::fs::write(&file, data.into_inner()).unwrap();
        assert_eq!(read(&file, false).unwrap().into_rgb8(), image);
        let mut data = Cursor::new(vec![]);
        image.write_to(&mut data, ImageFormat::Qoi).unwrap();
        std::fs::write(&file, &data.into_inner()[..18]).unwrap();
        assert!(
            read(&file, false)
                .unwrap_err()
                .to_string()
                .contains("cut off")
        );
    }
}
