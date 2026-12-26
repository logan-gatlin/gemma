use crate::{
    editor::{self, blank, plain},
    naming::flaw,
};
use exr::{
    image::{Encoding, SpecificChannels, write::WritableImage as _},
    math::Vec2,
    prelude::f16,
};
use gemma::{Interrupt, Picture, project, sound::Sample};
use gemma_shared::{Wary, calm, lean_on, stir, system};
use image::{
    ExtendedColorType, ImageEncoder as _,
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
};
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs::{self, File},
    io::{self, BufWriter, Cursor, Read as _, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};
use tempfile::{PathPersistError, TempPath};

pub type Failure = Box<dyn Error>;

const LARGEST: u32 = 32768;
const HEAVIEST: usize = (1 << 28) - 4;
const SAMPLE: usize = size_of::<Sample>();
const SPARE: u64 = 16;
const LATE: usize = 2;
const FINE: u8 = 95;
const GULP: u64 = 1 << 22;
const REEL: &str = ".gemma-film.mp4";
const TONE: &str = ".gemma-sound.wav";
pub const PAGE: &str = ".gemma-text";
const HEAD: usize = 44;
const RATE: usize = 24;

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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Taken {
    Replace,
    Refuse,
    Next,
}

impl Taken {
    pub fn replaced(replace: bool) -> Self {
        if replace { Self::Replace } else { Self::Refuse }
    }
}

pub fn develop(picture: &Picture, path: &Path, taken: Taken) -> io::Result<PathBuf> {
    let mut paper = vec![];
    let Picture {
        width,
        height,
        pixels,
    } = picture;
    let ending = path.extension().unwrap_or_default();
    let made = calm(|| {
        if ending.eq_ignore_ascii_case("jpg") {
            let mut pixels = pixels.clone();
            darken(&mut pixels);
            let colors = pixels.as_chunks::<4>().0.iter();
            let colors: Vec<_> = colors.flat_map(|&[r, g, b, _]| [r, g, b]).collect();
            JpegEncoder::new_with_quality(&mut paper, FINE).write_image(
                &colors,
                *width,
                *height,
                ExtendedColorType::Rgb8,
            )
        } else {
            let (small, best) = (CompressionType::Default, FilterType::Adaptive);
            PngEncoder::new_with_quality(&mut paper, small, best).write_image(
                pixels,
                *width,
                *height,
                ExtendedColorType::Rgba8,
            )
        }
    });
    made.map_err(io::Error::other)?;
    print(&paper, path, taken)
}

fn print(paper: &[u8], path: &Path, taken: Taken) -> io::Result<PathBuf> {
    let mut file = blank(path.parent().unwrap_or(path))?;
    Wary(&mut file).write_all(paper).map_err(plain)?;
    Ok(put(file.into_temp_path(), path, taken)?)
}

pub fn keep(picture: &Picture, path: &Path, taken: Taken) -> io::Result<PathBuf> {
    let mut paper = Cursor::new(vec![]);
    let size = (picture.width as usize, picture.height as usize);
    let pixels = picture.pixels.as_chunks::<8>().0;
    let channels = SpecificChannels::rgba(|at: Vec2<usize>| {
        let pixel = pixels[at.1 * size.0 + at.0].as_chunks::<2>().0;
        let [red, green, blue, alpha] = [0, 1, 2, 3].map(|i| f16::from_le_bytes(pixel[i]).to_f32());
        let light = [red, green, blue].map(|light| f16::from_f32(light * alpha));
        (light[0], light[1], light[2], f16::from_f32(alpha))
    });
    let image = exr::image::Image::from_encoded_channels(size, Encoding::SMALL_LOSSLESS, channels);
    calm(|| image.write().to_buffered(&mut paper)).map_err(io::Error::other)?;
    print(paper.get_ref(), path, taken)
}

pub fn put(made: TempPath, path: &Path, taken: Taken) -> Result<PathBuf, PathPersistError> {
    let far = match lay(made, path, taken) {
        Err(failure) if failure.error.kind() == io::ErrorKind::CrossesDevices => failure.path,
        done => return done,
    };
    let near = blank(path.parent().unwrap_or(path)).and_then(|mut near| {
        let far = File::open(&far)?;
        while io::copy(&mut (&far).take(GULP), &mut near).map_err(plain)? > 0 {
            near.as_file().sync_data().map_err(plain)?;
            stir();
        }
        Ok(near)
    });
    near.and_then(|near| Ok(lay(near.into_temp_path(), path, taken)?))
        .map_err(|error| PathPersistError { error, path: far })
}

