mod ase;
mod still;
use crate::{
    editor::{self, blank, plain},
    keeping::{Taken, around, aside, carry, discard, location, put},
    naming::flaw,
};
pub use ase::Animation;
use exr::{
    image::{Encoding, SpecificChannels, write::WritableImage as _},
    math::Vec2,
    prelude::f16,
};
use gemma::{
    FrameRate, Interrupt, Picture, project,
    sound::{RATE, Sample},
};
use gemma_shared::{Wary, calm, system, watch};
use image::{
    ExtendedColorType, GrayImage, ImageEncoder as _, Luma,
    codecs::jpeg::{JpegEncoder, PixelDensity},
    imageops,
};
use serde::Deserialize;
use std::{
    error::Error,
    ffi::OsStr,
    fs::File,
    io::{self, BufWriter, Cursor, Read as _, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};
use tempfile::TempPath;

pub type Failure = Box<dyn Error>;

const LARGEST: u32 = 32768;
const HEAVIEST: usize = (1 << 28) - 4;
const SAMPLE: usize = size_of::<Sample>();
const SPARE: u64 = 16;
const FINE: u8 = 95;
const HEAD: usize = 44;
const RATE_AT: usize = 24;
const STILL: u32 = 6;
const SRGB: &[u8] = include_bytes!("../assets/srgb.icc");

fn full() -> Failure {
    io::Error::new(io::ErrorKind::StorageFull, editor::FULL).into()
}

pub fn folder(file: &Path) -> Result<&Path, Failure> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    if let Some(flaw) = flaw(&name).filter(|_| cfg!(windows)) {
        return Err(flaw.into());
    }
    let folder = file.parent();
    let folder = folder.filter(|folder| *folder != Path::new(""));
    let folder = folder.unwrap_or(Path::new("."));
    if folder.is_dir() {
        Ok(folder)
    } else {
        Err(project::no_folder(folder).into())
    }
}

pub fn develop(
    picture: &Picture,
    path: &Path,
    taken: &Taken,
) -> io::Result<(PathBuf, Option<String>)> {
    put(draft(picture, path)?, path, taken).map_err(|failure| plain(failure.error))
}

pub fn draft(picture: &Picture, path: &Path) -> io::Result<TempPath> {
    let mut file = blank(around(path))?;
    print(
        picture,
        path.extension().unwrap_or_default(),
        Paper::default(),
        Wary(&mut file),
    )?;
    Ok(file.into_temp_path())
}

#[derive(Clone, Copy, Default, Deserialize)]
pub struct Paper {
    sixteen: bool,
    #[serde(default)]
    float: bool,
    quality: Option<u8>,
    ppi: Option<u16>,
    #[serde(skip)]
    series: Option<FrameRate>,
}

impl Paper {
    fn rate(self) -> Option<String> {
        self.series
            .map(|FrameRate(n, d)| format!("framesPerSecond={n}/{d}"))
    }

    pub fn series(picture: &Picture, rate: FrameRate) -> Self {
        Self {
            sixteen: Paint::of(picture) == Paint::Rgba16f,
            series: Some(rate),
            ..Self::default()
        }
    }
}

fn display(linear: f32) -> f32 {
    let light = linear.clamp(0., 1.);
    if light <= 0.0031308 {
        light * 12.92
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    }
}

fn half_pixel(pixel: &[u8]) -> [f32; 4] {
    let channels = pixel.as_chunks::<2>().0;
    [0, 1, 2, 3].map(|i| f16::from_le_bytes(channels[i]).to_f32())
}

fn noise(x: usize, y: usize) -> f32 {
    let mut n = ((x + 32768 * y) as u32).wrapping_add(0x9e3779b9);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    n ^= n >> 16;
    ((n & 65535) as f32 - (n >> 16) as f32) / 65536.
}

