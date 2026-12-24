use crate::editor;
use gemma::{
    MediaBuffer, Project,
    sound::{FILM, Sample},
};
use serde_json::Value;
use std::{
    error::Error,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use tempfile::TempDir;

type Failure = Box<dyn Error>;

const USAGE: &str = "just export WORKSPACE NODE PORT FILE.png|FILE.mp4 [--start N] [--frames N] [--fps N] [--size WxH] [--set NODE.KEY=JSON] [--force]";

pub fn command() -> Option<i32> {
    let mut args = std::env::args().skip(1);
    if args.next()? != "export" {
        return None;
    }
    Some(match run(args) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("gemma export: {error}");
            1
        }
    })
}

fn run(mut args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let [Some(path), Some(node), Some(port), Some(file)] = std::array::from_fn(|_| args.next())
    else {
        return Err(USAGE.into());
    };
    let mut job = Export {
        path: Path::new(&path),
        node: &node,
        port: &port,
        file: &file,
        settings: vec![],
        fps: 60,
        size: None,
        overwrite: false,
    };
    let (mut start, mut count) = (0_u32, 1_u32);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(USAGE);
        match arg.as_str() {
            "--start" => start = value()?.parse()?,
            "--frames" => count = value()?.parse()?,
            "--fps" => job.fps = value()?.parse()?,
            "--force" => job.overwrite = true,
            "--size" => {
                let size = value()?;
                let (w, h) = size.split_once('x').ok_or(USAGE)?;
                job.size = Some((w.parse()?, h.parse()?));
            }
            "--set" => {
                let setting = value()?;
                let (key, json) = setting.split_once('=').ok_or(USAGE)?;
                let (id, name) = key.rsplit_once('.').ok_or(USAGE)?;
                let json = serde_json::from_str(json)?;
                job.settings.push((id.to_owned(), name.to_owned(), json));
            }
            _ => return Err(USAGE.into()),
        }
    }
    job.write(start..start.checked_add(count).ok_or("Frame range too large")?)
}

struct Export<'a> {
    path: &'a Path,
    node: &'a str,
    port: &'a str,
    file: &'a str,
    settings: Vec<(String, String, Value)>,
    fps: u32,
    size: Option<(u32, u32)>,
    overwrite: bool,
}

