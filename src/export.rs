use crate::{
    editor,
    keeping::Taken,
    saving::{self, Failure, FilmFormat, Recorder, filmed, folder},
};
use gemma::{
    CompiledGraph, Endpoint, Engine, Exposure, FrameRate, Graph, Interrupt, MediaBuffer, Picture,
    Project, Values, words,
};
use gemma_shared::{Sequence, Stamp, Wary};
use indexmap::IndexSet;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fmt, io,
    ops::Range,
    path::{Path, PathBuf},
    str::FromStr,
    time::Duration,
};

const USAGE: &str = "gemma export WORKSPACE NODE PORT FILE [--setup NAME] [--start N] [--frames N] [--fps N] [--shutter DEGREES] [--looks N] [--size WxH] [--arg NODE.KEY=JSON] [--set NODE.KEY=JSON] [--force]\nFilms are silent. Include %04d in a PNG, JPEG, TIFF, DPX or EXR name for a numbered sequence.";
const FRAME: &str = "\n    at ";
const STEPS: f32 = 120.;
const TOLD: usize = 3;
pub const WAITS: &str = "Waiting until the graphics card has free memory.";

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Format {
    Mp4,
    Mov,
    Png,
    Exr,
    Picture(&'static str),
}

impl Format {
    pub const ALL: [Self; 4] = [Self::Mp4, Self::Mov, Self::Png, Self::Exr];

    pub fn ending(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mov => "mov",
            Self::Png => "png",
            Self::Exr => "exr",
            Self::Picture(name) => name,
        }
    }

    pub fn of(path: &Path) -> Option<Self> {
        let ending = path.extension()?;
        Self::ALL
            .into_iter()
            .find(|format| ending.eq_ignore_ascii_case(format.ending()))
    }

    fn output(path: &Path) -> Option<Self> {
        Self::of(path)
            .or_else(|| crate::file_kinds::picture(path).map(|kind| Self::Picture(kind.first())))
    }

    pub fn sequence(self) -> bool {
        matches!(self, Self::Png | Self::Exr | Self::Picture(_))
    }
}

pub struct Selection {
    pub graph: Graph,
    pub warnings: Vec<Trouble>,
}

pub fn select(
    project: &Project,
    engine: &mut Engine,
    graph: &Graph,
    from: Option<&str>,
) -> Result<Selection, Failure> {
    let mut warnings = vec![];
    let mut known = HashSet::new();
    for node in &graph.nodes {
        #[cfg(test)]
        if engine.metadata(&node.kind).is_none()
            && let Some(path) = project.nodes.get(&node.kind)
            && let Ok(source) = std::fs::read_to_string(path)
            && let Some(signature) = crate::fixture::signature(&source)
        {
            engine.register_signed_at(&node.kind, &source, Some(path), Some(&signature))?;
        }
        match project.equip(engine, &node.kind) {
            Ok(()) => {
                known.insert(node.id.clone());
            }
            Err(error) => warnings.push(Trouble {
                card: Some(node.id.clone()),
                text: closed(&format!("{}: {error}", node.kind)),
            }),
        }
    }
    let graph = engine.settled(graph.clone());
    if let Some(from) = from
        && !graph.nodes.iter().any(|node| node.id == from)
    {
        return Err(format!("There is no {from}.").into());
    }
    if !warnings.is_empty() {
        let missing = warnings
            .iter()
            .filter_map(|warning| warning.card.clone())
            .collect();
        let excluded = graph.with_slots(missing);
        known.retain(|id| !excluded.contains(id));
    }
    let whole = graph.clone().only(&known);
    if !warnings.is_empty() {
        let (specs, _) = engine.recorded(&whole)?;
        let needed = graph.feeding(&specs, from)?;
        for warning in &warnings {
            if warning.card.as_ref().is_some_and(|id| needed.contains(id)) {
                return Err(warning.clone().into());
            }
        }
    }
    Ok(Selection {
        graph: whole,
        warnings,
    })
}

#[derive(Serialize, Deserialize)]
pub enum Export {
    Picture(Pictures),
    Save {
        root: PathBuf,
        graph: Graph,
        id: String,
        end: Duration,
        exposure: Option<Exposure>,
    },
}

#[derive(Serialize, Deserialize)]
pub struct Pictures {
    pub root: PathBuf,
    pub graph: Graph,
    pub from: Endpoint,
    pub file: PathBuf,
    pub frames: Range<u32>,
    pub end: Option<Duration>,
    pub fps: FrameRate,
    pub shutter: u16,
    pub looks: u16,
    pub size: Option<(u32, u32)>,
    pub taken: Taken,
}

