use crate::editor::{self, blank, plain};
use exr::{
    image::{Encoding, SpecificChannels, write::WritableImage as _},
    math::Vec2,
    prelude::f16,
};
use gemma::{Interrupt, Picture, project, sound::Sample};
use image::{
    ExtendedColorType, ImageEncoder as _, ImageError,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
use std::{
    error::Error,
    fs::File,
    io::{self, BufWriter, Read as _, Seek as _, Write as _},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};
use tempfile::{NamedTempFile, TempPath};

pub type Failure = Box<dyn Error>;

const LARGEST: u32 = 16384;

pub fn folder(file: &Path) -> Result<&Path, Failure> {
    let folder = file.parent();
    let folder = folder.filter(|folder| *folder != Path::new(""));
    let folder = folder.unwrap_or(Path::new("."));
    if folder.is_dir() {
        Ok(folder)
    } else {
        Err(project::no_folder(folder).into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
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
    let mut file = blank(path.parent().unwrap_or(path))?;
    let mut paper = BufWriter::new(&mut file);
    let Picture {
        width,
        height,
        pixels,
    } = picture;
    let (small, best) = (CompressionType::Default, FilterType::Adaptive);
    PngEncoder::new_with_quality(&mut paper, small, best)
        .write_image(pixels, *width, *height, ExtendedColorType::Rgba8)
        .map_err(|error| match error {
            ImageError::IoError(error) => plain(error),
            error => io::Error::other(error),
        })?;
    paper.flush().map_err(plain)?;
    drop(paper);
    put(file.into_temp_path(), path, taken)
}

pub fn keep(picture: &Picture, path: &Path, taken: Taken) -> io::Result<PathBuf> {
    let mut file = blank(path.parent().unwrap_or(path))?;
    let size = (picture.width as usize, picture.height as usize);
    let pixels = picture.pixels.as_chunks::<8>().0;
    let channels = SpecificChannels::rgba(|at: Vec2<usize>| {
        let pixel = pixels[at.1 * size.0 + at.0].as_chunks::<2>().0;
        let [red, green, blue, alpha] = [0, 1, 2, 3].map(|i| f16::from_le_bytes(pixel[i]).to_f32());
        let light = [red, green, blue].map(|light| f16::from_f32(light * alpha));
        (light[0], light[1], light[2], f16::from_f32(alpha))
    });
    exr::image::Image::from_encoded_channels(size, Encoding::SMALL_LOSSLESS, channels)
        .write()
        .to_buffered(BufWriter::new(&mut file))
        .map_err(|error| match error {
            exr::error::Error::Io(error) => plain(error),
            error => io::Error::other(error),
        })?;
    put(file.into_temp_path(), path, taken)
}

pub fn put(mut made: TempPath, path: &Path, taken: Taken) -> io::Result<PathBuf> {
    if taken == Taken::Replace {
        let kept = made.persist(path);
        return kept
            .map(|()| path.to_owned())
            .map_err(|failure| plain(failure.error));
    }
    let mut number = 1;
    loop {
        let place = numbered(path, number);
        let Err(failure) = made.persist_noclobber(&place) else {
            return Ok(place);
        };
        if taken == Taken::Refuse || failure.error.kind() != io::ErrorKind::AlreadyExists {
            return Err(plain(failure.error));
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

fn leader((width, height): (u32, u32), fps: u32) -> Vec<u8> {
    let whole = |id: &[u8], value: u32| element(id, &value.to_be_bytes());
    let tick = (1_000_000_000 + fps / 2) / fps;
    let look = [
        whole(b"\xb0", width),
        whole(b"\xba", height),
        element(b"\x2e\xb5\x24", b"RGB\0"),
    ];
    let track = [
        whole(b"\xd7", 1),
        whole(b"\x73\xc5", 1),
        whole(b"\x83", 1),
        element(b"\x86", b"V_UNCOMPRESSED"),
        element(b"\xe0", &look.concat()),
    ];
    [
        element(b"\x1a\x45\xdf\xa3", &element(b"\x42\x82", b"matroska")),
        b"\x18\x53\x80\x67\x01\xff\xff\xff\xff\xff\xff\xff".to_vec(),
        element(b"\x15\x49\xa9\x66", &whole(b"\x2a\xd7\xb1", tick)),
        element(b"\x16\x54\xae\x6b", &element(b"\xae", &track.concat())),
    ]
    .concat()
}

fn frame(at: u32, size: usize) -> Vec<u8> {
    let at = element(b"\xe7", &at.to_be_bytes());
    let block = [
        &b"\xa3"[..],
        &(1 << 56 | (size as u64 + 4)).to_be_bytes(),
        b"\x81\0\0\x80",
    ];
    let block = block.concat();
    let all = 1 << 56 | (at.len() + block.len() + size) as u64;
    [&b"\x1f\x43\xb6\x75"[..], &all.to_be_bytes(), &at, &block].concat()
}

#[derive(Clone, Copy)]
pub struct Film {
    pub fps: u32,
    pub size: Option<(u32, u32)>,
    pub rate: u32,
    pub effort: &'static str,
}

pub struct Reel {
    pub film: Film,
    stop: Interrupt,
    camera: Option<(Maker, (u32, u32))>,
    ticks: u32,
    fed: u32,
    fresh: bool,
    last: Vec<u8>,
    sound: Option<Maker>,
    ahead: usize,
    silent: bool,
    folder: PathBuf,
}

impl Reel {
    pub fn new(film: Film, stop: &Interrupt, folder: &Path, start: Duration) -> Self {
        Self {
            film,
            stop: stop.clone(),
            camera: None,
            ticks: 0,
            fed: 0,
            fresh: false,
            last: Vec::new(),
            sound: None,
            ahead: (start.as_secs_f64() * f64::from(film.rate)) as usize,
            silent: true,
            folder: folder.to_owned(),
        }
    }

    fn roll(&self, taken: (u32, u32)) -> Result<Maker, Failure> {
        let (width, height) = self.film.size.unwrap_or((taken.0 & !1, taken.1 & !1));
        check(width, height)?;
        if width % 2 != 0 || height % 2 != 0 {
            return Err("A film needs an even width and height.".into());
        }
        let fit = match self.film.size {
            Some(_) => format!("scale={width}:{height}"),
            None => format!("crop={width}:{height}:0:0,scale={width}:{height}"),
        };
        let look = format!("{fit}:out_color_matrix=bt709:out_range=tv,format=yuv420p");
        let codec = format!(
            "-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
            -fps_mode vfr -enc_time_base 1:{} -c:v libx264 -preset {} -crf 14 -movflags +faststart",
            self.film.fps, self.film.effort
        );
        let mut maker = Maker::start(
            Command::new("ffmpeg")
                .args(["-v", "error"])
                .args(["-f", "matroska", "-i", "-"])
                .args(["-vf", &look])
                .args(codec.split_whitespace())
                .arg(self.folder.join("picture.mp4")),
            &self.stop,
        )?;
        maker.feed(&leader(taken, self.film.fps))?;
        Ok(maker)
    }

    fn show(&mut self, at: u32) -> Result<(), Failure> {
        let Some((camera, _)) = &mut self.camera else {
            return Ok(());
        };
        camera.feed(&frame(at, self.last.len()))?;
        camera.feed(&self.last)?;
        (self.fed, self.fresh) = (at + 1, false);
        Ok(())
    }

    pub fn change(&mut self, taken: Option<Picture>, at: f64) -> Result<(), Failure> {
        let size = taken.as_ref().map(|taken| (taken.width, taken.height));
        let Some((width, height)) = self.size().or(size) else {
            return Ok(());
        };
        let dark = || vec![0; 4 * width as usize * height as usize];
        if self.camera.is_none() {
            self.camera = Some((self.roll((width, height))?, (width, height)));
            if self.ticks > 0 {
                self.last = dark();
                self.show(0)?;
            }
        }
        self.fresh = true;
        let Some(mut taken) = taken else {
            self.last = dark();
            return Ok(());
        };
        if (taken.width, taken.height) != (width, height) {
            return Err(format!("The picture changes its size at {at:.2} s.").into());
        }
        for pixel in taken.pixels.as_chunks_mut::<4>().0 {
            if pixel[3] == u8::MAX {
                continue;
            }
            let alpha = u16::from(pixel[3]);
            for light in &mut pixel[..3] {
                *light = ((u16::from(*light) * alpha + 127) / 255) as u8;
            }
        }
        self.last = taken.pixels;
        Ok(())
    }

    pub fn hold(&mut self) -> Result<(), Failure> {
        if self.fresh {
            self.show(self.ticks)?;
        }
        self.ticks += 1;
        Ok(())
    }

    pub fn expose(&mut self, taken: Option<Picture>, at: f64) -> Result<(), Failure> {
        self.change(taken, at)?;
        self.hold()
    }

    pub fn size(&self) -> Option<(u32, u32)> {
        self.camera.as_ref().map(|(_, size)| *size)
    }

    pub fn record(&mut self, sound: &[Sample]) -> Result<(), Failure> {
        let skip = self.ahead.min(sound.len());
        self.ahead -= skip;
        let sound = sound[skip..].as_flattened();
        if sound.is_empty() {
            return Ok(());
        }
        self.silent &= sound.iter().all(|value| *value == 0.);
        let bytes = sound
            .iter()
            .flat_map(|value| value.clamp(-1., 1.).to_le_bytes());
        let ear = match &mut self.sound {
            Some(ear) => ear,
            none => {
                let from = format!("-v error -f f32le -ac 2 -ar {} -i -", self.film.rate);
                none.insert(Maker::start(
                    Command::new("ffmpeg")
                        .args(from.split(' '))
                        .args(["-c:a", "aac", "-b:a", "320k"])
                        .arg(self.folder.join("sound.m4a")),
                    &self.stop,
                )?)
            }
        };
        ear.feed(&bytes.collect::<Vec<_>>())
    }

    pub fn develop(mut self, file: &Path, taken: Taken) -> Result<(PathBuf, bool), Failure> {
        if self.fed < self.ticks {
            self.show(self.ticks - 1)?;
        }
        let camera = self.camera.take();
        let (camera, _) = camera.ok_or("The card gives no picture in this time.")?;
        camera.finish()?;
        let [picture, sound, both] =
            ["picture.mp4", "sound.m4a", "both.mp4"].map(|name| self.folder.join(name));
        let ear = self.sound.take().filter(|_| !self.silent);
        let Some(ear) = ear else {
            return Ok((put(TempPath::try_from_path(picture)?, file, taken)?, false));
        };
        ear.finish()?;
        let maker = Maker::start(
            Command::new("ffmpeg")
                .args(["-v", "error", "-i"])
                .arg(picture)
                .arg("-i")
                .arg(sound)
                .args(["-c", "copy", "-movflags", "+faststart"])
                .arg(&both),
            &self.stop,
        )?;
        maker.finish()?;
        Ok((put(TempPath::try_from_path(both)?, file, taken)?, true))
    }
}

pub struct Wave {
    paper: BufWriter<NamedTempFile>,
    size: u64,
}

impl Wave {
    pub fn new(folder: &Path) -> io::Result<Self> {
        let mut paper = BufWriter::new(blank(folder)?);
        paper.write_all(&[0; 44])?;
        Ok(Self { paper, size: 0 })
    }

    pub fn write(&mut self, sound: &[Sample]) -> io::Result<()> {
        for value in sound.as_flattened() {
            let level = (f64::from(value.clamp(-1., 1.)) * 8_388_607.).round() as i32;
            self.paper.write_all(&level.to_le_bytes()[..3])?;
        }
        self.size += 3 * sound.as_flattened().len() as u64;
        Ok(())
    }

    pub fn finish(mut self, rate: u32, file: &Path, taken: Taken) -> io::Result<PathBuf> {
        if self.size % 2 == 1 {
            self.paper.write_all(&[0])?;
        }
        let long = |size: u64| u32::try_from(size).unwrap_or(u32::MAX).to_le_bytes();
        let mut head = [0; 44];
        for (at, part) in [
            (0, &b"RIFF"[..]),
            (4, &long(self.size + self.size % 2 + 36)),
            (8, b"WAVEfmt \x10\0\0\0\x01\0\x02\0"),
            (24, &rate.to_le_bytes()),
            (28, &(6 * rate).to_le_bytes()),
            (32, b"\x06\0\x18\0data"),
            (40, &long(self.size)),
        ] {
            head[at..at + part.len()].copy_from_slice(part);
        }
        self.paper.rewind()?;
        self.paper.write_all(&head)?;
        let paper = self
            .paper
            .into_inner()
            .map_err(|error| error.into_error())?;
        put(paper.into_temp_path(), file, taken)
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
        Ok(Self {
            stop: stop.clone(),
            child,
            said,
        })
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Result<(), Failure> {
        let pipe = self.child.stdin.as_mut();
        let fed = pipe.is_some_and(|pipe| pipe.write_all(bytes).is_ok());
        if fed { Ok(()) } else { Err(self.trouble()) }
    }

    pub fn finish(mut self) -> Result<(), Failure> {
        drop(self.child.stdin.take());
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
    }
}