fn light(n: u8) -> f32 {
    static LEVELS: std::sync::LazyLock<[f32; 256]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|n| {
            let shown = n as f32 / 255.;
            if shown <= 0.04045 {
                shown / 12.92
            } else {
                ((shown + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    LEVELS[usize::from(n)]
}

fn black([r, g, b, a]: [u8; 4]) -> [u8; 3] {
    static BLACK: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
        (0..65536)
            .map(|i| {
                let linear = light(i as u8);
                (255. * display(linear * (i / 256) as f32 / 255.)).round() as u8
            })
            .collect()
    });
    if a == 255 {
        return [r, g, b];
    }
    let row = usize::from(a) * 256;
    [r, g, b].map(|n| BLACK[row + usize::from(n)])
}

fn rows(
    picture: &Picture,
    jpg: bool,
    sixteen: bool,
    alpha: bool,
    mut out: impl io::Write,
) -> io::Result<()> {
    let Picture {
        width,
        height,
        pixels,
    } = picture;
    let deep = pixels.len() == Paint::Rgba16f.weigh(*width, *height);
    let width = *width as usize;
    let mut row = Vec::with_capacity(width * 8);
    let mut errors = vec![[0.; 3]; if deep && !sixteen { width } else { 0 }];
    for (y, line) in pixels
        .chunks_exact(width * if deep { 8 } else { 4 })
        .enumerate()
    {
        row.clear();
        if deep {
            let mut left = [0.; 3];
            let mut corner = [0.; 3];
            for (x, pixel) in line.as_chunks::<8>().0.iter().enumerate() {
                let [r, g, b, a] = half_pixel(pixel);
                let rgb = [r, g, b].map(|n| {
                    display(if jpg {
                        n
                    } else if a > 0. {
                        n / a
                    } else {
                        0.
                    })
                });
                if sixteen {
                    for c in rgb {
                        row.extend(((c * 65535.).round() as u16).to_be_bytes());
                    }
                    if alpha {
                        row.extend(((a * 65535.).round() as u16).to_be_bytes());
                    }
                } else {
                    let above = errors[x];
                    let d = noise(x, y);
                    for (i, value) in rgb.into_iter().enumerate() {
                        let n = value * 255.;
                        let target = n + 0.75 * (left[i] + above[i]) - 0.5 * corner[i];
                        let q = if value <= 0. {
                            0
                        } else if value >= 1. - f32::EPSILON {
                            255
                        } else {
                            (target + d).clamp(n - 1., n + 1.).round() as u8
                        };
                        row.push(q);
                        left[i] = if value <= 0. || value >= 1. - f32::EPSILON {
                            0.
                        } else {
                            (target - f32::from(q)).clamp(-1.5, 1.5)
                        };
                    }
                    corner = above;
                    errors[x] = left;
                    if alpha {
                        row.push((a * 255.).round() as u8);
                    }
                }
            }
        } else {
            for &pixel in line.as_chunks::<4>().0 {
                if jpg {
                    for c in black(pixel) {
                        row.push(c);
                        if sixteen {
                            row.push(c);
                        }
                    }
                } else {
                    let colors = &pixel[..if alpha { 4 } else { 3 }];
                    if sixteen {
                        for &c in colors {
                            row.extend([c, c]);
                        }
                    } else {
                        row.extend_from_slice(colors);
                    }
                }
            }
        }
        out.write_all(&row)?;
    }
    Ok(())
}

pub fn lost_alpha(picture: &Picture, ending: &str) -> Option<String> {
    if !matches!(
        ending,
        "jpg"
            | "jpeg"
            | "jfif"
            | "hdr"
            | "rgbe"
            | "pfm"
            | "ppm"
            | "pnm"
            | "pgm"
            | "pbm"
            | "dpx"
            | "gif"
    ) || !still::transparent(picture)
    {
        return None;
    }
    Some(if ending == "gif" {
        "GIF keeps only fully transparent or opaque pixels.".into()
    } else {
        format!("A .{ending} file has no transparency. Gemma used a black background.")
    })
}

pub fn print(
    picture: &Picture,
    ending: &OsStr,
    options: Paper,
    out: impl io::Write,
) -> io::Result<()> {
    let (width, height) = (picture.width, picture.height);
    let ending = ending.to_string_lossy().to_lowercase();
    let made = calm(|| -> Result<(), Failure> {
        let mut paper = BufWriter::new(out);
        if ending == "exr" {
            let mut bytes = Cursor::new(Vec::new());
            deep(picture, &mut bytes, options.series)?;
            paper.write_all(bytes.get_ref())?;
        } else if matches!(ending.as_str(), "jpg" | "jpeg" | "jfif") {
            let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
            rows(picture, true, false, false, &mut pixels)?;
            let mut jpeg = Vec::new();
            let sink: &mut dyn io::Write = if options.series.is_some() {
                &mut jpeg
            } else {
                &mut paper
            };
            let mut encoder = JpegEncoder::new_with_quality(sink, options.quality.unwrap_or(FINE));
            encoder.set_icc_profile(SRGB.into())?;
            if let Some(ppi) = options.ppi {
                encoder.set_pixel_density(PixelDensity::dpi(ppi));
            }
            encoder.write_image(&pixels, width, height, ExtendedColorType::Rgb8)?;
            if let Some(rate) = options.rate() {
                paper.write_all(&jpeg[..2])?;
                paper.write_all(&[0xff, 0xfe])?;
                paper.write_all(&u16::try_from(rate.len() + 2)?.to_be_bytes())?;
                paper.write_all(rate.as_bytes())?;
                paper.write_all(&jpeg[2..])?;
            }
        } else if ending != "png" {
            still::write(picture, &ending, options, &mut paper)?;
        } else {
            let alpha = options.series.is_some() || still::transparent(picture);
            let mut info = png::Info::with_size(width, height);
            info.icc_profile = Some(SRGB.into());
            info.pixel_dims = options.ppi.map(|ppi| {
                let per_meter = (f64::from(ppi) / 0.0254).round() as u32;
                png::PixelDimensions {
                    xppu: per_meter,
                    yppu: per_meter,
                    unit: png::Unit::Meter,
                }
            });
            info.color_type = if alpha {
                png::ColorType::Rgba
            } else {
                png::ColorType::Rgb
            };
            info.bit_depth = if options.sixteen {
                png::BitDepth::Sixteen
            } else {
                png::BitDepth::Eight
            };
            let mut encoder = png::Encoder::with_info(&mut paper, info)?;
            if let Some(rate) = options.rate() {
                encoder.add_text_chunk("Description".into(), rate)?;
            }
            let mut writer = encoder.write_header()?;
            let mut stream = writer.stream_writer_with_size(65536)?;
            rows(picture, false, options.sixteen, alpha, &mut stream)?;
            stream.finish()?;
            writer.finish()?;
        }
        paper.flush()?;
        Ok(())
    });
    made.map_err(|error| io::Error::other(error.to_string()))
}

fn deep(
    picture: &Picture,
    paper: &mut Cursor<Vec<u8>>,
    rate: Option<FrameRate>,
) -> Result<(), Failure> {
    let size = (picture.width as usize, picture.height as usize);
    let deep = Paint::of(picture) == Paint::Rgba16f;
    let channels = SpecificChannels::rgba(|at: Vec2<usize>| {
        let i = at.1 * size.0 + at.0;
        if !deep {
            let [r, g, b, a] = picture.pixels.as_chunks::<4>().0[i];
            let alpha = f32::from(a) / 255.;
            let [r, g, b] = [r, g, b].map(|c| f16::from_f32(light(c) * alpha));
            return (r, g, b, f16::from_f32(alpha));
        }
        let pixel = picture.pixels.as_chunks::<8>().0[i].as_chunks::<2>().0;
        let [red, green, blue, alpha] = [0, 1, 2, 3].map(|i| f16::from_le_bytes(pixel[i]));
        (red, green, blue, alpha)
    });
    let mut image =
        exr::image::Image::from_encoded_channels(size, Encoding::SMALL_LOSSLESS, channels);
    image.layer_data.attributes.frames_per_second = rate.map(|FrameRate(n, d)| (n as i32, d));
    Ok(image.write().to_buffered(paper)?)
}

fn weights(source: u32, target: u32) -> Vec<Vec<(usize, f32)>> {
    let scale = f64::from(source) / f64::from(target);
    (0..target)
        .map(|i| {
            let start = f64::from(i) * scale;
            if target > source {
                let at = (start + 0.5 * scale - 0.5).clamp(0., f64::from(source - 1));
                let part = at.fract() as f32;
                return vec![(at.floor() as usize, 1. - part), (at.ceil() as usize, part)];
            }
            let end = start + scale;
            (start.floor() as u32..(end.ceil() as u32).min(source))
                .map(|at| {
                    let x = f64::from(at);
                    (
                        at as usize,
                        ((end.min(x + 1.) - start.max(x)) / scale) as f32,
                    )
                })
                .collect()
        })
        .collect()
}

pub fn resized(
    picture: Picture,
    size: (u32, u32),
    fit: bool,
    paint: Paint,
) -> Result<Picture, Failure> {
    let (width, height) = size;
    check(width, height)?;
    let source = Paint::of(&picture);
    if picture.width == 0
        || picture.height == 0
        || picture.pixels.len() != source.weigh(picture.width, picture.height)
    {
        return Err("This picture is not complete.".into());
    }
    if size == (picture.width, picture.height) && source == paint {
        return Ok(picture);
    }
    let (w, h) = if fit {
        let scale =
            (width as f64 / picture.width as f64).min(height as f64 / picture.height as f64);
        let side = |n| ((f64::from(n) * scale).round() as u32).max(1);
        (side(picture.width), side(picture.height))
    } else {
        size
    };
    let mut pixels = vec![0; paint.weigh(width, height)];
    let left = (width - w) / 2;
    let top = (height - h) / 2;
    let across = weights(picture.width, w);
    let down = weights(picture.height, h);
    let stride = picture.width as usize;
    for (y, rows) in down.iter().enumerate() {
        for (x, columns) in across.iter().enumerate() {
            let mut sample = [0f32; 4];
            for &(v, dy) in rows {
                for &(u, dx) in columns {
                    let i = v * stride + u;
                    let value = if source == Paint::Rgba16f {
                        half_pixel(&picture.pixels[i * 8..i * 8 + 8])
                    } else {
                        let rgba = &picture.pixels[i * 4..i * 4 + 4];
                        let a = f32::from(rgba[3]) / 255.;
                        [
                            light(rgba[0]) * a,
                            light(rgba[1]) * a,
                            light(rgba[2]) * a,
                            a,
                        ]
                    };
                    for (sum, part) in sample.iter_mut().zip(value) {
                        *sum += part * (dx * dy);
                    }
                }
            }
            let i = (top as usize + y) * width as usize + left as usize + x;
            if paint == Paint::Rgba16f {
                let channels = pixels[i * 8..i * 8 + 8].as_chunks_mut::<2>().0;
                for (bytes, n) in channels.iter_mut().zip(sample) {
                    *bytes = f16::from_f32(n).to_le_bytes();
                }
            } else {
                let [r, g, b, a] = sample;
                if a > 0. {
                    let color = |n| (255. * display(n / a)).round() as u8;
                    pixels[i * 4..i * 4 + 4].copy_from_slice(&[
                        color(r),
                        color(g),
                        color(b),
                        (255. * a).round() as u8,
                    ]);
                }
            }
        }
    }
    Ok(Picture {
        width,
        height,
        pixels,
    })
}

pub enum Recovery {
    Ready,
    Empty,
    Unplayable,
}

pub fn mend(
    made: &mut File,
    ending: &str,
    whole: u64,
    end: &[u8],
    partial: bool,
) -> io::Result<Recovery> {
    let ready = match ending {
        "mp4" | "m4v" | "mov" | "3gp" => return cut(made, partial),
        name if Video::choose(name, "animated").is_some() => {
            let bytes = made.metadata()?.len();
            if bytes > 0 && partial && whole == 0 && !plays(made, false)? {
                return Ok(Recovery::Unplayable);
            }
            bytes > 0
        }
        "wav" | "wave" => Wave::mend(made)?,
        name if sound_codec(name, "").is_some() => {
            let bytes = made.metadata()?.len();
            if bytes > 0 && partial && !plays(made, true)? {
                return Ok(Recovery::Unplayable);
            }
            bytes > 0
        }
        "png" | "jpg" | "exr" => {
            let size = made.metadata()?.len();
            if size != whole && size > 0 {
                made.rewind()?;
                image::ImageReader::new(io::BufReader::new(&mut *made))
                    .with_guessed_format()?
                    .decode()
                    .map_err(io::Error::other)?;
                let tail: &[u8] = match ending {
                    "png" => b"IEND\xaeB`\x82",
                    "jpg" => &[255, 217],
                    _ => &[],
                };
                made.seek(SeekFrom::End(-(tail.len() as i64)))?;
                let mut bytes = [0; 8];
                made.read_exact(&mut bytes[..tail.len()])?;
                if &bytes[..tail.len()] != tail {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            }
            size > 0
        }
        _ => {
            if made.metadata()?.len() < whole {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            made.set_len(whole)?;
            made.seek(SeekFrom::End(0))?;
            made.write_all(end)?;
            whole > 0 || !end.is_empty()
        }
    };
    Ok(if ready {
        Recovery::Ready
    } else {
        Recovery::Empty
    })
}

pub fn check(width: u32, height: u32) -> Result<(), Failure> {
    if [width, height]
        .iter()
        .all(|side| (1..=LARGEST).contains(side))
    {
        return Ok(());
    }
    Err(format!("A picture has 1 to {LARGEST} pixels a side.").into())
}

fn element(id: &[u8], body: &[u8]) -> Vec<u8> {
    let size = (1 << 56 | body.len() as u64).to_be_bytes();
    [id, &size, body].concat()
}

fn leader((width, height): (u32, u32), audio: bool, alpha: bool) -> Vec<u8> {
    let whole = |id: &[u8], value: u32| element(id, &value.to_be_bytes());
    let track = |number: u32, codec: &[u8], look: Vec<u8>| {
        let track = [
            whole(b"\xd7", number),
            whole(b"\x73\xc5", number),
            whole(b"\x83", number),
            element(b"\x86", codec),
            look,
        ];
        element(b"\xae", &track.concat())
    };
    let look = [
        whole(b"\xb0", width),
        whole(b"\xba", height),
        element(b"\x2e\xb5\x24", if alpha { b"RGBA" } else { b"NV12" }),
    ];
    let mut tracks = track(1, b"V_UNCOMPRESSED", element(b"\xe0", &look.concat()));
    if audio {
        let tone = [
            element(b"\xb5", &(RATE as f32).to_be_bytes()),
            whole(b"\x9f", 2),
            whole(b"\x62\x64", 32),
        ];
        tracks.extend(track(
            2,
            b"A_PCM/FLOAT/IEEE",
            element(b"\xe1", &tone.concat()),
        ));
    }
    [
        element(b"\x1a\x45\xdf\xa3", &element(b"\x42\x82", b"matroska")),
        b"\x18\x53\x80\x67\x01\xff\xff\xff\xff\xff\xff\xff".to_vec(),
        element(b"\x15\x49\xa9\x66", &whole(b"\x2a\xd7\xb1", 1)),
        element(b"\x16\x54\xae\x6b", &tracks),
    ]
    .concat()
}

fn block(track: u8, at: u64, pace: FrameRate, size: usize) -> Vec<u8> {
    let at = u128::from(at) * u128::from(pace.1) * 1_000_000_000 / u128::from(pace.0);
    let at = element(b"\xe7", &(at as u64).to_be_bytes());
    let block = [
        &b"\xa3"[..],
        &(1 << 56 | (size as u64 + 4)).to_be_bytes(),
        &[0x80 | track, 0, 0, 0x80],
    ];
    let block = block.concat();
    let all = 1 << 56 | (at.len() + block.len() + size) as u64;
    [&b"\x1f\x43\xb6\x75"[..], &all.to_be_bytes(), &at, &block].concat()
}

struct Part {
    kind: [u8; 4],
    from: u64,
    to: u64,
}

fn parts(film: &mut File, mut from: u64, end: u64) -> io::Result<Vec<Part>> {
    let mut found = vec![];
    while from + 8 <= end {
        film.seek(SeekFrom::Start(from))?;
        let (mut size, mut kind, mut long) = ([0; 4], [0; 4], [0; 8]);
        film.read_exact(&mut size)?;
        film.read_exact(&mut kind)?;
        let size = match u32::from_be_bytes(size).into() {
            1 if from + 16 <= end => {
                film.read_exact(&mut long)?;
                u64::from_be_bytes(long)
            }
            size => size,
        };
        let to = from.saturating_add(size);
        if size < 8 || to > end {
            break;
        }
        found.push(Part { kind, from, to });
        from = to;
    }
    Ok(found)
}

fn field(film: &mut File, part: &Part, path: &[&[u8; 4]], offset: u64) -> io::Result<[u8; 4]> {
    if let Some(found) = within(film, part, path)?
        && found.from + offset + 4 <= found.to
    {
        return read(film, found.from + offset);
    }
    Ok([0; 4])
}

fn plays(file: &mut File, audio: bool) -> io::Result<bool> {
    file.rewind()?;
    let decode = if audio {
        "-map 0:a:0 -frames:a 1 -c:a pcm_f32le -f wav"
    } else {
        "-map 0:v:0 -frames:v 1 -vf scale=2:2 -c:v png -f image2pipe"
    };
    let sample = gemma::helper("ffmpeg")
        .args(["-v", "error", "-protocol_whitelist", "fd", "-i", "fd:"])
        .args(decode.split_whitespace())
        .arg("pipe:1")
        .stdin(file.try_clone()?)
        .output()?;
    let data = &sample.stdout;
    Ok(sample.status.success()
        && if audio {
            data.windows(4)
                .position(|part| part == b"data")
                .is_some_and(|at| data.len() > at + 8)
        } else {
            !data.is_empty()
        })
}

fn cut(film: &mut File, partial: bool) -> io::Result<Recovery> {
    let length = film.metadata()?.len();
    if length == 0 {
        return Ok(Recovery::Empty);
    }
    let whole = parts(film, 0, length)?;
    let Some(index) = whole.iter().find(|part| &part.kind == b"moov") else {
        return Ok(Recovery::Unplayable);
    };
    let Some(track) = within(film, index, &[b"trak", b"mdia"])? else {
        return Ok(Recovery::Unplayable);
    };
    if &field(film, &track, &[b"hdlr"], 16)? != b"vide" {
        return Ok(Recovery::Unplayable);
    }
    let mut video = field(film, &track, &[b"minf", b"stbl", b"stsz"], 16)? != [0; 4];
    let mut end = 0;
    for part in &whole {
        if !video && &part.kind == b"moof" {
            video = field(film, part, &[b"traf", b"tfhd"], 12)? == 1u32.to_be_bytes()
                && field(film, part, &[b"traf", b"trun"], 12)? != [0; 4];
        }
        if video && &part.kind == b"mdat" && part.to > part.from + 8 {
            end = part.to.max(index.to);
        }
    }
    if end == 0 || partial && !plays(film, false)? {
        return Ok(Recovery::Unplayable);
    }
    film.set_len(end)?;
    Ok(Recovery::Ready)
}

fn within(film: &mut File, part: &Part, path: &[&[u8; 4]]) -> io::Result<Option<Part>> {
    let (mut from, mut to, mut found) = (part.from, part.to, None);
    for kind in path {
        let inner = parts(film, from + 8, to)?;
        let Some(part) = inner.into_iter().find(|part| part.kind == **kind) else {
            return Ok(None);
        };
        (from, to) = (part.from, part.to);
        found = Some(part);
    }
    Ok(found)
}

fn read(film: &mut File, at: u64) -> io::Result<[u8; 4]> {
    let mut read = [0; 4];
    film.seek(SeekFrom::Start(at))?;
    film.read_exact(&mut read)?;
    Ok(read)
}

fn bind(film: &mut File, lasts: f64, silent: bool, live: bool) -> io::Result<()> {
    let length = film.metadata()?.len();
    let whole = parts(film, 0, length)?;
    let Some(index) = whole.into_iter().find(|part| &part.kind == b"moov") else {
        return Ok(());
    };
    let Some(head) = within(film, &index, &[b"mvhd"])? else {
        return Ok(());
    };
    let pace = f64::from(u32::from_be_bytes(read(film, head.from + 20)?));
    let lasts = if live {
        (lasts * pace).ceil()
    } else {
        (lasts * pace).round()
    } as u32;
    let mut set = vec![];
    for track in parts(film, index.from + 8, index.to)? {
        if &track.kind != b"trak" {
            continue;
        }
        let Some(kind) = within(film, &track, &[b"mdia", b"hdlr"])? else {
            continue;
        };
        let media = &read(film, kind.from + 16)?;
        if media == b"soun" && silent {
            set.push((track.from + 4, *b"free"));
        } else if media == b"vide" || media == b"soun" && !live {
            let shown = within(film, &track, &[b"tkhd"])?;
            set.extend(shown.map(|part| (part.from + 28, lasts.to_be_bytes())));
            if let Some(part) = within(film, &track, &[b"edts", b"elst"])? {
                set.push((part.to - 12, lasts.to_be_bytes()));
            }
        }
    }
    let known = u32::from_be_bytes(read(film, head.from + 24)?);
    let longest = if silent || !live {
        lasts
    } else {
        lasts.max(known)
    };
    set.push((head.from + 24, longest.to_be_bytes()));
    for (at, value) in set {
        film.seek(SeekFrom::Start(at))?;
        film.write_all(&value)?;
    }
    Ok(())
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Paint {
    Rgba8,
    Rgba16f,
    Nv12,
}

impl Paint {
    pub fn of(picture: &Picture) -> Self {
        if picture.pixels.len() == Self::Rgba16f.weigh(picture.width, picture.height) {
            Self::Rgba16f
        } else {
            Self::Rgba8
        }
    }

    pub fn weigh(self, width: u32, height: u32) -> usize {
        let count = width as usize * height as usize;
        match self {
            Self::Rgba8 => 4 * count,
            Self::Rgba16f => 8 * count,
            Self::Nv12 => 3 * count / 2,
        }
    }
}

fn dark((width, height): (u32, u32)) -> Vec<u8> {
    let mut dark = vec![128; Paint::Nv12.weigh(width, height)];
    dark[..width as usize * height as usize].fill(16);
    dark
}

fn fitted(taken: Picture, (width, height): (u32, u32)) -> Result<Vec<u8>, Failure> {
    let part = [(width, taken.width), (height, taken.height)]
        .map(|(to, from)| f64::from(to) / f64::from(from));
    let part = part[0].min(part[1]) / 2.;
    let [w, h] = [(taken.width, width), (taken.height, height)]
        .map(|(from, most)| ((f64::from(from) * part).round() as u32).clamp(1, most / 2));
    let [x, y] = [width / 2 - w, height / 2 - h].map(|room| room / 2);
    let lay = |plane: Vec<u8>, blank: u8, times: u32| {
        let print = GrayImage::from_raw(taken.width * times / 2, taken.height * times / 2, plane);
        let print = print.ok_or("This picture is not complete.")?;
        let print = imageops::resize(&print, w * times, h * times, imageops::FilterType::Triangle);
        let mut paper = GrayImage::from_pixel(width * times / 2, height * times / 2, Luma([blank]));
        imageops::replace(&mut paper, &print, (x * times).into(), (y * times).into());
        Ok::<_, Failure>(paper.into_raw())
    };
    let (light, tint) = taken
        .pixels
        .split_at(taken.width as usize * taken.height as usize);
    let tint = tint.as_chunks::<2>().0;
    let [far, near] = [0, 1].map(|side| lay(tint.iter().map(|tint| tint[side]).collect(), 128, 1));
    let mut pixels = lay(light.to_vec(), 16, 2)?;
    pixels.extend(
        far?.into_iter()
            .zip(near?)
            .flat_map(|(far, near)| [far, near]),
    );
    Ok(pixels)
}

pub fn filmed(mut taken: Picture) -> Picture {
    const BRIGHT: [f32; 3] = [0.2126, 0.7152, 0.0722];
    for pixel in taken.pixels.as_chunks_mut::<4>().0 {
        let rgb = black(*pixel);
        pixel[..3].copy_from_slice(&rgb);
    }
    let [width, height] = [taken.width, taken.height].map(|side| side.max(2) & !1);
    let (row, tall) = (taken.width as usize, taken.height as usize - 1);
    let pixels = taken.pixels.as_chunks::<4>().0;
    let light = |[r, g, b]: [f32; 3]| BRIGHT[0] * r + BRIGHT[1] * g + BRIGHT[2] * b;
    let at = |x: usize, y: usize| {
        let [r, g, b, _] = pixels[y.min(tall) * row + x.min(row - 1)];
        [r, g, b].map(f32::from)
    };
    let mut made = Vec::with_capacity(Paint::Nv12.weigh(width, height));
    for y in 0..height as usize {
        made.extend((0..width as usize).map(|x| (16.5 + light(at(x, y)) * 219. / 255.) as u8));
    }
    for y in (0..height as usize).step_by(2) {
        for x in (0..width as usize).step_by(2) {
            let mut mean = [0.; 3];
            for (x, part) in [(x.max(1) - 1, 0.125), (x, 0.25), (x + 1, 0.125)] {
                for color in [at(x, y), at(x, y + 1)] {
                    for (mean, color) in mean.iter_mut().zip(color) {
                        *mean += part * color;
                    }
                }
            }
            let tint = |color: f32, reach| 128.5 + (color - light(mean)) / reach * 224. / 255.;
            made.extend([tint(mean[2], 1.8556), tint(mean[0], 1.5748)].map(|tint| tint as u8));
        }
    }
    Picture {
        width,
        height,
        pixels: made,
    }
}

fn effort((width, height): (u32, u32), live: bool) -> &'static str {
    match (live, width as usize * height as usize) {
        (true, ..10_000_000) => "-preset veryfast -bf 0",
        (true, _) => {
            "-preset veryfast -bf 0 -x264-params sliced-threads=1:sync-lookahead=0:rc-lookahead=5"
        }
        (false, ..2_500_000) => "-preset medium",
        (false, ..10_000_000) => "-preset medium -threads 6 -rc-lookahead 20",
        (false, ..40_000_000) => {
            "-preset medium -x264-params sliced-threads=1:sync-lookahead=0:rc-lookahead=10"
        }
        (false, _) => {
            "-preset medium -bf 0 -refs 1 -x264-params sliced-threads=1:sync-lookahead=0:rc-lookahead=2"
        }
    }
}

#[derive(Clone, Copy)]
pub struct FilmFormat {
    pub fps: FrameRate,
    pub size: Option<(u32, u32)>,
    pub alpha: bool,
    pub audio: bool,
    pub live: bool,
}

#[derive(Clone, Copy)]
pub struct Video {
    container: &'static str,
    picture: &'static str,
    sound: &'static str,
    pub alpha: bool,
}

impl Video {
    fn sparse(self, film: FilmFormat) -> bool {
        film.live && self.timed() && !self.picture.starts_with("libaom")
    }

    fn timed(self) -> bool {
        matches!(self.container, "mp4" | "mov" | "3gp")
    }

    pub fn choose(ending: &str, codec: &str) -> Option<Self> {
        let aac = "aac -b:a 320k";
        let pcm = "pcm_s24le";
        let mpeg = "mpeg2video -q:v 2 -pix_fmt yuv420p";
        let (container, picture, sound, alpha) = match ending {
            "mp4" | "m4v" if codec == "av1" => (
                "mp4",
                "libaom-av1 -cpu-used 8 -crf 26 -b:v 0 -row-mt 1 -pix_fmt yuv420p",
                aac,
                false,
            ),
            "mp4" | "m4v" => ("mp4", "libx264", aac, false),
            "3gp" => ("3gp", "libx264", aac, false),
            "mov" if codec == "hap" => ("mov", "hap -format hap_alpha -chunks 4", pcm, true),
            "mov" => (
                "mov",
                "prores_ks -profile:v 4 -pix_fmt yuva444p10le",
                pcm,
                true,
            ),
            "mkv" => ("matroska", "libx264", "flac -sample_fmt s32", false),
            "webm" => (
                "webm",
                "libvpx-vp9 -pix_fmt yuva420p -b:v 0 -crf 24 -cpu-used 5 -row-mt 1 -tile-columns 2 -auto-alt-ref 0",
                "libopus -b:a 192k",
                true,
            ),
            "dv" => (
                "dv",
                "dvvideo",
                "pcm_s16le -ar 48000 -ac 2 -af apad=pad_len=1920",
                false,
            ),
            "avi" => ("avi", "mpeg4 -q:v 2 -pix_fmt yuv420p", "pcm_s24le", false),
            "mpg" | "mpeg" | "vob" => ("vob", mpeg, "mp2 -b:a 384k", false),
            "ts" => ("mpegts", "libx264", aac, false),
            "m2ts" | "mts" => ("mpegts", "libx264", "ac3 -b:a 384k", false),
            "mxf" => ("mxf", "mpeg2video -pix_fmt yuv422p -q:v 2", pcm, false),
            "wmv" => (
                "asf",
                "wmv2 -q:v 2 -pix_fmt yuv420p",
                "wmav2 -b:a 192k",
                false,
            ),
            "flv" => ("flv", "libx264", aac, false),
            "ogv" => (
                "ogv",
                "libtheora -q:v 8 -g 1 -pix_fmt yuv420p",
                "libvorbis -q:a 6",
                false,
            ),
            "apng" => ("apng", "apng -plays 0 -compression_level 4", "", true),
            "gif" if codec == "animated" => ("gif", "gif -loop 0 -gifflags 0", "", true),
            "webp" if codec == "animated" => (
                "webp",
                "libwebp_anim -quality 90 -loop 0 -compression_level 3",
                "",
                true,
            ),
            "avif" if codec == "animated" => (
                "avif",
                "libaom-av1 -cpu-used 8 -crf 24 -b:v 0 -row-mt 1 -loop 0",
                "",
                true,
            ),
            _ => return None,
        };
        Some(Self {
            container,
            picture,
            sound,
            alpha,
        })
    }

    fn settings(self, film: FilmFormat, size: (u32, u32), look: &str) -> Result<String, Failure> {
        let Self {
            container,
            picture,
            sound,
            ..
        } = self;
        let FilmFormat {
            fps: FrameRate(num, den),
            live,
            audio,
            ..
        } = film;
        if audio && sound.is_empty() {
            return Err("This animation cannot hold sound. Save the sound separately.".into());
        }
        if picture.starts_with("hap") && (size.0 % 4 != 0 || size.1 % 4 != 0) {
            return Err("HAP needs a width and height divisible by four.".into());
        }
        let (num, den) = match (container, size) {
            ("dv", (720, 576)) => (25, 1),
            ("dv", (720, 480)) => (30000, 1001),
            ("dv", _) => return Err("DV needs a picture of 720 × 576 or 720 × 480 pixels.".into()),
            _ => (num, den),
        };
        let mut settings = format!(
            "-c:v {picture} -enc_time_base:v {den}:{num} -max_muxing_queue_size 4096 -flush_packets 1"
        );
        if container == "flv" {
            settings += " -bf 0";
        }
        if container == "mp4" && picture.starts_with("libaom") && size.0 >= 128 {
            settings += " -tiles 2x1";
        }
        if picture == "libx264" {
            settings += &format!(" {} -crf 14", effort(size, live));
        }
        if audio {
            settings += &format!(" -c:a {sound}");
        } else {
            settings += " -an";
        }
        if self.sparse(film) {
            settings += " -fps_mode vfr";
        } else {
            settings += &format!(" -fps_mode cfr -r {num}/{den}");
        }
        if self.timed() {
            if !live {
                let (mut a, mut b) = (RATE, num);
                while b != 0 {
                    (a, b) = (b, a % b);
                }
                let scale = RATE / a * num;
                settings += &format!(" -movie_timescale {RATE} -video_track_timescale {scale}");
            }
            settings += " -movflags +hybrid_fragmented+delay_moov -frag_duration 1000000";
        }
        if matches!(container, "avi" | "asf" | "ogv" | "dv") {
            settings +=
                " -colorspace smpte170m -color_primaries bt709 -color_trc bt709 -color_range tv";
        } else if !self.alpha || container == "webm" || picture.starts_with("prores") {
            settings +=
                " -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv";
        }
        if container == "mpegts" && sound.starts_with("ac3") {
            settings += " -mpegts_m2ts_mode 1";
        }
        match container {
            "gif" => {
                settings += " -vf split[a][b];[a]palettegen=stats_mode=single[p];[b][p]paletteuse=new=1:dither=sierra2_4a"
            }
            "avif" => settings += AVIF_PLANES,
            "avi" | "asf" | "ogv" | "dv" => {
                let format = if container == "dv" && size.1 == 480 {
                    "yuv411p"
                } else {
                    "yuv420p"
                };
                settings += " -vf ";
                if container == "dv" {
                    settings += &format!("fps={num}/{den}:eof_action=pass,");
                }
                settings +=
                    &format!("scale=in_color_matrix=bt709:out_color_matrix=bt601,format={format}")
            }
            "webm" => settings += " -vf scale=out_color_matrix=bt709:out_range=tv,format=yuva420p",
            "mov" if picture.starts_with("prores") => {
                settings += " -vf scale=out_color_matrix=bt709:out_range=tv,format=yuva444p10le"
            }
            _ => settings += &format!(" -vf {look}"),
        }
        Ok(format!("{settings} -f {container}"))
    }
}

const AVIF_PLANES: &str = " -map 0:v:0 -map 0:v:0 -filter:v:0 scale=out_color_matrix=bt709:out_range=tv,format=yuv444p -colorspace:v:0 bt709 -color_primaries:v:0 bt709 -color_trc:v:0 iec61966-2-1 -filter:v:1 alphaextract,setparams=colorspace=bt709:range=full -colorspace:v:1 bt709 -crf:v:1 0";

pub fn avif(
    width: u32,
    height: u32,
    rgba: &[u8],
    quality: u8,
    out: &mut impl io::Write,
) -> Result<(), Failure> {
    let mut file = tempfile::tempfile()?;
    let crf = 63 - u32::from(quality.min(100)) * 63 / 100;
    let planes = if rgba.as_chunks::<4>().0.iter().any(|p| p[3] < 255) {
        AVIF_PLANES
    } else {
        " -vf scale=out_color_matrix=bt709:out_range=tv,format=yuv444p -colorspace bt709 -color_primaries bt709 -color_trc iec61966-2-1"
    };
    let settings = format!(
        "-v error -y -f rawvideo -pix_fmt rgba -s {width}x{height} -i - -c:v libaom-av1 -still-picture 1 -cpu-used 6 -crf {crf}{planes} -f avif fd:"
    );
    let mut maker = Maker::start(
        gemma::helper("ffmpeg")
            .args(settings.split_whitespace())
            .stdout(file.try_clone()?),
        &Interrupt::default(),
    )?;
    maker.feed(rgba)?;
    maker.finish()?;
    file.rewind()?;
    io::copy(&mut file, out)?;
    Ok(())
}

fn clear_frames(file: &mut File) -> io::Result<()> {
    file.rewind()?;
    let mut gif = io::BufReader::new(file);
    let byte = |gif: &mut io::BufReader<&mut File>| -> io::Result<u8> {
        let mut part = [0];
        gif.read_exact(&mut part)?;
        Ok(part[0])
    };
    let palette = |flags: u8| {
        if flags & 128 == 0 {
            0
        } else {
            6 << (flags & 7)
        }
    };
    gif.seek_relative(10)?;
    let global = palette(byte(&mut gif)?);
    gif.seek_relative(2 + global)?;
    loop {
        match byte(&mut gif)? {
            0x3b => return Ok(()),
            0x21 => {
                if byte(&mut gif)? == 0xf9 {
                    let mut control = [0; 6];
                    gif.read_exact(&mut control)?;
                    if control[1] & 1 == 0 {
                        control[4] = 255;
                    }
                    control[1] = 9;
                    gif.seek(SeekFrom::Current(-6))?;
                    gif.get_mut().write_all(&control)?;
                    continue;
                }
            }
            0x2c => {
                gif.seek_relative(8)?;
                let local = palette(byte(&mut gif)?);
                gif.seek_relative(local + 1)?;
            }
            _ => return Err(io::ErrorKind::InvalidData.into()),
        }
        loop {
            let n = byte(&mut gif)?;
            if n == 0 {
                break;
            }
            gif.seek_relative(i64::from(n))?;
        }
    }
}

pub struct Recorder {
    pub video: Video,
    film: FilmFormat,
    stop: Interrupt,
    camera: Option<(Maker, (u32, u32))>,
    ticks: u32,
    fed: u32,
    fresh: bool,
    last: Vec<u8>,
    early: Option<File>,
    heard: usize,
    silent: bool,
    whole: bool,
    reel: File,
    pub place: PathBuf,
}

impl Recorder {
    pub fn new(
        film: FilmFormat,
        stop: &Interrupt,
        (reel, place): (File, PathBuf),
    ) -> io::Result<Self> {
        let early = film
            .audio
            .then(|| tempfile::tempfile_in(around(&place)))
            .transpose()
            .map_err(plain)?;
        Ok(Self {
            video: if film.alpha {
                Video {
                    container: "mov",
                    picture: "png -pix_fmt rgba -compression_level 4",
                    sound: "aac -b:a 320k",
                    alpha: true,
                }
            } else {
                Video::choose("mp4", "").unwrap()
            },
            film,
            stop: stop.clone(),
            camera: None,
            ticks: 0,
            fed: 0,
            fresh: false,
            last: Vec::new(),
            early,
            heard: 0,
            silent: true,
            whole: false,
            reel,
            place,
        })
    }

    fn roll(&mut self, taken: (u32, u32)) -> Result<Maker, Failure> {
        let FilmFormat { audio, alpha, .. } = self.film;
        let (width, height) = self.film.size.unwrap_or(taken);
        check(width, height)?;
        if self.video.container != "dv" && !alpha && (width % 2 != 0 || height % 2 != 0) {
            return Err("A film needs an even width and height.".into());
        }
        let paint = if alpha { Paint::Rgba8 } else { Paint::Nv12 };
        if paint.weigh(taken.0, taken.1) > HEAVIEST {
            return Err(
                "This picture is too large for a film. Save it as pictures instead.".into(),
            );
        }
        let mut look = if alpha {
            "format=rgba".to_owned()
        } else {
            "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709".to_owned()
        };
        if (width, height) != taken {
            look += &format!(",scale={width}:{height}");
        }
        let codec = self.video.settings(self.film, (width, height), &look)?;
        let mut maker = Maker::start(
            gemma::helper("ffmpeg")
                .args(["-v", "error", "-y", "-f", "matroska", "-i", "-"])
                .args(codec.split_whitespace())
                .arg("fd:")
                .stdout(self.reel.try_clone()?),
            &self.stop,
        )?;
        if self.film.live && self.video.picture != "libx264" {
            let pipe = maker.child.stdin.take().unwrap();
            maker.spool = Some(Spool::new(around(&self.place), pipe));
        }
        watch(Some(self.reel.try_clone()?));
        maker.feed(&leader(taken, audio, alpha))?;
        let Some(mut early) = self.early.take() else {
            return Ok(maker);
        };
        early.rewind()?;
        let (mut at, mut sound) = (0, Vec::new());
        while (&mut early).take(1 << 16).read_to_end(&mut sound)? > 0 {
            maker.feed(&block(2, at, RATE.into(), sound.len()))?;
            maker.feed(&sound)?;
            at += sound.len() as u64 / SAMPLE as u64;
            sound.clear();
        }
        Ok(maker)
    }

    fn show(&mut self, at: u32) -> Result<(), Failure> {
        let Some((camera, _)) = &mut self.camera else {
            return Ok(());
        };
        let needed = SPARE * self.last.len() as u64;
        if system::room(around(&self.place)).is_some_and(|room| room < needed) {
            return Err(full());
        }
        camera.feed(&block(1, at.into(), self.film.fps, self.last.len()))?;
        camera.feed(&self.last)?;
        (self.fed, self.fresh) = (at + 1, false);
        Ok(())
    }

    pub fn change(&mut self, taken: Option<Picture>) -> Result<(), Failure> {
        let size = taken.as_ref().map(|taken| (taken.width, taken.height));
        let alpha = self.film.alpha;
        let requested = self.film.size.filter(|_| alpha);
        let Some(own) = self
            .camera
            .as_ref()
            .map(|(_, size)| *size)
            .or(size.map(|size| requested.unwrap_or(size)))
        else {
            return Ok(());
        };
        let blank = || {
            if alpha {
                vec![0; Paint::Rgba8.weigh(own.0, own.1)]
            } else {
                dark(own)
            }
        };
        if self.camera.is_none() {
            self.camera = Some((self.roll(own)?, own));
            if self.ticks > 0 {
                self.last = blank();
                let count = if self.video.sparse(self.film) {
                    1
                } else {
                    self.ticks
                };
                for at in 0..count {
                    self.show(at)?;
                }
            }
        }
        self.last = match taken {
            None => blank(),
            Some(taken) if alpha => resized(taken, own, requested.is_none(), Paint::Rgba8)?.pixels,
            Some(taken) if size == Some(own) => taken.pixels,
            Some(taken) => fitted(taken, own)?,
        };
        self.fresh = true;
        Ok(())
    }

    pub fn hold(&mut self) -> Result<(), Failure> {
        if self.fresh
            || !self.video.sparse(self.film)
            || self.ticks >= self.fed + self.film.fps.0 / self.film.fps.1 / STILL
        {
            self.show(self.ticks)?;
        }
        self.ticks += 1;
        Ok(())
    }

    pub fn expose(&mut self, taken: Option<Picture>) -> Result<(), Failure> {
        self.change(taken)?;
        self.hold()
    }

    pub fn record(&mut self, sound: &[Sample]) -> Result<(), Failure> {
        let sound: Vec<_> = sound
            .as_flattened()
            .iter()
            .flat_map(|value| {
                let value = limited(*value);
                self.silent &= value == 0.;
                value.to_le_bytes()
            })
            .collect();
        if sound.is_empty() {
            return Ok(());
        }
        match &mut self.camera {
            Some((camera, _)) => {
                let at = self.heard as u64;
                camera.feed(&block(2, at, RATE.into(), sound.len()))?;
                camera.feed(&sound)?;
            }
            None => Wary(self.early.as_mut().ok_or("This film has no sound track.")?)
                .write_all(&sound)?,
        }
        self.heard += sound.len() / SAMPLE;
        Ok(())
    }

    fn linger(&mut self) -> Result<(), Failure> {
        if self.fed < self.ticks {
            self.show(self.ticks - 1)?;
        }
        Ok(())
    }

    fn wrap(&mut self, end: Option<f64>) -> Result<(), Failure> {
        let camera = self.camera.take();
        let (camera, _) = camera.ok_or("The node gives no picture in this time.")?;
        camera.finish()?;
        let pictures = self.film.fps.seconds(self.ticks);
        let lasts = if self.film.live || self.silent {
            end.unwrap_or(pictures)
        } else {
            let sound = self.heard as f64 / f64::from(RATE);
            if end.is_some() {
                sound
            } else {
                pictures.min(sound)
            }
        };
        if self.video.container == "gif" {
            clear_frames(&mut self.reel)?;
        }
        if self.video.timed() {
            bind(&mut self.reel, lasts, self.silent, self.film.live)?;
        }
        self.whole = true;
        Ok(())
    }

    pub fn finish(&mut self, end: Option<f64>) -> Result<(), Failure> {
        self.linger()?;
        self.wrap(end)
    }

    pub fn develop(
        &mut self,
        file: &Path,
        taken: &Taken,
        end: Option<f64>,
    ) -> Result<(PathBuf, Option<String>), Failure> {
        self.finish(end)?;
        let (file, said, ()) =
            carry(&self.reel, &self.place, file, taken, |_| Ok(())).map_err(plain)?;
        Ok((file, said))
    }

    pub fn close(&mut self) {
        if !self.whole {
            let _ = self.linger();
            let _ = self.wrap(None);
        }
    }

    pub fn rescue(mut self, file: &Path) -> Option<String> {
        let whole = self.whole;
        self.close();
        let goal = destination(file, whole);
        let place = &self.place;
        let kept = match cut(&mut self.reel, true) {
            Ok(Recovery::Ready) => carry(&self.reel, place, &goal, &Taken::Next, |_| Ok(()))
                .map(|(kept, _, ())| kept)
                .or_else(|_| aside(&self.reel, place, &goal)),
            Ok(Recovery::Empty) => {
                discard(&self.reel, place);
                return None;
            }
            Ok(Recovery::Unplayable) => {
                return Some(format!(
                    "The film in {} has no complete picture to play.",
                    location(place)
                ));
            }
            Err(error) => Err(error),
        };
        let is = match kept {
            Ok(kept) => format!("saved as {}.", location(&kept)),
            Err(_) => format!("still in {}.", location(place)),
        };
        let part = if whole { "" } else { " up to there" };
        Some(format!("The film{part} is {is}"))
    }

    pub fn discard(self) {
        discard(&self.reel, &self.place);
    }
}

pub fn destination(file: &Path, whole: bool) -> PathBuf {
    let mut goal = file.to_owned();
    if !whole {
        let mut name = file.file_stem().unwrap_or_default().to_owned();
        name.push(" unfinished");
        if let Some(ending) = file.extension() {
            name.push(".");
            name.push(ending);
        }
        goal.set_file_name(name);
    }
    goal
}

fn limited(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1., 1.)
    } else {
        0.
    }
}

pub struct Wave {
    paper: BufWriter<Wary<File>>,
    bytes: u16,
    channels: u16,
}

impl Wave {
    pub fn new(file: File, rate: u32, channels: u16, codec: &str) -> io::Result<Self> {
        let mut paper = BufWriter::new(Wary(file));
        let bytes = match codec {
            "16" => 2,
            "float" => 4,
            _ => 3,
        };
        paper.write_all(&Self::head(rate, channels, bytes, 0))?;
        Ok(Self {
            paper,
            bytes,
            channels,
        })
    }

    fn head(rate: u32, channels: u16, bytes: u16, size: u64) -> [u8; HEAD] {
        let long = |size: u64| u32::try_from(size).unwrap_or(u32::MAX).to_le_bytes();
        let format = if bytes == 4 { 3 } else { 1 };
        let mut head = [0; HEAD];
        for (at, part) in [
            (0, &b"RIFF"[..]),
            (4, &long(size + 36)),
            (8, b"WAVEfmt \x10\0\0\0"),
            (20, &[format, 0, channels as u8, 0]),
            (RATE_AT, &rate.to_le_bytes()),
            (28, &(u32::from(bytes * channels) * rate).to_le_bytes()),
            (32, &(bytes * channels).to_le_bytes()),
            (34, &(bytes * 8).to_le_bytes()),
            (36, b"data"),
            (40, &long(size)),
        ] {
            head[at..at + part.len()].copy_from_slice(part);
        }
        head
    }

    fn mend(sound: &mut File) -> io::Result<bool> {
        let size = sound.metadata()?.len().saturating_sub(HEAD as u64);
        if size == 0 {
            return Ok(false);
        }
        let rate = u32::from_le_bytes(read(sound, RATE_AT as u64)?);
        let channels = u16::from(read(sound, 20)?[2]);
        let layout = read(sound, 32)?;
        let bytes = u16::from(layout[2]) / 8;
        let stride = u64::from(layout[0]);
        if !matches!(channels, 1 | 2)
            || !matches!(bytes, 2..=4)
            || stride != u64::from(channels * bytes)
            || rate > 1_000_000
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let size = size / stride * stride;
        sound.set_len(HEAD as u64 + size)?;
        sound.rewind()?;
        sound.write_all(&Self::head(rate, channels, bytes, size))?;
        Ok(size > 0)
    }

    pub fn write(&mut self, sound: &[Sample]) -> io::Result<()> {
        for &value in sound
            .iter()
            .flat_map(|frame| &frame[..usize::from(self.channels)])
        {
            let value = if value.is_finite() { value } else { 0. };
            let bytes = match self.bytes {
                4 => value.to_le_bytes(),
                n => {
                    let peak = (1 << (n * 8 - 1)) - 1;
                    ((f64::from(limited(value)) * f64::from(peak)).round() as i32).to_le_bytes()
                }
            };
            self.paper.write_all(&bytes[..usize::from(self.bytes)])?;
        }
        Ok(())
    }
}

pub fn sound_codec(ending: &str, codec: &str) -> Option<&'static str> {
    Some(match ending {
        "wav" | "wave" => "",
        "flac" => "flac -sample_fmt s32 -f flac",
        "mp3" => "libmp3lame -q:a 1 -f mp3",
        "m4a" if codec == "alac" => "alac -f ipod",
        "m4a" => "aac -b:a 256k -f ipod",
        "aac" => "aac -b:a 256k -f adts",
        "ogg" | "oga" if codec != "opus" => "libvorbis -q:a 6 -f ogg",
        "opus" | "ogg" | "oga" => "libopus -b:a 160k -f opus",
        "aif" | "aiff" => "pcm_s24be -f aiff",
        "caf" => "pcm_f32le -f caf",
        "mka" => "flac -sample_fmt s32 -f matroska",
        "wma" => "wmav2 -b:a 192k -f asf",
        "ac3" => "ac3 -b:a 384k -f ac3",
        "wv" => "wavpack -f wv",
        "tta" => "tta -sample_fmt s32 -f tta",
        "w64" => "pcm_f32le -f w64",
        "au" => "pcm_s24be -f au",
        _ => return None,
    })
}

pub enum SoundWriter {
    Wave(Wave),
    Encoder(Maker, usize),
}

impl SoundWriter {
    pub fn new(
        file: File,
        rate: u32,
        mono: bool,
        codec: &str,
        options: &str,
    ) -> Result<Self, Failure> {
        if !(1..=1_000_000).contains(&rate) {
            return Err("This sample rate is outside the range for a recording.".into());
        }
        let channels = if mono { 1 } else { 2 };
        if options.is_empty() {
            return Ok(Self::Wave(Wave::new(file, rate, channels, codec)?));
        }
        let target = match options.split_whitespace().next() {
            Some("wmav2") => format!("-ar {}", rate.min(48_000)),
            Some("libopus") => "-ar 48000".into(),
            _ => String::new(),
        };
        let settings = format!(
            "-v error -y -f f32le -ar {rate} -ac {channels} -i - {target} -c:a {options} fd:"
        );
        let maker = Maker::start(
            gemma::helper("ffmpeg")
                .args(settings.split_whitespace())
                .stdout(file),
            &Interrupt::default(),
        )?;
        Ok(Self::Encoder(maker, usize::from(channels)))
    }

    pub fn write(&mut self, sound: &[Sample]) -> Result<(), Failure> {
        match self {
            Self::Wave(wave) => Ok(wave.write(sound)?),
            Self::Encoder(maker, channels) => {
                let bytes = sound
                    .iter()
                    .flat_map(|frame| &frame[..*channels])
                    .flat_map(|&v| {
                        if v.is_finite() {
                            v.to_le_bytes()
                        } else {
                            [0; 4]
                        }
                    })
                    .collect::<Vec<_>>();
                maker.feed(&bytes)
            }
        }
    }

    pub fn finish(self) -> Result<(), Failure> {
        match self {
            Self::Wave(mut wave) => Ok(wave.paper.flush()?),
            Self::Encoder(maker, _) => maker.finish(),
        }
    }
}

struct Spool {
    folder: PathBuf,
    roll: Option<std::sync::Arc<File>>,
    next: u64,
    send: std::sync::mpsc::SyncSender<(std::sync::Arc<File>, u64, usize)>,
    writer: thread::JoinHandle<io::Result<()>>,
}

impl Spool {
    fn new(folder: &Path, mut pipe: std::process::ChildStdin) -> Self {
        let (send, receive) =
            std::sync::mpsc::sync_channel::<(std::sync::Arc<File>, u64, usize)>(32768);
        let writer = thread::spawn(move || {
            let mut scratch = vec![0; 1 << 20];
            let mut last = std::time::Instant::now();
            for (roll, mut at, mut left) in receive {
                while left > 0 {
                    let n = left.min(scratch.len());
                    system::read_at(&roll, &mut scratch[..n], at)?;
                    Wary(&mut pipe).write_all(&scratch[..n])?;
                    if last.elapsed() >= Duration::from_secs(1) {
                        crate::saver::progressed();
                        last = std::time::Instant::now();
                    }
                    at += n as u64;
                    left -= n;
                }
            }
            Ok(())
        });
        Self {
            folder: folder.into(),
            send,
            writer,
            roll: None,
            next: 0,
        }
    }

    fn feed(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.next >= 256 << 20 {
            self.roll = None;
        }
        if self.roll.is_none() {
            self.roll = Some(tempfile::tempfile_in(&self.folder)?.into());
            self.next = 0;
        }
        let file = self.roll.as_ref().unwrap();
        system::write_at(file, bytes, self.next)?;
        self.send
            .send((file.clone(), self.next, bytes.len()))
            .map_err(|_| io::ErrorKind::BrokenPipe)?;
        self.next += bytes.len() as u64;
        Ok(())
    }

    fn finish(self) -> io::Result<()> {
        drop(self.send);
        self.writer
            .join()
            .map_err(|_| io::Error::other("The film writer stopped."))?
    }
}

pub struct Maker {
    spool: Option<Spool>,
    stop: Interrupt,
    child: Child,
    said: File,
}

impl Maker {
    pub fn start(command: &mut Command, stop: &Interrupt) -> Result<Self, Failure> {
        let said = tempfile::tempfile()?;
        let command = command.stdin(Stdio::piped());
        let child = command.stderr(said.try_clone()?).spawn();
        let child = child.map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => "Gemma needs FFmpeg for this. Please install it.".into(),
            _ => format!("FFmpeg does not start: {}", editor::plain(error)),
        })?;
        Ok(Self {
            stop: stop.clone(),
            child,
            said,
            spool: None,
        })
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Result<(), Failure> {
        if let Some(spool) = &mut self.spool {
            return match spool.feed(bytes) {
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Err(self.trouble()),
                result => Ok(result?),
            };
        }
        let pipe = self.child.stdin.as_mut();
        let fed = pipe.is_some_and(|pipe| Wary(pipe).write_all(bytes).is_ok());
        if fed { Ok(()) } else { Err(self.trouble()) }
    }

    pub fn finish(mut self) -> Result<(), Failure> {
        if let Some(spool) = self.spool.take()
            && let Err(e) = spool.finish()
        {
            if e.kind() == io::ErrorKind::BrokenPipe {
                return Err(self.trouble());
            }
            return Err(e.into());
        }
        drop(self.child.stdin.take());
        self.ends()
    }

    fn ends(&mut self) -> Result<(), Failure> {
        loop {
            if self.stop.ended() {
                return Err("Stopped".into());
            }
            match self.child.try_wait()? {
                Some(status) if status.success() => return Ok(()),
                Some(_) => return Err(self.trouble()),
                None => thread::sleep(Duration::from_millis(2)),
            }
        }
    }

    fn trouble(&mut self) -> Failure {
        let _ = self.child.wait();
        let mut said = String::new();
        let _ = self.said.rewind();
        let _ = self.said.read_to_string(&mut said);
        if said.contains("No space left on device") {
            return full();
        }
        let reason = said.to_ascii_lowercase();
        let mentions = |words: &[&str]| words.iter().any(|word| reason.contains(word));
        if mentions(&[
            "unknown encoder",
            "encoder not found",
            "unrecognized option",
            "unknown output format",
        ]) {
            return "This FFmpeg installation lacks the requested encoder or option. Update FFmpeg or choose another format.".into();
        }
        if mentions(&["sample rate", "samplerate", "sample_rate"]) {
            return "This encoder cannot use the sound’s sample rate. Save as WAV to keep the original rate.".into();
        }
        if mentions(&["frame rate", "framerate", "timebase", "time base"]) {
            return "This format cannot use the project’s frame rate. Try 25 or 30 frames per second.".into();
        }
        if mentions(&[
            "width",
            "height",
            "dimensions",
            "resolution",
            "image size",
            "tiles",
        ]) {
            return "This encoder cannot use the picture size. Try an even width and height such as 1280 × 720.".into();
        }
        if mentions(&["permission denied", "read-only file system"]) {
            return "The encoder cannot write here. Choose a folder where you can save files."
                .into();
        }
        if mentions(&["cannot allocate memory", "out of memory"]) {
            return "The encoder ran out of memory. Close other programs and try again.".into();
        }
        "The encoder could not write this file. Try another format or codec.".into()
    }
}