#[derive(Serialize, Deserialize)]
pub enum News {
    Share(f32),
    Waits(bool),
    Done(Done),
    Failed(Trouble),
}

pub type Tell = fn(News);
type Shot = (PathBuf, IndexSet<(String, String)>);

#[derive(Debug, Serialize, Deserialize)]
pub struct Done {
    pub file: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loudness: Option<String>,
    pub warnings: Vec<Trouble>,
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

pub fn saved(file: &Path) -> String {
    format!("Saved {}.", name(file))
}

impl Done {
    pub fn said(&self) -> String {
        let mut said = saved(&self.file);
        if let Some(report) = &self.loudness {
            said += "\n";
            said += report;
        }
        let shown = TOLD
            + self
                .warnings
                .iter()
                .take_while(|t| t.card.is_none())
                .count();
        for warning in self.warnings.iter().take(shown) {
            said += "\n";
            said += &warning.text;
        }
        if let more @ 1.. = self.warnings.len().saturating_sub(shown) {
            said += &format!("\nAnd {more} more.");
        }
        said
    }
}

pub fn command(args: impl Iterator<Item = String>, setup: Option<&str>) -> i32 {
    let mut args = args.peekable();
    if args.next_if(|arg| arg == "-").is_some() {
        let work = |job: Export, stop: &Interrupt| {
            let done = job.export(stop, Some(editor::tell))?;
            Ok(News::Done(done))
        };
        editor::serve(work, News::Failed);
        return 0;
    }
    match run(args, setup) {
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

pub fn plainly(error: Failure) -> Trouble {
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
    close(&mut trouble.text);
    trouble
}

pub fn closed(said: &str) -> String {
    let mut said = said.to_owned();
    close(&mut said);
    said
}

fn close(said: &mut String) {
    if !said.contains(FRAME) && !said.ends_with(['.', '!', '?', ')']) {
        said.push('.');
    }
}

fn when(error: &gemma::Error, place: &str) -> Failure {
    let said = error.to_string();
    let (said, trace) = said.split_at(said.find(FRAME).unwrap_or(said.len()));
    let said = said.trim_end_matches('.');
    let text = format!("{said} ({place}){trace}");
    match error {
        gemma::Error::Late(_) => Trouble { card: None, text }.into(),
        _ => text.into(),
    }
}

fn with(error: Failure, kept: &str) -> Failure {
    let said = plainly(error).text;
    let (said, trace) = said.split_at(said.find(FRAME).unwrap_or(said.len()));
    format!("{}. {kept}{trace}", said.trim_end_matches('.')).into()
}

fn run(mut args: impl Iterator<Item = String>, setup: Option<&str>) -> Result<String, Failure> {
    let [Some(path), Some(node), Some(port), Some(file)] = std::array::from_fn(|_| args.next())
    else {
        return Err(USAGE.into());
    };
    let (_, root, graph) = editor::load_project(path.into(), setup)?;
    let mut job = Pictures {
        root,
        graph,
        from: Endpoint { node, port },
        file: file.into(),
        frames: 0..0,
        end: None,
        fps: FrameRate::default(),
        shutter: 0,
        looks: Exposure::LOOKS,
        size: None,
        taken: Taken::Refuse,
    };
    let (mut start, mut count) = (0_u32, 1_u32);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(USAGE);
        match arg.as_str() {
            "--start" => start = value()?.parse()?,
            "--frames" => count = value()?.parse()?,
            "--fps" => job.fps = value()?.parse::<u32>()?.into(),
            "--shutter" => job.shutter = value()?.parse()?,
            "--looks" => job.looks = value()?.parse()?,
            "--force" => job.taken = Taken::Replace,
            "--size" => {
                let size = value()?;
                let (w, h) = size.split_once('x').ok_or(USAGE)?;
                job.size = Some((w.parse()?, h.parse()?));
            }
            "--arg" | "--set" => {
                let setting = value()?.parse::<Setting>()?;
                if !setting.fill(&mut job.graph, arg == "--arg") {
                    return Err(setting.lost().into());
                }
            }
            _ => return Err(USAGE.into()),
        }
    }
    job.frames = start..start.checked_add(count).ok_or("Frame range too large")?;
    let tell: Tell = |news| {
        if let News::Waits(true) = news {
            eprintln!("{WAITS}");
        }
    };
    let done = Export::Picture(job).export(&Interrupt::default(), Some(tell))?;
    Ok(done.said())
}

pub struct Setting {
    node: String,
    key: String,
    value: Value,
}

impl FromStr for Setting {
    type Err = Failure;

    fn from_str(said: &str) -> Result<Self, Failure> {
        let parts = said.split_once('=');
        let parts = parts.and_then(|(key, json)| Some((key.rsplit_once('.')?, json)));
        let ((node, key), json) = parts.ok_or("A setting is written NODE.KEY=JSON.")?;
        Ok(Self {
            node: node.to_owned(),
            key: key.to_owned(),
            value: serde_json::from_str(json)?,
        })
    }
}

impl Setting {
    pub fn fill(&self, graph: &mut Graph, argument: bool) -> bool {
        let node = graph.nodes.iter_mut().find(|node| node.id == self.node);
        let old = node.map(|node| {
            let map = if argument {
                &mut node.args
            } else {
                &mut node.config
            };
            map.insert(self.key.clone(), self.value.clone())
        });
        old.is_some()
    }

    pub fn lost(&self) -> String {
        format!("There is no {}.", self.node)
    }
}

impl Export {
    pub fn source(&self) -> (&Path, &Graph, &str) {
        match self {
            Self::Picture(job) => (&job.root, &job.graph, &job.from.node),
            Self::Save {
                root, graph, id, ..
            } => (root, graph, id),
        }
    }

    fn export(self, stop: &Interrupt, tell: Option<Tell>) -> Result<Done, Failure> {
        let (root, graph, id) = self.source();
        let project = Project::open(root)?;
        let mut engine = Engine::under(stop, root)?;
        if let Some(tell) = tell {
            engine.on_wait(move |waits| tell(News::Waits(waits)));
        }
        let selected = select(&project, &mut engine, graph, Some(id))?;
        let mut beside = vec![];
        let mut loudness = None;
        let made = {
            let clock = match &self {
                Self::Picture(job) => Some(job.fps),
                Self::Save { exposure, .. } => exposure.map(|film| film.fps),
            };
            let ticks = clock.unwrap_or_else(|| selected.graph.ticks.into());
            let mut plan = engine.compile_at(&selected.graph, ticks)?;
            let made = match &self {
                Self::Picture(job) => job.make(&mut plan, stop, tell, &mut beside),
                Self::Save {
                    id, end, exposure, ..
                } => save(&mut plan, id, *end, exposure.unwrap_or_default(), tell),
            };
            if made.is_ok()
                && matches!(self, Self::Save { .. })
                && graph
                    .connections
                    .iter()
                    .any(|wire| wire.to.node == id && wire.to.port == "sound")
            {
                match plan.loudness(id) {
                    Ok(Some(report)) => loudness = Some(report),
                    Ok(None) => {
                        beside.push("Could not read the saved sound to measure loudness.".into())
                    }
                    Err(error) => beside.push(format!("Could not measure loudness. {error}")),
                }
            }
            if made.is_err()
                && let Err(error) = plan.abort()
                && !stop.ended()
            {
                beside.push(error.to_string());
            }
            made
        };
        let (file, warned) = made.map_err(|error| {
            let error = selected.blame(&engine, error);
            beside.iter().fold(error, |error, said| with(error, said))
        })?;
        let warnings = warned.iter().filter_map(|(id, said)| {
            let mut warning = selected.said_by(&engine, id, said)?;
            close(&mut warning.text);
            Some(warning)
        });
        let beside = beside.into_iter();
        let beside = beside.map(|text| Trouble { card: None, text });
        let mut warnings: Vec<_> = beside.chain(warnings).collect();
        warnings.extend(selected.warnings);
        Ok(Done {
            file,
            loudness,
            warnings,
        })
    }
}

impl Selection {
    fn blame(&self, engine: &Engine, error: Failure) -> Failure {
        if error.is::<Trouble>() {
            return error;
        }
        let said = error.to_string();
        let known = said.split_once(": ");
        let known = known.and_then(|(id, said)| self.said_by(engine, id, said));
        known.map_or(error, Into::into)
    }

    fn said_by(&self, engine: &Engine, id: &str, said: &str) -> Option<Trouble> {
        let node = self.graph.nodes.iter().find(|node| node.id == id)?;
        Some(Trouble {
            card: Some(id.to_owned()),
            text: format!("{}: {said}", engine.name(&node.kind)?),
        })
    }
}

fn save(
    plan: &mut CompiledGraph<'_>,
    id: &str,
    end: Duration,
    exposure: Exposure,
    tell: Option<Tell>,
) -> Result<Shot, Failure> {
    let Exposure { fps, shutter } = exposure;
    plan.save_only(id, fps)?;
    plan.shutter(shutter, Exposure::LOOKS, Some(end))?;
    let frames = u32::try_from(fps.before(end))?;
    let steps = frames.min(STEPS as u32);
    for step in 0..steps {
        let frame = (u64::from(step) * u64::from(frames) / u64::from(steps)) as u32;
        plan.run_frame(frame, fps)?;
        if let Some(tell) = tell {
            tell(News::Share(step as f32 / steps as f32));
        }
    }
    plan.advance_until(end)?;
    if let Some(tell) = tell {
        tell(News::Share(1.));
    }
    plan.finish()?;
    let file = plan.saved_file(id)?.ok_or_else(|| Trouble {
        card: Some(id.to_owned()),
        text: "There was nothing to save.".into(),
    })?;
    Ok((file.into(), plan.warned()))
}

#[derive(Default)]
struct Frames {
    paper: Option<((u32, u32), saving::Paint)>,
    drafts: Sequence,
    stamps: Vec<Stamp>,
}

impl Frames {
    fn write(
        &mut self,
        job: &Pictures,
        frame: u32,
        picture: Option<Picture>,
        stop: &Interrupt,
    ) -> Result<(), Failure> {
        if self.paper.is_none() {
            let Some(first) = &picture else { return Ok(()) };
            self.paper = Some((
                job.size.unwrap_or((first.width, first.height)),
                saving::Paint::of(first),
            ));
        }
        let (size, paint) = self.paper.unwrap();
        let (width, height) = size;
        let mut at = job.frames.start + self.stamps.len() as u32;
        if at < frame || picture.is_none() {
            let blank = Picture {
                width,
                height,
                pixels: vec![0; paint.weigh(width, height)],
            };
            while at < frame || at == frame && picture.is_none() {
                if stop.ended() {
                    return Err("This was stopped.".into());
                }
                self.stage(job, at, &blank)?;
                at += 1;
            }
        }
        if let Some(picture) = picture {
            let picture = saving::resized(picture, size, job.size.is_none(), paint)?;
            self.stage(job, frame, &picture)?;
        }
        Ok(())
    }

    fn stage(&mut self, job: &Pictures, frame: u32, picture: &Picture) -> Result<(), Failure> {
        let file = job.shot(frame);
        let mut draft = editor::blank(folder(&file)?)?;
        saving::print(
            picture,
            file.extension().unwrap_or_default(),
            saving::Paper::series(picture, job.fps),
            Wary(&mut draft),
        )?;
        let approved = if job.taken == Taken::Replace {
            Stamp::entry(&file).ok()
        } else {
            None
        };
        let stamp = Stamp::opened(draft.as_file())?;
        self.drafts.stage(draft, &[], file, approved)?;
        self.stamps.push(stamp);
        Ok(())
    }

    fn publish(
        self,
        job: &Pictures,
        stop: &Interrupt,
        beside: &mut Vec<String>,
        result: Result<(), Failure>,
    ) -> Result<(), Failure> {
        if stop.ended() {
            return Err("This was stopped.".into());
        }
        if self.stamps.is_empty() {
            return result.and(Err("Nothing was drawn.".into()));
        }
        let mut files = self.drafts.finish()?;
        let mut count = 0;
        let mut result = result;
        while !stop.ended() {
            let Some((file, saved)) = files.next() else {
                break;
            };
            match saved {
                Ok(said) => {
                    beside.extend(said);
                    count += 1;
                }
                Err(e) => {
                    result = Err(refused(&file, e.into()));
                    break;
                }
            }
        }
        if stop.ended() {
            if job.taken == Taken::Refuse {
                for (frame, stamp) in job.frames.clone().zip(self.stamps).take(count) {
                    let file = job.shot(frame);
                    if Stamp::entry(&file).is_ok_and(|now| stamp.same_version(&now)) {
                        let _ = gemma_shared::system::remove(&file);
                    }
                }
            }
            return Err("This was stopped.".into());
        }
        result.map_err(|error| {
            let next = job.frames.start + count as u32;
            let mut kept = String::new();
            if next < job.frames.end {
                kept = format!("Could not save {}.", name(&job.shot(next)));
            }
            if count > 0 {
                kept += &format!(" Saved through {}.", name(&job.shot(next - 1)));
            }
            with(error, kept.trim())
        })
    }
}

impl Pictures {
    fn numbered(&self) -> bool {
        self.file
            .file_name()
            .is_some_and(|name| name.to_string_lossy().contains("%04d"))
    }

    fn check(&self) -> Result<Format, Failure> {
        let format = Format::output(&self.file)
            .ok_or("Use .mp4 or .mov for a film, or a picture ending such as .png or .exr.")?;
        if !(1.0..=1000.0).contains(&self.fps.hz()) {
            return Err("A film has 1 to 1000 pictures a second.".into());
        }
        if self.frames.is_empty() {
            return Err("There is nothing to save.".into());
        }
        if format.sequence() && self.frames.len() > 1 && !self.numbered() {
            return Err("For a sequence, include %04d in the picture name.".into());
        }
        if self.taken == Taken::Refuse {
            let files = self.frames.clone().map(|frame| self.shot(frame));
            let count = if format.sequence() {
                self.frames.len()
            } else {
                1
            };
            if let Some(file) = files.take(count).find(|file| file.exists()) {
                if self.end.is_some() && format.sequence() {
                    return Err(format!(
                        "{} exists already. Choose a new name for the sequence.",
                        name(&file)
                    )
                    .into());
                }
                return Err(taken(&file).into());
            }
        }
        folder(&self.file)?;
        Ok(format)
    }

    fn make(
        &self,
        plan: &mut CompiledGraph<'_>,
        stop: &Interrupt,
        tell: Option<Tell>,
        beside: &mut Vec<String>,
    ) -> Result<Shot, Failure> {
        let format = self.check()?;
        if let Some((w, h)) = self.size {
            saving::check(w, h)?;
        }
        if format.sequence() && self.numbered() {
            let pattern = name(&self.file);
            let (prefix, suffix) = pattern.split_once("%04d").unwrap();
            let old = std::fs::read_dir(folder(&self.file)?)?
                .filter_map(Result::ok)
                .find_map(|entry| {
                    let file = entry.file_name();
                    let digits = file.to_str()?.strip_prefix(prefix)?.strip_suffix(suffix)?;
                    let frame = digits.parse::<u32>().ok()?;
                    (digits.len() >= 4
                        && frame >= self.frames.end
                        && entry.path().file_name() == self.shot(frame).file_name())
                    .then(|| entry.path())
                });
            if let Some(old) = old {
                let warning = format!(
                    "{} and any other pictures beyond the end of the sequence will remain.",
                    name(&old)
                );
                if self.end.is_some() {
                    return Err(format!("{} Choose a new sequence name.", warning).into());
                }
                beside.push(warning);
            }
        }
        plan.export_only(&self.from, self.fps)?;
        plan.shutter(self.shutter, self.looks, Some(self.until()))?;
        let recorder = || {
            let film = FilmFormat {
                fps: self.fps,
                size: self.size,
                alpha: format == Format::Mov,
                audio: false,
                live: false,
            };
            let reel = editor::blank(folder(&self.file)?)?.keep()?;
            Ok::<_, Failure>(Recorder::new(film, stop, reel)?)
        };
        let (mut recorder, mut done) = ((!format.sequence()).then(recorder).transpose()?, 0);
        let error = match self.shoot(plan, recorder.as_mut(), stop, tell, (&mut done, beside)) {
            Ok(made) => return Ok(made),
            Err(error) => error,
        };
        let nothing = done == 0 || stop.ended();
        let kept = match recorder {
            Some(recorder) if nothing => {
                recorder.discard();
                None
            }
            Some(recorder) => recorder.rescue(&self.file),
            None => None,
        };
        Err(match kept {
            Some(kept) => with(error, &kept),
            None => error,
        })
    }

    fn shoot(
        &self,
        plan: &mut CompiledGraph<'_>,
        mut recorder: Option<&mut Recorder>,
        stop: &Interrupt,
        tell: Option<Tell>,
        (done, beside): (&mut u32, &mut Vec<String>),
    ) -> Result<Shot, Failure> {
        let mut told = -1.;
        let batch = recorder.is_none()
            && self.numbered()
            && matches!(self.taken, Taken::Replace | Taken::Refuse);
        let mut pictures = batch.then(Frames::default);
        let frames = self.frames.clone().try_for_each(|frame| {
            if stop.ended() {
                return Err("This was stopped.".into());
            }
            let share = (*done as f32 / self.frames.len() as f32 * STEPS).floor() / STEPS;
            if share > told {
                if let Some(tell) = tell {
                    tell(News::Share(share));
                }
                told = share;
            }
            beside.extend(self.take(
                plan,
                recorder.as_deref_mut(),
                frame,
                pictures.as_mut(),
                stop,
            )?);
            *done += 1;
            Ok::<_, Failure>(())
        });
        let result = frames.and_then(|()| {
            if recorder.is_some() || self.frames.len() > 1 {
                plan.advance_until(self.until())?;
            }
            plan.finish()?;
            Ok(())
        });
        if let Some(pictures) = pictures {
            pictures.publish(self, stop, beside, result)?;
        } else {
            result?;
        }
        let warned = plan.warned();
        let Some(recorder) = recorder else {
            return Ok((self.shot(self.frames.start), warned));
        };
        if let Some(tell) = tell {
            tell(News::Share(1.));
        }
        let made = recorder.develop(
            &self.file,
            &self.taken,
            self.end.map(|end| end.as_secs_f64()),
        );
        let (file, said) = made.map_err(|error| refused(&self.file, error))?;
        beside.extend(said);
        Ok((file, warned))
    }

    fn take(
        &self,
        plan: &mut CompiledGraph<'_>,
        recorder: Option<&mut Recorder>,
        frame: u32,
        pictures: Option<&mut Frames>,
        stop: &Interrupt,
    ) -> Result<Option<String>, Failure> {
        let Endpoint { node, port } = &self.from;
        let at = words::moment(self.fps.seconds(frame));
        let place = format!("picture {frame} at {at}");
        let values = plan.run_frame(frame, self.fps);
        let values = values.map_err(|error| when(&error, &place))?;
        let format = Format::output(&self.file);
        let empty = values
            .get(node)
            .and_then(|given| given.get(port))
            .is_none_or(Value::is_null);
        if let Some(recorder) = recorder {
            if format == Some(Format::Mov) {
                let taken = (!empty)
                    .then(|| read_frame(plan, &self.from, &values, &place, Some("print")))
                    .transpose()?;
                return recorder.expose(taken).map(|()| None);
            }
            let taken = plan
                .filmed(node, port)
                .map_err(|error| when(&error, &place))?;
            let plain = |taken: &Picture| {
                taken.pixels.len() == saving::Paint::Rgba8.weigh(taken.width, taken.height)
            };
            let taken = taken.map(|taken| if plain(&taken) { filmed(taken) } else { taken });
            return recorder.expose(taken).map(|()| None);
        }
        let access = if format == Some(Format::Exr) {
            "exr"
        } else {
            "print"
        };
        let mut read = || read_frame(plan, &self.from, &values, &place, Some(access));
        if let Some(pictures) = pictures {
            pictures.write(self, frame, (!empty).then(read).transpose()?, stop)?;
            return Ok(None);
        }
        let mut picture = read()?;
        if let Some(size) = self.size {
            let paint = saving::Paint::of(&picture);
            picture = saving::resized(picture, size, false, paint)?;
        }
        let made = saving::develop(&picture, &self.file, &self.taken);
        made.map(|(_, said)| said.or_else(|| saving::lost_alpha(&picture, format?.ending())))
            .map_err(|error| refused(&self.file, error.into()))
    }

    fn time(&self, frame: u32) -> Duration {
        Duration::from_secs_f64(self.fps.seconds(frame))
    }

    fn until(&self) -> Duration {
        self.end.unwrap_or_else(|| self.time(self.frames.end))
    }

    fn shot(&self, frame: u32) -> PathBuf {
        if !self.numbered() || !Format::output(&self.file).is_some_and(Format::sequence) {
            return self.file.clone();
        }
        let file = self.file.file_name().unwrap_or_default().to_string_lossy();
        self.file
            .with_file_name(file.replace("%04d", &format!("{frame:04}")))
    }
}

pub fn read_frame(
    plan: &mut CompiledGraph<'_>,
    from: &Endpoint,
    values: &BTreeMap<String, Values>,
    place: &str,
    format: Option<&str>,
) -> Result<Picture, Failure> {
    let Endpoint { node, port } = from;
    let given = values.get(node).and_then(|given| given.get(port));
    let size = given.map(|given| &given["texture"]);
    let size = size.filter(|size| size.is_object());
    let size = size.map(|size| {
        let side = |side| size[side].as_u64().unwrap_or(0) as u32;
        (side("width"), side("height"))
    });
    let taken = match size {
        Some((width, height)) => match plan.read_buffer(node, port, format) {
            Ok(MediaBuffer::Bytes(pixels)) => Some(Picture {
                width,
                height,
                pixels,
            }),
            Ok(MediaBuffer::F32(_)) => None,
            Err(error) => return Err(when(&error, place)),
        },
        None => None,
    };
    taken.ok_or_else(|| format!("Nothing was drawn ({place}).").into())
}

pub fn refused(file: &Path, error: Failure) -> Failure {
    match error.downcast::<io::Error>() {
        Ok(error) if error.kind() == io::ErrorKind::AlreadyExists => taken(file).into(),
        Ok(error) => error,
        Err(error) => error,
    }
}

pub fn taken(file: &Path) -> String {
    format!("{} exists already. Use --force.", file.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patience::until;
    use serde_json::json;
    use std::{fs, io::Read as _, net::TcpListener, thread};

    fn job(nodes: &[(&str, &str)]) -> (tempfile::TempDir, Pictures) {
        let folder = tempfile::tempdir_in("target").unwrap();
        fs::create_dir(folder.path().join("nodes")).unwrap();
        for (kind, source) in nodes {
            let file = folder.path().join("nodes").join(format!("{kind}.js"));
            fs::write(
                file,
                format!("import {{ write }} from '@gemma/core'; export default class {source}"),
            )
            .unwrap();
        }
        let cards = nodes.iter().map(|(kind, _)| (kind, json!({"kind": kind})));
        let graph = json!({"nodes": cards.collect::<BTreeMap<_, _>>()});
        let job = Pictures {
            root: folder.path().to_owned(),
            graph: serde_json::from_value(graph).unwrap(),
            from: Endpoint {
                node: nodes[0].0.into(),
                port: "image".into(),
            },
            file: folder.path().join("a.png"),
            frames: 0..1,
            end: None,
            fps: FrameRate::default(),
            shutter: 0,
            looks: Exposure::LOOKS,
            size: None,
            taken: Taken::Refuse,
        };
        (folder, job)
    }

    #[test]
    fn a_numbered_print_keeps_alpha_between_byte_values() {
        let paint = "{ static test = 'out image:texture'; execute() {
            const frame = Math.round(performance.now() * 24 / 1000);
            if (frame % 2 === 0) return;
            if (frame === 5) return { image: { width: 2, height: 1, data: new Uint8Array([255,0,0,255,0,0,0,0]) } };
            return { image: { width: 1, height: 1, data: new Float16Array([0.125, 0, 0, 0.5]) } };
        } }";
        let (folder, mut job) = job(&[("paint", paint)]);
        job.frames = 2..7;
        job.fps = 24.into();
        job.size = Some((1, 1));
        job.file = folder.path().join("light %04d.png");
        let done = Export::Picture(job)
            .export(&Interrupt::default(), None)
            .unwrap();
        assert_eq!(done.file, folder.path().join("light 0002.png"));
        for i in 2..7 {
            let frame = image::open(folder.path().join(format!("light {i:04}.png"))).unwrap();
            assert_eq!(frame.color(), image::ColorType::Rgba16);
            let rgba = frame.into_rgba16();
            assert_eq!(rgba.dimensions(), (1, 1));
            assert_eq!(rgba.get_pixel(0, 0)[3], if i % 2 == 0 { 0 } else { 32768 });
            if i == 5 {
                assert_eq!(rgba.get_pixel(0, 0)[0], 65535)
            }
        }
    }

    #[test]
    fn a_half_open_shutter_averages_half_a_frame_of_light() {
        let paint = "{ static test = 'out image:texture';
        execute() {
            const time = performance.now() / 1000, count = Math.round(time * 24);
            const data = new Uint8Array(4 * 144 * 64);
            for (let i = 0; i < 144 * 64; i++) {
                const x = i % 144 + 0.5 - time * 24 * 64;
                data[i*4] = x >= 0 && x < 40 ? 255 : 0;
                data[i*4+1] = count;
                data[i*4+3] = 255;
            }
            return { image: { width: 144, height: 64, data } };
        } }";
        let (_folder, mut job) = job(&[("paint", paint)]);
        job.frames = 1..2;
        job.fps = 24.into();
        job.shutter = 180;
        job.looks = 32;
        let done = Export::Picture(job)
            .export(&Interrupt::default(), None)
            .unwrap();
        let image = image::open(&done.file).unwrap().into_rgba8();
        for x in 0..image.width() {
            let mean = |k: usize| {
                (0..image.height())
                    .map(|y| f32::from(image.get_pixel(x, y)[k]))
                    .sum::<f32>()
                    / image.height() as f32
            };
            assert!((mean(1) - 1.).abs() < 0.2);
            let lit = (x as f32 - 47.).clamp(0., 32.) - (x as f32 - 87.).clamp(0., 32.);
            let linear = ((mean(0) / 255. + 0.055) / 1.055).powf(2.4);
            assert!((linear * 32. - lit).abs() < 0.2, "pixel {x}: {linear}");
        }
    }

