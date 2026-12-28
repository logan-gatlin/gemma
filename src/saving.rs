use crate::{
    editor::{self, blank, plain},
    keeping::{Taken, around, aside, carry, discard, location, put},
    naming::flaw,
};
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
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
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
    let paper = print(picture, path.extension().unwrap_or_default())?;
    let mut file = blank(around(path))?;
    Wary(&mut file).write_all(&paper).map_err(plain)?;
    Ok(file.into_temp_path())
}

pub fn print(picture: &Picture, ending: &OsStr) -> io::Result<Vec<u8>> {
    let mut paper = Cursor::new(vec![]);
    let Picture {
        width,
        height,
        pixels,
    } = picture;
    let made = calm(|| {
        if ending.eq_ignore_ascii_case("exr") {
            return deep(picture, &mut paper);
        }
        if ending.eq_ignore_ascii_case("jpg") {
            let mut pixels = pixels.clone();
            darken(&mut pixels);
            let colors = pixels.as_chunks::<4>().0.iter();
            let colors: Vec<_> = colors.flat_map(|&[r, g, b, _]| [r, g, b]).collect();
            let mut encoder = JpegEncoder::new_with_quality(&mut paper, FINE);
            encoder.set_icc_profile(SRGB.into())?;
            encoder.write_image(&colors, *width, *height, ExtendedColorType::Rgb8)?;
        } else {
            let (small, best) = (CompressionType::Default, FilterType::Adaptive);
            let mut encoder = PngEncoder::new_with_quality(&mut paper, small, best);
            encoder.set_icc_profile(SRGB.into())?;
            encoder.write_image(pixels, *width, *height, ExtendedColorType::Rgba8)?;
        }
        Ok(())
    });
    made.map_err(|error| io::Error::other(error.to_string()))?;
    Ok(paper.into_inner())
}