impl Drop for Maker {
    fn drop(&mut self) {
        watch(None);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patience::until;
    use image::{ImageDecoder as _, ImageReader};
    use std::{f32::consts::TAU, fs};

    fn encoded(picture: &Picture, ending: &OsStr, options: Paper) -> io::Result<Vec<u8>> {
        let mut bytes = vec![];
        print(picture, ending, options, &mut bytes)?;
        Ok(bytes)
    }

    #[test]
    fn print_keeps_the_density_and_steps_of_a_deep_gradient() {
        let level = |x: usize| 100. + 20. * (x % 512) as f64 / 511.;
        let pixels = (0..512 * 71)
            .flat_map(|i| {
                let light = f16::from_f64(((level(i) / 255. + 0.055) / 1.055).powf(2.4));
                [light, light, light, f16::ONE]
                    .into_iter()
                    .flat_map(f16::to_le_bytes)
            })
            .collect();
        let picture = Picture {
            width: 512,
            height: 71,
            pixels,
        };
        let options = Paper {
            ppi: Some(300),
            ..Paper::default()
        };
        let png =
            |sixteen| encoded(&picture, "png".as_ref(), Paper { sixteen, ..options }).unwrap();
        let deep = png(true);
        let reader = png::Decoder::new(Cursor::new(&deep)).read_info().unwrap();
        let density = reader.info().pixel_dims.unwrap();
        assert_eq!(
            (density.xppu, density.yppu, density.unit),
            (11811, 11811, png::Unit::Meter)
        );
        let deep = image::load_from_memory(&deep).unwrap();
        let fine = deep.as_rgb16().unwrap();
        for (sample, pixel) in fine.pixels().zip(picture.pixels.as_chunks::<8>().0) {
            let value = f16::from_le_bytes([pixel[0], pixel[1]]).to_f64();
            let screen = 1.055 * value.powf(1. / 2.4) - 0.055;
            assert!((f64::from(sample[0]) - screen * 65535.).abs() < 1.);
        }
        let plain = image::load_from_memory(&png(false)).unwrap();
        let bytes = plain.as_rgb8().unwrap().as_raw();
        for y in 0..64 {
            for x in 0..=504 {
                let error = (0..64)
                    .map(|i| {
                        let col = x + i % 8;
                        f64::from(bytes[3 * ((i / 8 + y) * 512 + col)]) - level(col)
                    })
                    .sum::<f64>()
                    / 64.;
                assert!(error.abs() < 0.1, "{x},{y} differs by {error}");
            }
        }
        let tiny = Picture {
            width: 1,
            height: 1,
            pixels: [0.000008, 0., 0., 0.000008]
                .into_iter()
                .flat_map(|c| f16::from_f32(c).to_le_bytes())
                .collect(),
        };
        let data = encoded(
            &tiny,
            "png".as_ref(),
            Paper {
                sixteen: true,
                ..options
            },
        )
        .unwrap();
        let image = image::load_from_memory(&data).unwrap().to_rgba16();
        assert_eq!(image[(0, 0)].0, [65535, 0, 0, 1]);
        let picture = Picture {
            width: 16,
            height: 16,
            pixels: f16::from_f32(0.5).to_le_bytes().repeat(16 * 16 * 4),
        };
        let jpeg = encoded(&picture, "jpg".as_ref(), options).unwrap();
        let white = image::load_from_memory(&jpeg).unwrap().to_rgb8();
        assert!(white[(8, 8)].0.iter().all(|&c| c.abs_diff(188) <= 1));
        assert!(
            jpeg.windows(12)
                .any(|part| &part[..5] == b"JFIF\0" && part[7..] == [1, 1, 44, 1, 44])
        );
    }

    #[test]
    fn a_saved_picture_names_its_colors() {
        let picture = Picture {
            width: 1,
            height: 1,
            pixels: vec![255, 128, 0, 255],
        };
        for ending in ["png", "jpg"] {
            let paper = encoded(&picture, ending.as_ref(), Paper::default()).unwrap();
            if ending == "png" {
                let image = image::load_from_memory(&paper).unwrap();
                assert_eq!(image.as_rgb8().unwrap().as_raw(), &[255, 128, 0]);
            }
            let reader = ImageReader::new(Cursor::new(paper)).with_guessed_format();
            let mut decoder = reader.unwrap().into_decoder().unwrap();
            assert_eq!(decoder.icc_profile().unwrap().as_deref(), Some(SRGB));
        }
    }

    #[test]
    fn a_picture_of_another_size_lies_whole_in_the_middle_of_a_film() {
        let (light, tint) = ([90; 8 * 16], [[60, 200]; 4 * 8]);
        let taken = Picture {
            width: 8,
            height: 16,
            pixels: [&light[..], tint.as_flattened()].concat(),
        };
        let pixels = fitted(taken, (16, 8)).unwrap();
        let (light, tint) = pixels.split_at(16 * 8);
        let shows = |x: usize| (6..10).contains(&x);
        for (i, shown) in light.iter().enumerate() {
            assert_eq!(*shown, if shows(i % 16) { 90 } else { 16 });
        }
        for (i, shown) in tint.as_chunks::<2>().0.iter().enumerate() {
            assert_eq!(
                *shown,
                if shows(i % 8 * 2) {
                    [60, 200]
                } else {
                    [128; 2]
                }
            );
        }
    }

    #[test]
    fn editing_and_web_films_keep_the_pictures_and_the_track() {
        check_films(&["mp4 av1", "mov", "mov hap", "webm", "mkv", "3gp"]);
    }

    #[test]
    fn older_films_keep_the_pictures_and_the_track() {
        check_films(&["avi", "mpg", "wmv", "flv", "ogv"]);
    }

    #[test]
    fn broadcast_films_keep_the_pictures_and_the_track() {
        check_films(&["mxf", "ts", "m2ts"]);
    }

    #[test]
    fn dv_keeps_the_pictures_and_the_track() {
        check_films(&["dv"]);
    }

    #[test]
    fn avif_keeps_the_opacity_of_a_still() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("still.avif");
        let mut bytes = Vec::new();
        let pixels: Vec<_> = (0..=255u8).flat_map(|alpha| [32, 80, 160, alpha]).collect();
        avif(16, 16, &pixels, 90, &mut bytes).unwrap();
        std::fs::write(&path, bytes).unwrap();
        let mask = Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(&path)
            .args(["-map", "0:v:1", "-pix_fmt", "gray", "-f", "rawvideo", "-"])
            .output()
            .unwrap();
        assert_eq!(
            mask.stdout,
            (0..=255u8).collect::<Vec<_>>(),
            "{}",
            String::from_utf8_lossy(&mask.stderr)
        );
    }