impl<'a> Export<'a> {
    fn write(self, frames: std::ops::Range<u32>) -> Result<(), Failure> {
        let film = self.file.ends_with(".mp4");
        if !film && !self.file.ends_with(".png") {
            return Err("Expected a PNG or MP4 output path".into());
        }
        if !(1..=1000).contains(&self.fps) {
            return Err("FPS must be between 1 and 1000".into());
        }
        let path = if self.path.is_dir() {
            self.path.join("workspace.json")
        } else {
            self.path.to_owned()
        }
        .canonicalize()?;
        let project = Project::open(path.parent().ok_or("Missing project folder")?)?;
        let mut graph = editor::graph(&path)?;
        for (id, key, value) in self.settings {
            let node = graph
                .nodes
                .iter_mut()
                .find(|node| node.id == id)
                .ok_or_else(|| format!("No node named {id}"))?;
            node.config.insert(key, value);
        }
        let mut engine = project.engine(&graph)?;
        let mut plan = engine.compile(&graph)?;
        if frames.is_empty() {
            return Err("Expected at least one frame".into());
        }
        let target = Path::new(self.file);
        if film && !self.overwrite && target.exists() {
            return Err(format!("{} exists already. Use --force", self.file).into());
        }
        let time = |frame: u32| {
            Duration::from_nanos(u64::from(frame) * 1_000_000_000 / u64::from(self.fps) + 1000)
        };
        let mut reel = film
            .then(|| Reel::new(target, time(frames.start)))
            .transpose()?;
        let end = time(frames.end);
        let mut frames = frames.peekable();
        let mut encoder = None;
        let mut dimensions = None;
        let write = if self.overwrite { "-y" } else { "-n" };
        let result = (|| -> Result<(), Failure> {
            while let Some(frame) = frames.next() {
                if !film && frames.peek().is_some() && !self.file.contains("%04d") {
                    return Err("For a sequence, include %04d in the PNG name".into());
                }
                let values = plan.run_at(time(frame))?;
                let picture = values
                    .get(self.node)
                    .and_then(|row| row.get(self.port))
                    .ok_or_else(|| format!("Unknown output {}.{}", self.node, self.port))?;
                let size = &picture["texture"];
                if !size.is_object() {
                    let (node, port) = (self.node, self.port);
                    return Err(
                        format!("Expected a picture at frame {frame} on {node}.{port}").into(),
                    );
                }
                let [w, h] = ["width", "height"].map(|k| size[k].as_u64().unwrap_or(0) as u32);
                if film && dimensions.replace((w, h)).is_some_and(|old| old != (w, h)) {
                    return Err(format!("Picture dimensions changed at frame {frame}").into());
                }
                let (width, height) = self.size.unwrap_or((w, h));
                if !(1..=16384).contains(&width)
                    || !(1..=16384).contains(&height)
                    || film && (width % 2 != 0 || height % 2 != 0)
                {
                    return Err("Use dimensions from 1 to 16384, both even for MP4".into());
                }
                let MediaBuffer::Bytes(pixels) = plan.read_buffer(self.node, self.port, None)?
                else {
                    return Err("Expected a picture".into());
                };
                let input = format!(
                    "-v error {write} -f rawvideo -pix_fmt rgba -s {w}x{h} -r {} -i -",
                    self.fps
                );
                if let Some(reel) = &mut reel {
                    if encoder.is_none() {
                        let codec = format!(
                            "-vf scale={width}:{height}:out_color_matrix=bt709:out_range=tv,format=yuv420p \
                            -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
                            -c:v libx264 -preset medium -crf 14 -movflags +faststart"
                        );
                        encoder = Some(ffmpeg(&input, &codec, &reel.picture())?);
                    }
                    reel.record(&plan.sound())?;
                    let pipe = encoder.as_mut().and_then(|child| child.stdin.as_mut());
                    pipe.ok_or("ffmpeg takes no pictures")?.write_all(&pixels)?;
                } else {
                    let file = self.file.replace("%04d", &format!("{frame:04}"));
                    let flags = format!("-vf scale={width}:{height} -frames:v 1 -update 1");
                    let mut child = ffmpeg(&input, &flags, Path::new(&file))?;
                    let status = child
                        .stdin
                        .take()
                        .ok_or("ffmpeg takes no pictures")?
                        .write_all(&pixels);
                    finish(child)?;
                    status?;
                }
            }
            Ok(())
        })();
        if let Some(mut child) = encoder {
            drop(child.stdin.take());
            let closed = finish(child);
            result?;
            closed?;
        } else {
            result?;
        }
        if let Some(mut reel) = reel {
            reel.record(&plan.sound_until(end)?)?;
            reel.develop(target)?;
        }
        Ok(())
    }
}

struct Reel {
    folder: TempDir,
    sound: BufWriter<File>,
    ahead: usize,
    silent: bool,
}

impl Reel {
    fn new(file: &Path, start: Duration) -> Result<Self, Failure> {
        let folder = file.parent().filter(|folder| *folder != Path::new(""));
        let folder = tempfile::Builder::new()
            .prefix(".gemma-")
            .tempdir_in(folder.unwrap_or(Path::new(".")))?;
        Ok(Self {
            sound: BufWriter::new(File::create(folder.path().join("sound"))?),
            folder,
            ahead: (start.as_secs_f64() * f64::from(FILM)) as usize,
            silent: true,
        })
    }

    fn picture(&self) -> PathBuf {
        self.folder.path().join("picture.mp4")
    }

    fn record(&mut self, sound: &[Sample]) -> Result<(), Failure> {
        let skip = self.ahead.min(sound.len());
        self.ahead -= skip;
        for value in sound[skip..].as_flattened() {
            self.silent &= *value == 0.;
            self.sound.write_all(&value.clamp(-1., 1.).to_le_bytes())?;
        }
        Ok(())
    }

    fn develop(mut self, file: &Path) -> Result<(), Failure> {
        self.sound.flush()?;
        if self.silent {
            return Ok(fs::rename(self.picture(), file)?);
        }
        let from = format!("-f f32le -ac 2 -ar {FILM} -i");
        let to = "-c:v copy -c:a aac -b:a 320k -movflags +faststart";
        let both = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-i"])
            .arg(self.picture())
            .args(from.split(' '))
            .arg(self.folder.path().join("sound"))
            .args(to.split(' '))
            .arg(file)
            .stdin(Stdio::null())
            .spawn()?;
        finish(both)
    }
}

fn ffmpeg(input: &str, output: &str, file: &Path) -> Result<std::process::Child, Failure> {
    Ok(Command::new("ffmpeg")
        .args(input.split_whitespace().chain(output.split_whitespace()))
        .arg(file)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start ffmpeg: {e}"))?)
}

fn finish(mut child: std::process::Child) -> Result<(), Failure> {
    match child.wait()? {
        status if status.success() => Ok(()),
        status => Err(format!("ffmpeg stopped with {status}").into()),
    }
}
