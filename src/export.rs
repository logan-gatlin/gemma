use crate::editor;
use gemma::{
    Endpoint, Engine, Graph, Interrupt, MediaBuffer, Picture, Project, Values, project,
    sound::{FILM, Sample},
};
use image::{DynamicImage, RgbaImage, imageops::FilterType};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    fs::{self, File},
    io::{self, BufWriter, Read as _, Seek as _, Write as _},
    ops::Range,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};
use tempfile::TempDir;

type Failure = Box<dyn Error>;

const USAGE: &str = "just export WORKSPACE NODE PORT FILE.png|FILE.mp4 [--start N] [--frames N] [--fps N] [--size WxH] [--set NODE.KEY=JSON] [--force]";
const FRAME: &str = "\n    at ";
const STEPS: f32 = 120.;
const LARGEST: u32 = 16384;

#[derive(Serialize, Deserialize)]
pub struct Export {
    pub root: PathBuf,
    pub graph: Graph,
    pub shown: BTreeMap<String, Values>,
    pub from: Endpoint,
    pub file: PathBuf,
    pub frames: Range<u32>,
    pub fps: u32,
    pub size: Option<(u32, u32)>,
    pub replace: bool,
}

#[derive(Serialize, Deserialize)]
pub enum News {
    Share(f32),
    Done { sound: bool },
    Failed(Trouble),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Trouble {
    pub card: Option<String>,
    pub text: String,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl Error for Trouble {}

pub fn name(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

pub fn saved(file: &Path, sound: bool) -> String {
    let sound = if sound { ", with sound" } else { "" };
    format!("Saved {}{sound}.", name(file))
}

pub fn command(args: impl Iterator<Item = String>) -> i32 {
    let mut args = args.peekable();
    if args.next_if(|arg| arg == "-").is_some() {
        serve();
        return 0;
    }
    match run(args) {
        Ok(saved) => {
            println!("{saved}");
            0
        }
        Err(error) => {
            eprintln!("gemma export: {}", plainly(error).text);
            1
        }
    }
}

fn serve() {
    let mut job = String::new();
    let asked = io::stdin().read_line(&mut job);
    let stop = Interrupt::default();
    let ends = stop.clone();
    thread::spawn(move || {
        let _ = io::copy(&mut io::stdin(), &mut io::sink());
        ends.end();
    });
    #[cfg(target_os = "linux")]
    unsafe {
        libc::nice(10);
    }
    let tell = |news: &News| {
        let mut out = io::stdout().lock();
        let _ = serde_json::to_writer(&mut out, news);
        let _ = out.write_all(b"\n");
    };
    let made = asked.map_err(Failure::from).and_then(|_| {
        let job: Export = serde_json::from_str(&job)?;
        job.write(&stop, |share| tell(&News::Share(share)))
    });
    tell(&match made {
        Ok(sound) => News::Done { sound },
        Err(error) => News::Failed(plainly(error)),
    });
}

fn plainly(error: Failure) -> Trouble {
    let error = error.downcast::<io::Error>().map_or_else(
        |error| error,
        |error| editor::plain(*error).to_string().into(),
    );
    let mut trouble = match error.downcast::<Trouble>() {
        Ok(trouble) => *trouble,
        Err(error) => Trouble {
            card: None,
            text: error.to_string(),
        },
    };
    let said = &mut trouble.text;
    if !said.contains(FRAME) && !said.ends_with(['.', '!', '?', ')']) {
        said.push('.');
    }
    trouble
}

fn when(error: &gemma::Error, at: f64) -> String {
    let said = error.to_string();
    let (said, trace) = said.split_at(said.find(FRAME).unwrap_or(said.len()));
    format!("{said} (at {at:.2} s){trace}")
}

fn folder(file: &Path) -> Result<&Path, Failure> {
    let folder = file.parent();
    let folder = folder.filter(|folder| *folder != Path::new(""));
    let folder = folder.unwrap_or(Path::new("."));
    if folder.is_dir() {
        Ok(folder)
    } else {
        Err(project::no_folder(folder).into())
    }
}

fn run(mut args: impl Iterator<Item = String>) -> Result<String, Failure> {
    let [Some(path), Some(node), Some(port), Some(file)] = std::array::from_fn(|_| args.next())
    else {
        return Err(USAGE.into());
    };
    let mut path = PathBuf::from(path);
    if path.is_dir() {
        path.push("workspace.json");
    }
    let path = path.canonicalize()?;
    let mut job = Export {
        root: path.parent().ok_or("Missing project folder")?.to_owned(),
        graph: editor::graph(&path)?,
        shown: BTreeMap::new(),
        from: Endpoint { node, port },
        file: file.into(),
        frames: 0..0,
        fps: 60,
        size: None,
        replace: false,
    };
    let (mut start, mut count) = (0_u32, 1_u32);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(USAGE);
        match arg.as_str() {
            "--start" => start = value()?.parse()?,
            "--frames" => count = value()?.parse()?,
            "--fps" => job.fps = value()?.parse()?,
            "--force" => job.replace = true,
            "--size" => {
                let size = value()?;
                let (w, h) = size.split_once('x').ok_or(USAGE)?;
                job.size = Some((w.parse()?, h.parse()?));
            }
            "--set" => {
                let setting = value()?;
                let (key, json) = setting.split_once('=').ok_or(USAGE)?;
                let (id, name) = key.rsplit_once('.').ok_or(USAGE)?;
                let node = job.graph.nodes.iter_mut().find(|node| node.id == id);
                let node = node.ok_or_else(|| format!("No node named {id}"))?;
                node.config
                    .insert(name.to_owned(), serde_json::from_str(json)?);
            }
            _ => return Err(USAGE.into()),
        }
    }
    job.frames = start..start.checked_add(count).ok_or("Frame range too large")?;
    let file = job.file.clone();
    let sound = job.write(&Interrupt::default(), |_| {})?;
    Ok(saved(&file, sound))
}

impl Export {
    fn write(mut self, stop: &Interrupt, mut tell: impl FnMut(f32)) -> Result<bool, Failure> {
        let ending = self.file.extension().unwrap_or_default();
        let film = ending.eq_ignore_ascii_case("mp4");
        if !film && !ending.eq_ignore_ascii_case("png") {
            return Err("A film needs the ending .mp4, a picture .png.".into());
        }
        if !(1..=1000).contains(&self.fps) {
            return Err("A film has 1 to 1000 pictures a second.".into());
        }
        if self.frames.is_empty() {
            return Err("There is nothing to save.".into());
        }
        let numbered = self.file.to_string_lossy().contains("%04d");
        if !film && self.frames.len() > 1 && !numbered {
            return Err("For a sequence, include %04d in the PNG name.".into());
        }
        let files: Vec<_> = if film {
            vec![self.file.clone()]
        } else {
            self.frames.clone().map(|frame| self.shot(frame)).collect()
        };
        if !self.replace
            && let Some(file) = files.iter().find(|file| file.exists())
        {
            return Err(taken(file));
        }
        let folder = folder(&self.file)?;
        let stage = film.then(|| editor::stage(folder)).transpose()?;
        let project = Project::open(&self.root)?;
        let mut engine = Engine::under(stop, &self.root)?;
        self.graph = self.needed(&project, &mut engine, film)?;
        let made = self.make(&mut engine, stop, stage.as_ref(), &mut tell);
        made.map_err(|error| self.blame(&engine, error))
    }

    fn needed(
        &self,
        project: &Project,
        engine: &mut Engine,
        sound: bool,
    ) -> Result<Graph, Failure> {
        let nodes = &self.graph.nodes;
        if !nodes.iter().any(|node| node.id == self.from.node) {
            return Err(format!("There is no {}.", self.from.node).into());
        }
        let mut needed = self.graph.feeding([&*self.from.node])?;
        if sound {
            let mut kinds: BTreeSet<_> = nodes.iter().map(|node| &*node.kind).collect();
            kinds.retain(|kind| {
                let _ = project.equip(engine, kind);
                engine.metadata(kind).is_some_and(|meta| meta.speaker)
            });
            let speakers = nodes.iter().filter(|node| kinds.contains(&*node.kind));
            needed.extend(self.graph.feeding(speakers.map(|node| &*node.id))?);
        }
        let graph = self.graph.clone().only(&needed);
        for node in &graph.nodes {
            project.equip(engine, &node.kind)?;
        }
        Ok(graph)
    }

    fn blame(&self, engine: &Engine, error: Failure) -> Failure {
        let said = error.to_string();
        let known = said.split_once(": ").and_then(|(id, said)| {
            let node = self.graph.nodes.iter().find(|node| node.id == id)?;
            Some(Trouble {
                card: Some(id.to_owned()),
                text: format!("{}: {said}", engine.name(&node.kind)?),
            })
        });
        known.map_or(error, Into::into)
    }

    fn make(
        &self,
        engine: &mut Engine,
        stop: &Interrupt,
        stage: Option<&TempDir>,
        tell: &mut impl FnMut(f32),
    ) -> Result<bool, Failure> {
        let mut plan = engine.compile(&self.graph)?;
        plan.export_only(&self.from, stage.is_some(), &self.shown)?;
        let time = |frame: u32| {
            Duration::from_nanos(u64::from(frame) * 1_000_000_000 / u64::from(self.fps) + 1000)
        };
        let start = time(self.frames.start);
        let mut reel = stage
            .map(|stage| Reel::new(self, stop, stage.path(), start))
            .transpose()?;
        let mut told = -1.;
        for (done, frame) in self.frames.clone().enumerate() {
            let share = (done as f32 / self.frames.len() as f32 * STEPS).floor() / STEPS;
            if share > told {
                tell(share);
                told = share;
            }
            let Endpoint { node, port } = &self.from;
            let at = f64::from(frame) / f64::from(self.fps);
            let values = plan.run_at(time(frame)).map_err(|error| when(&error, at))?;
            let given = values.get(node).and_then(|given| given.get(port));
            let size = given.map(|given| &given["texture"]);
            let size = size.filter(|size| size.is_object());
            let size = size.map(|size| {
                let side = |side| size[side].as_u64().unwrap_or(0) as u32;
                (side("width"), side("height"))
            });
            let taken = match size {
                Some((width, height)) => match plan.read_buffer(node, port, None)? {
                    MediaBuffer::Bytes(pixels) => Some(Picture {
                        width,
                        height,
                        pixels,
                    }),
                    MediaBuffer::F32(_) => None,
                },
                None => None,
            };
            if let Some(reel) = &mut reel {
                reel.record(&plan.sound())?;
                reel.expose(taken, at)?;
            } else {
                let taken = taken.ok_or_else(|| format!("There is no picture at {at:.2} s."))?;
                self.still(taken, frame)?;
            }
        }
        let Some(mut reel) = reel else {
            return Ok(false);
        };
        tell(1.);
        reel.record(&plan.sound_until(time(self.frames.end))?)?;
        reel.develop(&self.file)
    }

    fn shot(&self, frame: u32) -> PathBuf {
        let file = self.file.to_string_lossy();
        file.replace("%04d", &format!("{frame:04}")).into()
    }

    fn still(&self, mut picture: Picture, frame: u32) -> Result<(), Failure> {
        if let Some((width, height)) = self.size {
            check(width, height)?;
            let paper = RgbaImage::from_raw(picture.width, picture.height, picture.pixels);
            let paper = DynamicImage::from(paper.ok_or("This picture is not complete.")?);
            let paper = paper.resize_exact(width, height, FilterType::CatmullRom);
            picture = Picture {
                width,
                height,
                pixels: paper.into_bytes(),
            };
        }
        let file = self.shot(frame);
        editor::develop(&picture, &file, self.replace).map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => taken(&file),
            _ => error.into(),
        })
    }
}