fn place(made: PathBuf, path: &Path, taken: Taken) -> io::Result<PathBuf> {
    put(TempPath::try_from_path(made)?, path, taken).map_err(|failure| {
        let _ = failure.path.keep();
        failure.error
    })
}

pub fn lodge(made: TempPath, path: &Path) -> Result<PathBuf, PathPersistError> {
    let mut failure = match put(made, path, Taken::Next) {
        Err(failure) => failure,
        kept => return kept,
    };
    let projects = editor::projects().inspect(|folder| _ = fs::create_dir_all(folder));
    let beside = failure.path.ancestors().nth(2).map(Path::to_owned);
    let name = path.file_name().unwrap_or_default();
    for folder in projects.into_iter().chain(beside) {
        match put(failure.path, &folder.join(name), Taken::Next) {
            Err(again) => failure = again,
            kept => return kept,
        }
    }
    Err(failure)
}

pub fn told(kept: &Path, path: &Path) -> String {
    let name = kept.file_name().unwrap_or_default().display();
    let folder = kept.parent().filter(|_| kept.parent() != path.parent());
    let place = folder.map_or_else(String::new, |folder| {
        if editor::projects().is_some_and(|projects| projects == folder) {
            " in your projects folder".into()
        } else {
            format!(" in {}", folder.display())
        }
    });
    format!("saved as {name}{place}.")
}

pub fn real(file: &Path) -> bool {
    fs::symlink_metadata(file).is_ok_and(|data| data.is_file() && data.len() > 0)
}

pub fn mend(stage: &Path) -> io::Result<Option<PathBuf>> {
    let [film, tone, page] = [REEL, TONE, PAGE].map(|name| stage.join(name));
    if real(&film) {
        return cut(&film).map(|()| Some(film));
    }
    if real(&tone) && Wave::mend(&tone)? {
        return Ok(Some(tone));
    }
    Ok(real(&page).then_some(page))
}

fn lay(mut made: TempPath, path: &Path, taken: Taken) -> Result<PathBuf, PathPersistError> {
    let failed = |failure: PathPersistError| PathPersistError {
        error: plain(failure.error),
        path: failure.path,
    };
    if taken == Taken::Replace {
        let kept = made.persist(path);
        return kept.map(|()| path.to_owned()).map_err(failed);
    }
    let mut number = 1;
    loop {
        let place = numbered(path, number);
        let kept = match made.persist_noclobber(&place) {
            Err(failure) if File::create_new(&place).is_ok() => {
                let kept = failure.path.persist(&place);
                kept.inspect_err(|_| _ = fs::remove_file(&place))
            }
            kept => kept,
        };
        let Err(failure) = kept else {
            return Ok(place);
        };
        if taken == Taken::Refuse || failure.error.kind() != io::ErrorKind::AlreadyExists {
            return Err(failed(failure));
        }
        made = failure.path;
        number += 1;
    }
}