    #[test]
    fn a_picture_tells_what_its_nodes_warn_of_and_a_broken_one_beside_them_does_not_stop_it() {
        let paint =
            "{ static meta = { name: 'Paint' }; static test = 'out image:texture'; async execute() {
            warn('Old paint');
            return { image: { width: 1, height: 1, data: new Uint8Array([1, 2, 3, 4]) } }; } }";
        let (_folder, job) = job(&[("paint", paint), ("broken", "{ outputs = 5 ")]);
        let done = Export::Picture(job)
            .export(&Interrupt::default(), None)
            .unwrap();
        let pixels = image::open(&done.file).unwrap().into_rgba8().into_raw();
        assert_eq!(pixels, [1, 2, 3, 4]);
        assert_eq!(done.warnings[0].card.as_deref(), Some("paint"));
        assert_eq!(done.warnings[1].card.as_deref(), Some("broken"));
        assert!(done.said().starts_with("Saved a.png.\nPaint: Old paint."));
    }

    #[test]
    fn an_export_keeps_going_after_an_execute_error() {
        let paint =
            "{ static meta = { name: 'Paint' }; static test = 'out image:texture'; execute() {
            if (performance.now() > 2.5) throw Error('No paint left');
            return { image: { width: 2, height: 2, data: new Uint8Array(16).fill(255) } }; } }";
        let (folder, mut job) = job(&[("paint", paint)]);
        (job.file, job.frames, job.fps) = (folder.path().join("a.mp4"), 0..5, 1000.into());
        job.graph.ticks = 1000;
        fs::write(&job.file, "older").unwrap();
        fs::write(folder.path().join("a unfinished.mp4"), "first try").unwrap();
        job.taken = Taken::Replace;
        let done = Export::Picture(job)
            .export(&Interrupt::default(), None)
            .unwrap();
        assert!(done.said().contains("No paint left"));
        assert_eq!(done.file, folder.path().join("a.mp4"));
        assert!(fs::metadata(done.file).unwrap().len() > 5);
        assert_eq!(
            fs::read(folder.path().join("a unfinished.mp4")).unwrap(),
            b"first try"
        );
    }

    #[test]
    fn a_film_never_gets_lost_nor_covers_a_file_that_came_while_it_was_made() {
        for taken in [Taken::Next, Taken::Refuse, Taken::Replace] {
            let paint =
                "{ static meta = { name: 'Paint' }; static test = 'out image:texture'; execute() { performance.now();
                process.getBuiltinModule('fs').mkdirSync('a.mp4/b', { recursive: true });
                return { image: { width: 2, height: 2, data: new Uint8Array(16).fill(255) } }; } }";
            let (folder, mut job) = job(&[("paint", paint)]);
            (job.file, job.frames, job.taken) = (folder.path().join("a.mp4"), 0..5, taken.clone());
            let made = Export::Picture(job).export(&Interrupt::default(), None);
            let said = made.map_or_else(|error| error.to_string(), |done| done.said());
            let kept = folder.path().join("a 2.mp4");
            let told = match taken {
                Taken::Next => "Saved a 2.mp4.".to_owned(),
                _ => format!("The film is saved as {}.", kept.display()),
            };
            assert!(said.ends_with(&told), "{said}");
            assert!(folder.path().join("a.mp4/b").is_dir());
            assert!(fs::metadata(kept).unwrap().len() > 0);
        }
    }

    #[test]
    fn a_stopped_export_ends_an_engine_that_waits_without_end() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let there = server.local_addr().unwrap();
        let stuck = format!(
            "{{ static test = 'out image:texture';
                async execute() {{
                    try {{ await fetch('http://{there}', {{ signal: signal() }}); }}
                    finally {{ await Bun.sleep(30); write('closed', 'done'); }}
                    return undefined;
                }} }}"
        );
        let (folder, job) = job(&[("stuck", &stuck)]);
        let stop = Interrupt::default();
        let ends = stop.clone();
        let made = thread::spawn(move || {
            Export::Picture(job)
                .export(&stop, None)
                .unwrap_err()
                .to_string()
        });
        let (mut engine, _) = server.accept().unwrap();
        ends.end();
        engine.set_nonblocking(true).unwrap();
        until(|| {
            matches!(
                engine.read(&mut [0; 4096]).map_err(|e| e.kind()),
                Ok(0) | Err(io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted)
            )
        });
        assert!(made.join().unwrap().starts_with("This was stopped"));
        until(|| fs::read_to_string(folder.path().join("closed")).is_ok_and(|text| text == "done"));
        assert!(!folder.path().join("a.png").exists());
    }
}