fn taken(file: &Path) -> Failure {
    format!("{} exists already. Use --force.", file.display()).into()
}

fn check(width: u32, height: u32) -> Result<(), Failure> {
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

struct Reel {
    stop: Interrupt,
    camera: Option<(Maker, (u32, u32))>,
    late: u32,
    fps: u32,
    size: Option<(u32, u32)>,
    sound: BufWriter<File>,
    ahead: usize,
    silent: bool,
    folder: PathBuf,
}

impl Reel {
    fn new(
        job: &Export,
        stop: &Interrupt,
        folder: &Path,
        start: Duration,
    ) -> Result<Self, Failure> {
        Ok(Self {
            stop: stop.clone(),
            camera: None,
            late: 0,
            fps: job.fps,
            size: job.size,
            sound: BufWriter::new(File::create(folder.join("sound"))?),
            ahead: (start.as_secs_f64() * f64::from(FILM)) as usize,
            silent: true,
            folder: folder.to_owned(),
        })
    }

    fn roll(&self, taken: (u32, u32)) -> Result<Maker, Failure> {
        let (width, height) = self.size.unwrap_or((taken.0 & !1, taken.1 & !1));
        check(width, height)?;
        if width % 2 != 0 || height % 2 != 0 {
            return Err("A film needs an even width and height.".into());
        }
        let fit = match self.size {
            Some(_) => format!("scale={width}:{height}"),
            None => format!("crop={width}:{height}:0:0,scale={width}:{height}"),
        };
        let look = format!("{fit}:out_color_matrix=bt709:out_range=tv,format=yuv420p");
        let codec = "-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
            -c:v libx264 -preset medium -crf 14 -movflags +faststart";
        Maker::start(
            Command::new("ffmpeg")
                .args(["-v", "error"])
                .args(raw("rgb0", taken, self.fps))
                .args(["-vf", &look])
                .args(codec.split_whitespace())
                .arg(self.folder.join("picture.mp4")),
            &self.stop,
        )
    }

    fn expose(&mut self, taken: Option<Picture>, at: f64) -> Result<(), Failure> {
        let size = taken.as_ref().map(|taken| (taken.width, taken.height));
        if self.camera.is_none() {
            let Some(size) = size else {
                self.late += 1;
                return Ok(());
            };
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
            return camera.feed(&dark());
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
        camera.feed(&taken.pixels)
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

    fn develop(mut self, file: &Path) -> Result<bool, Failure> {
        let camera = self.camera.take();
        let (camera, _) = camera.ok_or("The card gives no picture in this time.")?;
        camera.finish()?;
        self.sound.flush()?;
        let [picture, sound, both] =
            ["picture.mp4", "sound", "both.mp4"].map(|name| self.folder.join(name));
        if self.silent {
            fs::rename(picture, file)?;
            return Ok(false);
        }
        let from = format!("-f f32le -ac 2 -ar {FILM} -i");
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
        fs::rename(both, file)?;
        Ok(true)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patience::until;
    use serde_json::json;
    use std::net::TcpListener;

    fn job(nodes: &[(&str, &str)]) -> (TempDir, Export) {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("nodes")).unwrap();
        for (kind, source) in nodes {
            let file = folder.path().join("nodes").join(format!("{kind}.js"));
            fs::write(file, format!("export default {source}")).unwrap();
        }
        let cards = nodes
            .iter()
            .map(|(kind, _)| json!({"id": kind, "kind": kind}));
        let graph = json!({"nodes": cards.collect::<Vec<_>>()});
        let job = Export {
            root: folder.path().to_owned(),
            graph: serde_json::from_value(graph).unwrap(),
            shown: BTreeMap::new(),
            from: Endpoint {
                node: nodes[0].0.into(),
                port: "image".into(),
            },
            file: folder.path().join("a.png"),
            frames: 0..1,
            fps: 60,
            size: None,
            replace: false,
        };
        (folder, job)
    }

    #[test]
    fn a_broken_node_that_gives_nothing_to_the_picture_does_not_stop_it() {
        let paint = "{ outputs: { image: texture(1, 1) }, execute: () => ({
            image: createTexture({ width: 1, height: 1 }, new Uint8Array([1, 2, 3, 4])) }) }";
        let (_folder, job) = job(&[("paint", paint), ("broken", "{ outputs: 5 ")]);
        let file = job.file.clone();
        job.write(&Interrupt::default(), |_| {}).unwrap();
        let pixels = image::open(file).unwrap().into_rgba8().into_raw();
        assert_eq!(pixels, [1, 2, 3, 4]);
    }

    #[test]
    fn a_stopped_export_ends_an_engine_that_waits_without_end() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let there = server.local_addr().unwrap();
        let stuck = format!(
            "{{ outputs: {{ image: texture(1, 1) }},
                async execute() {{ await fetch('http://{there}'); return {{ image: null }}; }} }}"
        );
        let (folder, job) = job(&[("stuck", &stuck)]);
        let stop = Interrupt::default();
        let ends = stop.clone();
        let made = thread::spawn(move || job.write(&stop, |_| {}).unwrap_err().to_string());
        let (mut engine, _) = server.accept().unwrap();
        ends.end();
        engine.set_nonblocking(true).unwrap();
        until(|| engine.read(&mut [0; 4096]).is_ok_and(|count| count == 0));
        assert!(made.join().unwrap().starts_with("This was stopped."));
        let left = fs::read_dir(folder.path()).unwrap().count();
        assert_eq!(left, 1);
    }
}