fn deep(picture: &Picture, paper: &mut Cursor<Vec<u8>>) -> Result<(), Failure> {
    let size = (picture.width as usize, picture.height as usize);
    let pixels = picture.pixels.as_chunks::<8>().0;
    let channels = SpecificChannels::rgba(|at: Vec2<usize>| {
        let pixel = pixels[at.1 * size.0 + at.0].as_chunks::<2>().0;
        let [red, green, blue, alpha] = [0, 1, 2, 3].map(|i| f16::from_le_bytes(pixel[i]));
        (red, green, blue, alpha)
    });
    let image = exr::image::Image::from_encoded_channels(size, Encoding::SMALL_LOSSLESS, channels);
    Ok(image.write().to_buffered(paper)?)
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
        "mp4" => return cut(made, partial),
        "wav" => Wave::mend(made)?,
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

fn leader((width, height): (u32, u32), audio: bool) -> Vec<u8> {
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
        element(b"\x2e\xb5\x24", b"NV12"),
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

fn plays(film: &mut File) -> io::Result<bool> {
    film.rewind()?;
    let decode =
        "-v error -f mov -i fd: -map 0:v:0 -frames:v 1 -vf scale=2:2 -c:v png -f image2pipe pipe:1";
    let picture = gemma::helper("ffmpeg")
        .args(decode.split_whitespace())
        .stdin(film.try_clone()?)
        .output()?;
    Ok(picture.status.success() && !picture.stdout.is_empty())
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
    if end == 0 || partial && !plays(film)? {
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

fn darken(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        if pixel[3] == u8::MAX {
            continue;
        }
        let alpha = u16::from(pixel[3]);
        for light in &mut pixel[..3] {
            *light = ((u16::from(*light) * alpha + 127) / 255) as u8;
        }
    }
}

pub fn filmed(mut taken: Picture) -> Picture {
    const BRIGHT: [f32; 3] = [0.2126, 0.7152, 0.0722];
    static BLACK: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    for pixel in taken.pixels.as_chunks_mut::<4>().0 {
        if pixel[3] == u8::MAX {
            continue;
        }
        let table = BLACK.get_or_init(|| {
            (0..65536)
                .map(|i| {
                    let shown = (i % 256) as f32 / 255.;
                    let linear = if shown <= 0.04045 {
                        shown / 12.92
                    } else {
                        ((shown + 0.055) / 1.055).powf(2.4)
                    } * (i / 256) as f32
                        / 255.;
                    let light = if linear <= 0.0031308 {
                        linear * 12.92
                    } else {
                        1.055 * linear.powf(1. / 2.4) - 0.055
                    };
                    (255. * light).round() as u8
                })
                .collect()
        });
        let row = usize::from(pixel[3]) * 256;
        for channel in &mut pixel[..3] {
            *channel = table[row + usize::from(*channel)];
        }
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
    pub audio: bool,
    pub live: bool,
}

pub struct Recorder {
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
        let FilmFormat {
            fps, audio, live, ..
        } = self.film;
        let (width, height) = self.film.size.unwrap_or(taken);
        check(width, height)?;
        if width % 2 != 0 || height % 2 != 0 {
            return Err("A film needs an even width and height.".into());
        }
        if Paint::Nv12.weigh(taken.0, taken.1) > HEAVIEST {
            return Err(
                "This picture is too large for a film. Save it as pictures instead.".into(),
            );
        }
        let mut look =
            "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709".to_owned();
        if (width, height) != taken {
            look += &format!(",scale={width}:{height}");
        }
        let effort = effort((width, height), live);
        let sound = if audio { "-c:a aac -b:a 320k" } else { "-an" };
        let FrameRate(num, den) = fps;
        let timing = if live {
            "-fps_mode vfr".to_owned()
        } else {
            let (mut a, mut b) = (RATE, num);
            while b != 0 {
                (a, b) = (b, a % b);
            }
            let scale = RATE / a * num;
            format!(
                "-fps_mode cfr -r {num}/{den} -movie_timescale {RATE} -video_track_timescale {scale}"
            )
        };
        let codec = format!(
            "-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
            {timing} -enc_time_base:v {den}:{num} -c:v libx264 {effort} -crf 14 \
            {sound} -max_muxing_queue_size 4096 -flush_packets 1 \
            -movflags +hybrid_fragmented+delay_moov -frag_duration 1000000 -f mp4",
        );
        let mut maker = Maker::start(
            gemma::helper("ffmpeg")
                .args(["-v", "error", "-y", "-f", "matroska", "-i", "-"])
                .args(["-vf", &look])
                .args(codec.split_whitespace())
                .arg("fd:")
                .stdout(self.reel.try_clone()?),
            &self.stop,
        )?;
        watch(self.reel.try_clone()?);
        maker.feed(&leader(taken, audio))?;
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
        let Some(own) = self.camera.as_ref().map(|(_, size)| *size).or(size) else {
            return Ok(());
        };
        if self.camera.is_none() {
            self.camera = Some((self.roll(own)?, own));
            if self.ticks > 0 {
                self.last = dark(own);
                let count = if self.film.live { 1 } else { self.ticks };
                for at in 0..count {
                    self.show(at)?;
                }
            }
        }
        self.last = match taken {
            None => dark(own),
            Some(taken) if size == Some(own) => taken.pixels,
            Some(taken) => fitted(taken, own)?,
        };
        self.fresh = true;
        Ok(())
    }

    pub fn hold(&mut self) -> Result<(), Failure> {
        if self.fresh
            || !self.film.live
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
        bind(&mut self.reel, lasts, self.silent, self.film.live)?;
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
            carry(&self.reel, &self.place, file, taken, || Ok(())).map_err(plain)?;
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
            Ok(Recovery::Ready) => carry(&self.reel, place, &goal, &Taken::Next, || Ok(()))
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

pub struct Wave(BufWriter<Wary<File>>);

impl Wave {
    pub fn new(file: File, rate: u32) -> io::Result<Self> {
        let mut paper = BufWriter::new(Wary(file));
        paper.write_all(&Self::head(rate, 0))?;
        Ok(Self(paper))
    }

    fn head(rate: u32, size: u64) -> [u8; HEAD] {
        let long = |size: u64| u32::try_from(size).unwrap_or(u32::MAX).to_le_bytes();
        let mut head = [0; HEAD];
        for (at, part) in [
            (0, &b"RIFF"[..]),
            (4, &long(size + 36)),
            (8, b"WAVEfmt \x10\0\0\0\x01\0\x02\0"),
            (RATE_AT, &rate.to_le_bytes()),
            (28, &(6 * rate).to_le_bytes()),
            (32, b"\x06\0\x18\0data"),
            (40, &long(size)),
        ] {
            head[at..at + part.len()].copy_from_slice(part);
        }
        head
    }

    fn mend(sound: &mut File) -> io::Result<bool> {
        let size = sound.metadata()?.len().saturating_sub(HEAD as u64) / 6 * 6;
        if size > 0 {
            let rate = u32::from_le_bytes(read(sound, RATE_AT as u64)?);
            sound.set_len(HEAD as u64 + size)?;
            sound.rewind()?;
            sound.write_all(&Self::head(rate, size))?;
        }
        Ok(size > 0)
    }

    pub fn write(&mut self, sound: &[Sample]) -> io::Result<()> {
        for value in sound.as_flattened() {
            let level = (f64::from(limited(*value)) * 8_388_607.).round() as i32;
            self.0.write_all(&level.to_le_bytes()[..3])?;
        }
        Ok(())
    }

    pub fn finish(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

pub struct Maker {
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
        })
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Result<(), Failure> {
        let pipe = self.child.stdin.as_mut();
        let fed = pipe.is_some_and(|pipe| Wary(pipe).write_all(bytes).is_ok());
        if fed { Ok(()) } else { Err(self.trouble()) }
    }

    pub fn finish(mut self) -> Result<(), Failure> {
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
        let last = said.trim().lines().last().unwrap_or_default();
        let last = last.rsplit_once("] ").map_or(last, |(_, last)| last);
        format!("FFmpeg could not write the file. {last}")
            .trim()
            .into()
    }
}

impl Drop for Maker {
    fn drop(&mut self) {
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

    #[test]
    fn a_saved_picture_names_its_colors() {
        let picture = Picture {
            width: 1,
            height: 1,
            pixels: vec![255, 128, 0, 255],
        };
        for ending in ["png", "jpg"] {
            let paper = print(&picture, ending.as_ref()).unwrap();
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