    #[test]
    fn a_loop_clears_the_previous_color_even_when_a_palette_repeats() {
        let folder = tempfile::tempdir().unwrap();
        let film = FilmFormat {
            fps: 25.into(),
            size: None,
            alpha: true,
            audio: false,
            live: false,
        };
        let reel = blank(folder.path()).unwrap().keep().unwrap();
        let mut recorder = Recorder::new(film, &Interrupt::default(), reel).unwrap();
        recorder.video = Video::choose("gif", "animated").unwrap();
        for i in 0..6 {
            let mut pixel = [0, 0, 0, 255];
            pixel[i % 3] = 255;
            let mut pixels = pixel.repeat(256);
            if i % 2 == 1 {
                pixels[512..].fill(0);
            }
            recorder
                .expose(Some(Picture {
                    width: 16,
                    height: 16,
                    pixels,
                }))
                .unwrap();
        }
        recorder.finish(None).unwrap();
        let frames = Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(&recorder.place)
            .args([
                "-fps_mode",
                "passthrough",
                "-pix_fmt",
                "rgba",
                "-f",
                "rawvideo",
                "-",
            ])
            .output()
            .unwrap();
        assert_eq!(frames.stdout.len(), 6 * 1024);
        for (i, pixels) in frames.stdout.as_chunks::<1024>().0.iter().enumerate() {
            assert_eq!(pixels[i % 3], 255);
            assert_eq!(pixels[515], if i % 2 == 1 { 0 } else { 255 });
        }
        recorder.discard();
    }