fn numbered(path: &Path, number: u32) -> PathBuf {
    if number == 1 {
        return path.to_owned();
    }
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(format!(" {number}"));
    if let Some(ending) = path.extension() {
        name.push(".");
        name.push(ending);
    }
    path.with_file_name(name)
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

fn leader((width, height): (u32, u32), rate: u32) -> Vec<u8> {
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
    let tone = [
        element(b"\xb5", &(rate as f32).to_be_bytes()),
        whole(b"\x9f", 2),
        whole(b"\x62\x64", 32),
    ];
    let tracks = [
        track(1, b"V_UNCOMPRESSED", element(b"\xe0", &look.concat())),
        track(2, b"A_PCM/FLOAT/IEEE", element(b"\xe1", &tone.concat())),
    ];
    [
        element(b"\x1a\x45\xdf\xa3", &element(b"\x42\x82", b"matroska")),
        b"\x18\x53\x80\x67\x01\xff\xff\xff\xff\xff\xff\xff".to_vec(),
        element(b"\x15\x49\xa9\x66", &whole(b"\x2a\xd7\xb1", 1)),
        element(b"\x16\x54\xae\x6b", &tracks.concat()),
    ]
    .concat()
}

fn block(track: u8, at: u64, pace: u32, size: usize) -> Vec<u8> {
    let at = u128::from(at) * 1_000_000_000 / u128::from(pace);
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

fn cut(film: &Path) -> io::Result<()> {
    let mut film = File::options().read(true).write(true).open(film)?;
    let length = film.metadata()?.len();
    let (mut index, mut pictures, mut end) = (false, false, 0);
    for part in parts(&mut film, 0, length)? {
        let first = &part.kind == b"moov" && !index;
        index |= first;
        pictures |= &part.kind == b"mdat";
        if index && pictures && (first || &part.kind == b"mdat") {
            end = part.to;
        }
    }
    if end == 0 {
        return Err(io::Error::other("This film has no picture."));
    }
    film.set_len(end)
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

fn bind(film: &Path, lasts: f64, silent: bool) -> io::Result<()> {
    let mut film = File::options().read(true).write(true).open(film)?;
    let length = film.metadata()?.len();
    let whole = parts(&mut film, 0, length)?;
    let Some(index) = whole.into_iter().find(|part| &part.kind == b"moov") else {
        return Ok(());
    };
    let Some(head) = within(&mut film, &index, &[b"mvhd"])? else {
        return Ok(());
    };
    let pace = f64::from(u32::from_be_bytes(read(&mut film, head.from + 20)?));
    let lasts = (lasts * pace).ceil() as u32;
    let mut set = vec![];
    for track in parts(&mut film, index.from + 8, index.to)? {
        if &track.kind != b"trak" {
            continue;
        }
        let Some(kind) = within(&mut film, &track, &[b"mdia", b"hdlr"])? else {
            continue;
        };
        match &read(&mut film, kind.from + 16)? {
            b"vide" => {
                let shown = within(&mut film, &track, &[b"tkhd"])?;
                set.extend(shown.map(|part| (part.from + 28, lasts.to_be_bytes())));
                if let Some(part) = within(&mut film, &track, &[b"edts", b"elst"])? {
                    set.push((part.to - 12, lasts.to_be_bytes()));
                }
            }
            b"soun" if silent => set.push((track.from + 4, *b"free")),
            _ => {}
        }
    }
    let known = u32::from_be_bytes(read(&mut film, head.from + 24)?);
    let longest = if silent { lasts } else { lasts.max(known) };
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
    darken(&mut taken.pixels);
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
    pub fps: u32,
    pub size: Option<(u32, u32)>,
    pub rate: u32,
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
    early: File,
    ahead: usize,
    heard: usize,
    silent: bool,
    whole: bool,
    folder: PathBuf,
}

impl Recorder {
    pub fn new(
        film: FilmFormat,
        stop: &Interrupt,
        folder: &Path,
        start: Duration,
    ) -> io::Result<Self> {
        Ok(Self {
            film,
            stop: stop.clone(),
            camera: None,
            ticks: 0,
            fed: 0,
            fresh: false,
            last: Vec::new(),
            early: tempfile::tempfile_in(folder).map_err(plain)?,
            ahead: (start.as_secs_f64() * f64::from(film.rate)) as usize,
            heard: 0,
            silent: true,
            whole: false,
            folder: folder.to_owned(),
        })
    }

    fn reel(&self) -> PathBuf {
        self.folder.join(REEL)
    }

    fn roll(&mut self, taken: (u32, u32)) -> Result<Maker, Failure> {
        let FilmFormat {
            fps, rate, live, ..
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
        let codec = format!(
            "-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
            -fps_mode vfr -enc_time_base:v 1:{fps} -c:v libx264 {effort} -crf 14 \
            -c:a aac -b:a 320k -max_muxing_queue_size 4096 -flush_packets 1 \
            -movflags +hybrid_fragmented+delay_moov -frag_duration 1000000",
        );
        let mut maker = Maker::start(
            Command::new(gemma::program("ffmpeg"))
                .args(["-v", "error", "-f", "matroska", "-i", "-"])
                .args(["-vf", &look])
                .args(codec.split_whitespace())
                .arg(self.reel()),
            &self.stop,
        )?;
        maker.feed(&leader(taken, rate))?;
        self.early.rewind()?;
        let (mut at, mut sound) = (0, Vec::new());
        while (&mut self.early).take(1 << 16).read_to_end(&mut sound)? > 0 {
            maker.feed(&block(2, at, rate, sound.len()))?;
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
        if system::room(&self.folder).is_some_and(|room| room < needed) {
            return Err(editor::FULL.into());
        }
        camera.feed(&block(1, at.into(), self.film.fps, self.last.len()))?;
        camera.feed(&self.last)?;
        (self.fed, self.fresh) = (at + 1, false);
        Ok(())
    }

    pub fn change(&mut self, taken: Option<Picture>, at: f64) -> Result<(), Failure> {
        let size = taken.as_ref().map(|taken| (taken.width, taken.height));
        let Some(own) = self.size().or(size) else {
            return Ok(());
        };
        if self.camera.is_none() {
            self.camera = Some((self.roll(own)?, own));
            if self.ticks > 0 {
                self.last = dark(own);
                self.show(0)?;
            }
        }
        if size.is_some_and(|size| size != own) {
            return Err(format!("The picture changes its size at {at:.2} s.").into());
        }
        self.last = taken.map_or_else(|| dark(own), |taken| taken.pixels);
        self.fresh = true;
        Ok(())
    }

    pub fn hold(&mut self) -> Result<(), Failure> {
        if self.fresh {
            self.show(self.ticks)?;
        }
        self.ticks += 1;
        let rate = self.film.rate as usize;
        let due = (u64::from(self.ticks) * rate as u64 / u64::from(self.film.fps)) as usize;
        while self.camera.is_some() && self.heard + rate / LATE < due {
            let missing = (due - self.heard - rate / LATE).min(rate);
            self.play(&vec![0; missing * SAMPLE])?;
            if !self.film.live {
                self.ahead += missing;
            }
        }
        Ok(())
    }

    pub fn expose(&mut self, taken: Option<Picture>, at: f64) -> Result<(), Failure> {
        self.change(taken, at)?;
        self.hold()
    }

    pub fn size(&self) -> Option<(u32, u32)> {
        self.camera.as_ref().map(|(_, size)| *size)
    }

    pub fn heard(&self) -> usize {
        self.heard
    }

    pub fn tuned(&mut self, rate: u32) -> u32 {
        if self.camera.is_none() && self.heard == 0 {
            self.film.rate = rate;
        }
        self.film.rate
    }

    pub fn record(&mut self, sound: &[Sample]) -> Result<(), Failure> {
        let skip = self.ahead.min(sound.len());
        self.ahead -= skip;
        let sound = sound[skip..].as_flattened();
        self.silent &= sound.iter().all(|value| *value == 0.);
        let bytes = sound
            .iter()
            .flat_map(|value| value.clamp(-1., 1.).to_le_bytes());
        self.play(&bytes.collect::<Vec<_>>())
    }

    fn play(&mut self, sound: &[u8]) -> Result<(), Failure> {
        if sound.is_empty() {
            return Ok(());
        }
        match &mut self.camera {
            Some((camera, _)) => {
                let at = self.heard as u64;
                camera.feed(&block(2, at, self.film.rate, sound.len()))?;
                camera.feed(sound)?;
            }
            None => Wary(&mut self.early).write_all(sound)?,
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

    fn wrap(&mut self) -> Result<(), Failure> {
        let camera = self.camera.take();
        let (camera, _) = camera.ok_or("The node gives no picture in this time.")?;
        camera.finish()?;
        let lasts = f64::from(self.ticks) / f64::from(self.film.fps);
        bind(&self.reel(), lasts, self.silent)?;
        self.whole = true;
        Ok(())
    }

    pub fn develop(&mut self, file: &Path, taken: Taken) -> Result<(PathBuf, bool), Failure> {
        self.linger()?;
        self.wrap()?;
        Ok((place(self.reel(), file, taken)?, !self.silent))
    }

    pub fn close(&mut self) {
        if !self.whole {
            let _ = self.linger();
            let _ = self.wrap();
        }
    }

    pub fn rescue(mut self, file: &Path) -> Option<String> {
        let part = if self.whole { "" } else { " up to there" };
        self.close();
        if !self.whole {
            cut(&self.reel()).ok()?;
        }
        let film = TempPath::try_from_path(self.reel()).ok()?;
        let kept = lodge(film, file).ok()?;
        Some(format!("The film{part} is {}", told(&kept, file)))
    }
}

pub struct Wave {
    paper: BufWriter<Wary<File>>,
    path: PathBuf,
    rate: u32,
    size: u64,
}

impl Wave {
    pub fn new(folder: &Path, rate: u32) -> io::Result<Self> {
        let path = folder.join(TONE);
        let mut paper = BufWriter::new(Wary(File::create(&path)?));
        paper.write_all(&Self::head(rate, 0))?;
        Ok(Self {
            paper,
            path,
            rate,
            size: 0,
        })
    }

    fn head(rate: u32, size: u64) -> [u8; HEAD] {
        let long = |size: u64| u32::try_from(size).unwrap_or(u32::MAX).to_le_bytes();
        let mut head = [0; HEAD];
        for (at, part) in [
            (0, &b"RIFF"[..]),
            (4, &long(size + size % 2 + 36)),
            (8, b"WAVEfmt \x10\0\0\0\x01\0\x02\0"),
            (RATE, &rate.to_le_bytes()),
            (28, &(6 * rate).to_le_bytes()),
            (32, b"\x06\0\x18\0data"),
            (40, &long(size)),
        ] {
            head[at..at + part.len()].copy_from_slice(part);
        }
        head
    }

    fn mend(raw: &Path) -> io::Result<bool> {
        let mut raw = File::options().read(true).write(true).open(raw)?;
        let size = raw.metadata()?.len().saturating_sub(HEAD as u64) / 6 * 6;
        if size == 0 {
            return Ok(false);
        }
        let rate = u32::from_le_bytes(read(&mut raw, RATE as u64)?);
        raw.set_len(HEAD as u64 + size)?;
        raw.rewind()?;
        raw.write_all(&Self::head(rate, size))?;
        Ok(true)
    }

    pub fn write(&mut self, sound: &[Sample]) -> io::Result<()> {
        for value in sound.as_flattened() {
            let level = (f64::from(value.clamp(-1., 1.)) * 8_388_607.).round() as i32;
            self.paper.write_all(&level.to_le_bytes()[..3])?;
        }
        self.size += 3 * sound.as_flattened().len() as u64;
        Ok(())
    }

    pub fn finish(mut self, file: &Path, taken: Taken) -> io::Result<PathBuf> {
        if self.size % 2 == 1 {
            self.paper.write_all(&[0])?;
        }
        self.paper.rewind()?;
        self.paper.write_all(&Self::head(self.rate, self.size))?;
        self.paper.flush()?;
        drop(self.paper);
        place(self.path, file, taken)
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
        let command = command.stdin(Stdio::piped()).stdout(Stdio::null());
        let child = command.stderr(said.try_clone()?).spawn();
        let child = child.map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => "Gemma needs FFmpeg for this. Please install it.".into(),
            _ => format!("FFmpeg does not start: {}", editor::plain(error)),
        })?;
        lean_on(child.id());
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
            return editor::FULL.into();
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
        lean_on(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patience::until;
    use std::{f32::consts::TAU, fs};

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
    fn a_film_has_its_sound_and_outlives_its_maker() {
        for (heard, killed) in [(true, false), (false, false), (true, true)] {
            let folder = tempfile::tempdir().unwrap();
            let film = FilmFormat {
                fps: 60,
                size: None,
                rate: 48_000,
                live: false,
            };
            let (stop, start) = (Interrupt::default(), Duration::ZERO);
            let mut recorder = Recorder::new(film, &stop, folder.path(), start).unwrap();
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
                recorder.expose(taken, 0.).unwrap();
            }
            let file = folder.path().join("a.mp4");
            if killed {
                until(|| fs::metadata(recorder.reel()).is_ok_and(|reel| reel.len() > 200_000));
                recorder.camera.as_mut().unwrap().0.child.kill().unwrap();
                recorder.rescue(&file).unwrap();
            } else {
                let made = recorder.develop(&file, Taken::Refuse).unwrap();
                assert_eq!(made, (file.clone(), heard));
                assert_eq!(recorder.heard, 480_800);
            }
            let streams = seen(&file);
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
