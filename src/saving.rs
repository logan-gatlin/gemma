use crate::editor::{self, blank, plain};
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

fn raw(format: &str, (width, height): (u32, u32), fps: u32) -> [String; 10] {
    let (size, fps) = (format!("{width}x{height}"), fps.to_string());
    let args = [
        "-f", "rawvideo", "-pix_fmt", format, "-s", &size, "-r", &fps, "-i", "-",
    ];
    args.map(str::to_owned)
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
    late: u32,
    last: Vec<u8>,
    sound: BufWriter<File>,
    ahead: usize,
    silent: bool,
    folder: PathBuf,
}

impl Reel {
    pub fn new(
        film: Film,
        stop: &Interrupt,
        folder: &Path,
        start: Duration,
    ) -> Result<Self, Failure> {
        Ok(Self {
            film,
            stop: stop.clone(),
            camera: None,
            late: 0,
            last: Vec::new(),
            sound: BufWriter::new(File::create(folder.join("sound"))?),
            ahead: (start.as_secs_f64() * f64::from(film.rate)) as usize,
            silent: true,
            folder: folder.to_owned(),
        })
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
            -c:v libx264 -preset {} -crf 14 -movflags +faststart",
            self.film.effort
        );
        Maker::start(
            Command::new("ffmpeg")
                .args(["-v", "error"])
                .args(raw("rgb0", taken, self.film.fps))
                .args(["-vf", &look])
                .args(codec.split_whitespace())
                .arg(self.folder.join("picture.mp4")),
            &self.stop,
        )
    }

    pub fn change(&mut self, taken: Option<Picture>, at: f64) -> Result<(), Failure> {
        let size = taken.as_ref().map(|taken| (taken.width, taken.height));
        if self.camera.is_none() {
            let Some(size) = size else { return Ok(()) };
            self.camera = Some((self.roll(size)?, size));
        }
        let Some((camera, size)) = &mut self.camera else {
            return Ok(());
        };
        let (width, height) = *size;
        let dark = || vec![0; 4 * width as usize * height as usize];
        for _ in 0..std::mem::take(&mut self.late) {
            camera.feed(&dark())?;
        }
        let Some(mut taken) = taken else {
            self.last = dark();
            return Ok(());
        };
        if (taken.width, taken.height) != *size {
            return Err(format!("The picture changes its size at {at:.2} s.").into());
        }
        for pixel in taken.pixels.as_chunks_mut::<4>().0 {
            let alpha = u16::from(pixel[3]);
            for light in &mut pixel[..3] {
                *light = ((u16::from(*light) * alpha + 127) / 255) as u8;
            }
        }
        self.last = taken.pixels;
        Ok(())
    }

    pub fn hold(&mut self) -> Result<(), Failure> {
        let Some((camera, _)) = &mut self.camera else {
            self.late += 1;
            return Ok(());
        };
        camera.feed(&self.last)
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
        for value in sound[skip..].as_flattened() {
            self.silent &= *value == 0.;
            self.sound.write_all(&value.clamp(-1., 1.).to_le_bytes())?;
        }
        Ok(())
    }

    pub fn develop(mut self, file: &Path, taken: Taken) -> Result<(PathBuf, bool), Failure> {
        let camera = self.camera.take();
        let (camera, _) = camera.ok_or("The card gives no picture in this time.")?;
        camera.finish()?;
        self.sound.flush()?;
        let [picture, sound, both] =
            ["picture.mp4", "sound", "both.mp4"].map(|name| self.folder.join(name));
        if self.silent {
            return Ok((put(TempPath::try_from_path(picture)?, file, taken)?, false));
        }
        let from = format!("-f f32le -ac 2 -ar {} -i", self.film.rate);
        let to = "-c:v copy -c:a aac -b:a 320k -movflags +faststart";
        let maker = Maker::start(
            Command::new("ffmpeg")
                .args(["-v", "error", "-i"])
                .arg(picture)
                .args(from.split(' '))
                .arg(sound)
                .args(to.split(' '))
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

struct Maker {
    stop: Interrupt,
    child: Child,
    said: File,
}

impl Maker {
    fn start(command: &mut Command, stop: &Interrupt) -> Result<Self, Failure> {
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

    fn feed(&mut self, bytes: &[u8]) -> Result<(), Failure> {
        let pipe = self.child.stdin.as_mut();
        let fed = pipe.is_some_and(|pipe| pipe.write_all(bytes).is_ok());
        if fed { Ok(()) } else { Err(self.trouble()) }
    }

    fn finish(mut self) -> Result<(), Failure> {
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