    #[test]
    fn held_pictures_change_on_their_tick_and_end_with_the_sound() {
        let folder = tempfile::tempdir().unwrap();
        for ending in ["mkv", "webm", "ogv"] {
            let video = Video::choose(ending, "").unwrap();
            let film = FilmFormat {
                fps: 60.into(),
                size: None,
                alpha: video.alpha,
                audio: true,
                live: true,
            };
            let reel = blank(folder.path()).unwrap().keep().unwrap();
            let mut recorder = Recorder::new(film, &Interrupt::default(), reel).unwrap();
            recorder.video = video;
            for tick in 0..120 {
                if tick % 30 == 0 {
                    let v = if tick % 60 == 0 { 30 } else { 220 };
                    let picture = Picture {
                        width: 64,
                        height: 64,
                        pixels: [v, v, v, 255].repeat(4096),
                    };
                    recorder
                        .change(Some(if video.alpha {
                            picture
                        } else {
                            filmed(picture)
                        }))
                        .unwrap();
                }
                recorder.hold().unwrap();
                recorder.record(&[[0.2; 2]; 800]).unwrap();
            }
            recorder.finish(None).unwrap();
            let frames = Command::new("ffmpeg")
                .args(["-v", "error", "-i"])
                .arg(&recorder.place)
                .args([
                    "-vf",
                    "scale=1:1",
                    "-r",
                    "60",
                    "-pix_fmt",
                    "gray",
                    "-f",
                    "rawvideo",
                    "-",
                ])
                .output()
                .unwrap();
            assert_eq!(frames.stdout.len(), 120, "{ending}");
            for (n, v) in frames.stdout.iter().enumerate() {
                assert_eq!(*v > 128, n % 60 >= 30, "{ending} frame {n}");
            }
            recorder.discard();
        }
    }

