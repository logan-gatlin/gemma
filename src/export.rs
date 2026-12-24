use crate::editor;
use gemma::{MediaBuffer, Project};
use serde_json::Value;
use std::{
    error::Error,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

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
        let mut frames = frames.peekable();
        frames.peek().ok_or("Expected at least one frame")?;
        let mut encoder = None;
        let mut dimensions = None;
        let write = if self.overwrite { "-y" } else { "-n" };
        let result = (|| -> Result<(), Failure> {
            while let Some(frame) = frames.next() {
                if !film && frames.peek().is_some() && !self.file.contains("%04d") {
                    return Err("For a sequence, include %04d in the PNG name".into());
                }
                let time = Duration::from_nanos(
                    u64::from(frame) * 1_000_000_000 / u64::from(self.fps) + 1000,
                );
                let values = patient(|| plan.run_at(time))?;
                let picture = values
                    .get(self.node)
                    .and_then(|row| row.get(self.port))
                    .ok_or_else(|| format!("Unknown output {}.{}", self.node, self.port))?;
                let size = &picture["texture"];
                let layout = match size["format"].as_str() {
                    Some("rgba8") => "rgba",
                    Some("r8") => "gray",
                    _ => {
                        return Err(format!(
                            "Expected an rgba8 or r8 picture at frame {frame} on {}.{}",
                            self.node, self.port
                        )
                        .into());
                    }
                };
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
                let MediaBuffer::Bytes(pixels) =
                    patient(|| plan.read_buffer(self.node, self.port, None))?
                else {
                    return Err("Expected a picture with 8 bits a channel".into());
                };
                let input = format!(
                    "-v error {write} -f rawvideo -pix_fmt {layout} -s {w}x{h} -r {} -i -",
                    self.fps
                );
                if film {
                    if encoder.is_none() {
                        let codec = format!(
                            "-vf scale={width}:{height}:out_color_matrix=bt709:out_range=tv,format=yuv420p \
                            -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
                            -c:v libx264 -preset medium -crf 14 -movflags +faststart"
                        );
                        encoder = Some(ffmpeg(&input, &codec, self.file)?);
                    }
                    let pipe = encoder.as_mut().and_then(|child| child.stdin.as_mut());
                    pipe.ok_or("ffmpeg takes no pictures")?.write_all(&pixels)?;
                } else {
                    let file = self.file.replace("%04d", &format!("{frame:04}"));
                    let flags = format!("-vf scale={width}:{height} -frames:v 1 -update 1");
                    let mut child = ffmpeg(&input, &flags, &file)?;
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
            closed
        } else {
            result
        }
    }
}
fn patient<T, E: std::fmt::Display>(mut work: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    for _ in 0..60 {
        match work() {
            Err(error) if error.to_string().contains("still at work") => {}
            result => return result,
        }
    }
    work()
}

fn ffmpeg(input: &str, output: &str, file: &str) -> Result<std::process::Child, Failure> {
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