    #[test]
    fn loops_keep_all_the_pictures() {
        check_films(&["gif animated", "apng", "webp animated", "avif animated"]);
    }

    fn check_films(choices: &[&str]) {
        let folder = tempfile::tempdir().unwrap();
        for &choice in choices {
            let (ending, codec) = choice.split_once(' ').unwrap_or((choice, ""));
            let video = Video::choose(ending, codec).unwrap();
            let (width, height) = if ending == "mxf" {
                (1280, 720)
            } else if ending == "dv" {
                (720, 576)
            } else if codec == "av1" {
                (64, 64)
            } else {
                (128, 96)
            };
            let film = FilmFormat {
                fps: 25.into(),
                size: None,
                alpha: video.alpha,
                audio: !video.sound.is_empty(),
                live: false,
            };
            let reel = blank(folder.path()).unwrap().keep().unwrap();
            let mut recorder = Recorder::new(film, &Interrupt::default(), reel).unwrap();
            recorder.video = video;
            for n in 0..5 {
                let pixel = [
                    32 + 40 * n,
                    80,
                    160,
                    if video.alpha && ending != "gif" {
                        128
                    } else {
                        255
                    },
                ];
                let picture = Picture {
                    width,
                    height,
                    pixels: pixel.repeat((width * height) as usize),
                };
                recorder
                    .expose(Some(if video.alpha {
                        picture
                    } else {
                        filmed(picture)
                    }))
                    .unwrap_or_else(|e| panic!("{choice}: {e}"));
                if film.audio {
                    recorder.record(&[[0.2; 2]; 1920]).unwrap();
                }
            }
            recorder
                .finish(None)
                .unwrap_or_else(|e| panic!("{choice}: {e}"));
            let probe = Command::new("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=codec_type,width,height",
                    "-of",
                    "csv=p=0",
                ])
                .arg(&recorder.place)
                .output()
                .unwrap();
            let streams = String::from_utf8_lossy(&probe.stdout);
            assert!(
                streams.contains(&format!("video,{width},{height}")),
                "{choice} {probe:?}"
            );
            assert_eq!(streams.contains("audio"), film.audio, "{choice} {streams}");
            let mut decode = Command::new("ffmpeg");
            decode.args(["-v", "error"]);
            if ending == "webm" {
                decode.args(["-c:v", "libvpx-vp9"]);
            }
            let pixels = decode
                .arg("-i")
                .arg(&recorder.place)
                .args([
                    "-map",
                    if ending == "avif" && streams.matches("video,").count() >= 4 {
                        "0:v:2"
                    } else {
                        "0:v:0"
                    },
                    "-vf",
                    "crop=4:4",
                    "-fps_mode",
                    "passthrough",
                    "-pix_fmt",
                    "rgba",
                    "-f",
                    "rawvideo",
                    "-",
                ])
                .output()
                .unwrap();
            assert_eq!(
                pixels.stdout.len(),
                5 * 64,
                "{choice}: {}",
                String::from_utf8_lossy(&pixels.stderr)
            );
            for (n, frame) in pixels.stdout.as_chunks::<64>().0.iter().enumerate() {
                assert!(
                    frame[0].abs_diff(32 + 40 * n as u8) < 25
                        && frame[1].abs_diff(80) < 18
                        && frame[2].abs_diff(160) < 18,
                    "{choice} {n} {:?}",
                    &frame[..4]
                );
                if video.alpha && !matches!(ending, "gif" | "avif") {
                    assert!(frame[3].abs_diff(128) < 6, "{choice} {:?}", &frame[..4]);
                }
            }
            recorder.discard();
        }
    }

    fn seen(film: &Path) -> Vec<(String, f64)> {
        let told = Command::new("ffprobe")
            .args(["-v", "error", "-show_entries", "stream=codec_name,duration"])
            .args(["-of", "csv=p=0"])
            .arg(film)
            .output()
            .unwrap();
        assert!(told.stderr.is_empty(), "{told:?}");
        let told = String::from_utf8(told.stdout).unwrap();
        let streams = told.lines().map(|line| line.split_once(',').unwrap());
        streams
            .map(|(codec, long)| (codec.to_owned(), long.parse().unwrap()))
            .collect()
    }

    #[test]
    fn an_unfinished_film_ends_the_sound_with_its_last_picture() {
        let folder = tempfile::tempdir().unwrap();
        let film = FilmFormat {
            fps: FrameRate::default(),
            size: None,
            alpha: false,
            audio: true,
            live: false,
        };
        let reel = blank(folder.path()).unwrap().keep().unwrap();
        let mut recorder = Recorder::new(film, &Interrupt::default(), reel).unwrap();
        recorder
            .change(Some(Picture {
                width: 32,
                height: 32,
                pixels: dark((32, 32)),
            }))
            .unwrap();
        for _ in 0..30 {
            recorder.hold().unwrap();
        }
        recorder.record(&[[0.2; 2]; 24_400]).unwrap();
        let file = folder.path().join("take.mp4");
        recorder.rescue(&file).unwrap();
        assert!(!file.exists());
        assert_eq!(
            seen(&folder.path().join("take unfinished.mp4")),
            [("h264".into(), 0.5), ("aac".into(), 0.5)]
        );
    }

    #[test]
    fn a_film_has_its_sound_and_outlives_its_maker() {
        for (heard, killed) in [(true, false), (false, false), (true, true)] {
            let folder = tempfile::tempdir().unwrap();
            let film = FilmFormat {
                fps: FrameRate::default(),
                size: None,
                alpha: false,
                audio: true,
                live: false,
            };
            let stop = Interrupt::default();
            let reel = blank(folder.path()).unwrap().keep().unwrap();
            let made = reel.1.clone();
            let mut recorder = Recorder::new(film, &stop, reel).unwrap();
            #[cfg(unix)]
            if !heard {
                let copy = tempfile::tempdir().unwrap();
                fs::copy(&made, copy.path().join(made.file_name().unwrap())).unwrap();
                fs::remove_dir_all(folder.path()).unwrap();
                fs::rename(copy.path(), folder.path()).unwrap();
            }
            for tick in 0..601 {
                let level = |i| (TAU * i as f32 / 100.).sin() * f32::from(u8::from(heard));
                let count = [0, 40, 1][usize::from(tick >= 39) + usize::from(tick > 39)];
                let sound: Vec<_> = (0..800 * count).map(|i| [level(i); 2]).collect();
                recorder.record(&sound).unwrap();
                let taken = (tick >= 30).then(|| Picture {
                    width: 16,
                    height: 16,
                    pixels: vec![tick as u8; 384],
                });
                recorder.expose(taken).unwrap();
            }
            let file = folder.path().join("a.mp4");
            if killed {
                until(|| fs::metadata(&made).is_ok_and(|made| made.len() > 200_000));
                recorder.camera.as_mut().unwrap().0.child.kill().unwrap();
                recorder.rescue(&file).unwrap();
            } else {
                let made = recorder.develop(&file, &Taken::Refuse, None).unwrap();
                assert_eq!(made, (file.clone(), None));
                assert_eq!(recorder.heard, 480_800);
                let frames = Command::new("ffmpeg")
                    .args(["-v", "error", "-i"])
                    .arg(&file)
                    .args(
                        "-frames:v 31 -fps_mode passthrough -pix_fmt gray -f rawvideo -"
                            .split_whitespace(),
                    )
                    .output()
                    .unwrap();
                let mut light = frames.stdout.as_chunks::<256>().0.iter();
                assert_eq!(light.position(|frame| frame[0] > 8), Some(30));
            }
            #[cfg(unix)]
            if !heard {
                assert_eq!(fs::metadata(made).unwrap().len(), 0);
            }
            let streams = if killed {
                assert!(!file.exists());
                seen(&folder.path().join("a unfinished.mp4"))
            } else {
                seen(&file)
            };
            let codecs: Vec<_> = streams.iter().map(|(codec, _)| &**codec).collect();
            let expected: &[_] = if heard { &["h264", "aac"] } else { &["h264"] };
            assert_eq!(codecs, expected);
            let whole = if killed { 5.0..10.1 } else { 10.016..10.1 };
            for (codec, long) in streams {
                assert!(whole.contains(&long), "{codec} lasts {long}");
            }
        }
    }
}
