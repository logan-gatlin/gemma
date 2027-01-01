pub mod browser;
use crate::{
    editor::{self, amount, blank},
    export::{Setting, Trouble, closed, plainly, read_frame, select, taken},
    glsl::{Noted, words},
    saving::Failure,
};
use gemma::{
    CORE, Endpoint, Engine, Graph, Interfaces, Interrupt, Kit, Project, Shape, bun_command,
    embedded_prelude, libraries, project::linked, signatures::NodeSignature, toolkit,
    words::moment,
};
use gemma_shared::{Real as _, Sequence, Stamp};
use image::{
    ExtendedColorType, ImageEncoder as _, codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::{json, value::RawValue};
use sha2::{Digest as _, Sha256};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

const USAGE: &str = "Usage: gemma page PROJECT[#NODE.PORT]... FOLDER [--setup NAME] [--arg NODE.KEY=JSON] [--set NODE.KEY=JSON] [--at SECONDS] [--force]";
const WIDEST: u32 = 1920;
const BLOCK: usize = 16;
const FPS: u32 = 60;
pub const SCREEN: &str = "@gemma/graphics#screen";
const BARE: &str = "There is no picture in this project.";
const STILL: &str = "Browsers without WebGPU show the still picture. ";
const LATER: &str = "Browsers without WebGPU may change to the still picture later. ";
const GUIDE: &str = "gemma.js";
const CHANGED: &str = "The files changed during the export.";
const ELEMENT: &str = "gemma-scene";
pub const WHOLE: &str = "scene";
const READY: &str = "ready";

enum View {
    Photo(Option<Still>, Vec<gemma::Kept>),
    At(Duration),
}

struct Subject {
    name: String,
    root: PathBuf,
    graph: Graph,
    from: Option<Endpoint>,
    view: View,
}

#[derive(Serialize, Deserialize)]
pub struct Job {
    pub root: PathBuf,
    pub graph: Graph,
    pub from: Endpoint,
    pub to: PathBuf,
    pub still: Option<Still>,
    pub kept: Vec<gemma::Kept>,
}

#[derive(Serialize, Deserialize)]
pub enum News {
    Ready { size: u64, notes: Vec<Trouble> },
    Failed(Trouble),
}

#[derive(Serialize)]
struct Scene {
    name: String,
    root: PathBuf,
    kinds: IndexMap<String, usize>,
    signatures: IndexMap<String, NodeSignature>,
    live: Vec<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    away: Option<Vec<String>>,
    shown: (String, String),
    recorded: BTreeMap<String, PathBuf>,
    kept: Vec<gemma::Kept>,
    still: Option<Still>,
    #[serde(skip)]
    names: BTreeMap<String, String>,
    #[serde(skip)]
    notes: Vec<Trouble>,
}

#[derive(Serialize, Deserialize)]
pub struct Still {
    size: (u32, u32),
    colors: PathBuf,
    cover: Option<PathBuf>,
}

#[derive(Serialize)]
struct Order<'a> {
    program: PathBuf,
    sources: PathBuf,
    libraries: &'a Path,
    linked: Option<PathBuf>,
    out: PathBuf,
    prelude: &'a str,
    files: IndexSet<PathBuf>,
    scenes: &'a [Scene],
}

#[derive(Deserialize)]
struct Made {
    sizes: Vec<(String, u64)>,
    faults: BTreeMap<String, Vec<(String, String)>>,
    lacks: BTreeMap<String, Vec<(String, String)>>,
    plains: BTreeMap<String, Noted>,
    broken: BTreeMap<String, String>,
    unfit: Vec<String>,
}

fn unfit(node: &str, port: &str) -> Failure {
    format!("{node}.{port} is not a picture.").into()
}

fn drawn<'a>(interfaces: &'a Interfaces, node: &str) -> Option<&'a String> {
    let mut outputs = interfaces.get(node)?.outputs.iter();
    let drawn = outputs.find(|(_, shape)| shape.is_picture());
    drawn.map(|(port, _)| port)
}

pub fn picture(graph: &Graph, interfaces: &Interfaces) -> Result<Option<Endpoint>, Failure> {
    let routes = graph.routes()?;
    let screen = graph.connections.iter().find_map(|wire| {
        let node = graph.nodes.iter().find(|node| node.id == wire.to.node)?;
        let from = routes.source(&wire.from).filter(|_| node.kind == SCREEN)?;
        let shape = interfaces.get(&from.node)?.outputs.get(&from.port)?;
        shape.may_be_picture().then(|| from.clone())
    });
    if screen.is_some() {
        return Ok(screen);
    }
    let mut best = None;
    for node in &graph.nodes {
        if let Some(port) = drawn(interfaces, &node.id) {
            let behind = graph.feeding(interfaces, [&*node.id])?.len();
            if best.as_ref().is_none_or(|(most, _)| behind > *most) {
                let (node, port) = (node.id.clone(), port.clone());
                best = Some((behind, Endpoint { node, port }));
            }
        }
    }
    Ok(best.map(|(_, from)| from))
}

type Recorded = BTreeMap<String, PathBuf>;

fn record(
    engine: &mut Engine,
    graph: &Graph,
    folder: &Path,
) -> Result<(Recorded, Vec<Trouble>), Failure> {
    let ahead = |node: &gemma::Node| {
        let port = engine
            .metadata(&node.kind)
            .and_then(|kind| kind.ahead.as_ref());
        let mut wires = graph.connections.iter();
        port.is_some_and(|port| wires.any(|wire| wire.to.node == node.id && wire.to.port == *port))
    };
    let (mut recorded, mut notes) = (Recorded::new(), vec![]);
    if !graph.nodes.iter().any(ahead) {
        return Ok((recorded, notes));
    }
    let made = engine.compile_loosely(graph);
    let made = made.and_then(|mut plan| plan.recordings());
    let title = |id: &str| {
        let node = graph.nodes.iter().find(|node| node.id == id);
        let name = node.and_then(|node| engine.name(&node.kind));
        name.unwrap_or(id).to_owned()
    };
    match made {
        Err(error) => notes.push(Trouble {
            card: None,
            text: format!("Nothing could be worked out beforehand. {error}"),
        }),
        Ok(made) => {
            for (id, taken) in made {
                match taken {
                    Ok(bytes) => {
                        let file = folder.join(fs::read_dir(folder)?.count().to_string());
                        fs::write(&file, bytes)?;
                        recorded.insert(id, file);
                    }
                    Err((by, Some(fault))) => {
                        let (own, other) = (title(&id), title(&by));
                        notes.push(Trouble {
                            card: Some(by),
                            text: format!("{own} is not worked out beforehand, because {other} failed. {fault}"),
                        });
                    }
                    Err((moves, None)) => {
                        let (own, other) = (title(&id), title(&moves));
                        notes.push(Trouble {
                            card: Some(id),
                            text: format!("{own} is worked out in the page, forward only, because {other} keeps changing what goes in. With fixed values, such as in two {own} with a Switch behind them, it is worked out beforehand."),
                        });
                    }
                }
            }
        }
    }
    Ok((recorded, notes))
}

fn shown(light: f32) -> f32 {
    if light <= 0.003_130_8 {
        12.92 * light
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    }
}

fn light(shown: u8) -> f32 {
    let shown = f32::from(shown) / 255.;
    if shown <= 0.040_45 {
        shown / 12.92
    } else {
        ((shown + 0.055) / 1.055).powf(2.4)
    }
}

fn hung(&[r, g, b, cover]: &[u8; 4]) -> u8 {
    if cover == 0 || cover == 255 {
        return cover;
    }
    let cover = f32::from(cover) / 255.;
    let bright = shown(0.2126 * light(r) + 0.7152 * light(g) + 0.0722 * light(b));
    let (dark, pale) = (1. - shown(1. - cover), shown(cover));
    (255. * (dark + (pale - dark) * bright)).round() as u8
}

fn fill(colors: &mut [u8], cover: &[u8], width: usize) {
    for left in (0..width).step_by(BLOCK) {
        for rows in colors
            .chunks_mut(3 * width * BLOCK)
            .zip(cover.chunks(width * BLOCK))
        {
            let (colors, cover) = rows;
            let spots =
                (0..cover.len()).filter(|spot| (left..left + BLOCK).contains(&(spot % width)));
            let shown: u64 = spots.clone().map(|spot| u64::from(cover[spot])).sum();
            if shown == 0 {
                continue;
            }
            for part in 0..3 {
                let share =
                    |spot: usize| u64::from(cover[spot]) * u64::from(colors[3 * spot + part]);
                let mean = (spots.clone().map(share).sum::<u64>() / shown) as u8;
                for spot in spots.clone().filter(|spot| cover[*spot] == 0) {
                    colors[3 * spot + part] = mean;
                }
            }
        }
    }
}

fn jpeg(
    file: &Path,
    pixels: &[u8],
    size: (u32, u32),
    kind: ExtendedColorType,
) -> Result<(), Failure> {
    let paper = fs::File::create_new(file)?;
    JpegEncoder::new_with_quality(paper, 85).write_image(pixels, size.0, size.1, kind)?;
    Ok(())
}

pub fn cached(inventory: gemma::Inventory) -> Vec<gemma::Kept> {
    let Some(folder) = dirs::cache_dir().map(|dir| dir.join("gemma/kept")) else {
        return vec![];
    };
    let mut kept = inventory.kept;
    kept.retain(|(_, path, _)| path.parent() == Some(&folder));
    kept.sort_by(|(a, _, x), (b, _, y)| y.cmp(x).then_with(|| a.cmp(b)));
    kept
}

fn at_time(
    engine: &mut Engine,
    graph: &Graph,
    from: &Endpoint,
    at: Duration,
    folder: &Path,
    notes: &mut Vec<Trouble>,
    kept: &mut Vec<gemma::Kept>,
) -> Result<Still, Failure> {
    let mut plan = engine.compile_loosely(graph)?;
    plan.export_only(from, FPS)?;
    let values = plan.run_at(at)?;
    *kept = cached(plan.inventory()?);
    let place = format!("at {}", moment(at.as_secs_f64()));
    let shot = read_frame(&mut plan, from, &values, &place, None)?;
    plan.finish()?;
    notes.extend(plan.warned().into_iter().map(|(id, text)| Trouble {
        card: Some(id),
        text,
    }));
    let paper = image::RgbaImage::from_raw(shot.width, shot.height, shot.pixels);
    let own = tempfile::tempdir_in(folder)?.keep();
    still_of(paper.ok_or(BARE)?.into(), &own)
}

pub fn still_of(mut paper: image::DynamicImage, own: &Path) -> Result<Still, Failure> {
    if paper.width().max(paper.height()) > WIDEST {
        paper = paper.resize(WIDEST, WIDEST, FilterType::CatmullRom);
    }
    let size = (paper.width(), paper.height());
    let pixels = paper.into_rgba8().into_raw();
    let pixels = pixels.as_chunks::<4>().0;
    let mut colors: Vec<_> = pixels.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect();
    let cover: Vec<_> = pixels.iter().map(hung).collect();
    let covered = cover
        .iter()
        .any(|cover| *cover < 255)
        .then(|| own.join("cover"));
    if let Some(file) = &covered {
        fill(&mut colors, &cover, size.0 as usize);
        jpeg(file, &cover, size, ExtendedColorType::L8)?;
    }
    let still = Still {
        size,
        colors: own.join("colors"),
        cover: covered,
    };
    jpeg(&still.colors, &colors, size, ExtendedColorType::Rgb8)?;
    Ok(still)
}

const REQUEST: &str = "@gemma/data#request";

pub fn program_warning(graph: &Graph) -> Option<&'static str> {
    graph
        .wired(REQUEST, "headers")
        .then_some("Anyone with this program can read the headers sent by Request.")
}

fn scene(
    subject: Subject,
    files: &mut IndexSet<PathBuf>,
    folder: &Path,
    stop: &Interrupt,
) -> Result<Scene, Failure> {
    let Subject {
        name,
        root,
        mut graph,
        from,
        view,
    } = subject;
    let mut requests = IndexSet::new();
    for node in graph.nodes.iter_mut().filter(|node| node.kind == REQUEST) {
        node.args.clear();
        node.config.clear();
        requests.insert(node.id.clone());
    }
    graph
        .connections
        .retain(|wire| !requests.contains(&wire.to.node));
    let project = Project::open(&root)?;
    let mut engine = Engine::under(stop, &root)?;
    let selected = select(
        &project,
        &mut engine,
        &graph,
        from.as_ref().map(|from| from.node.as_str()),
    )?;
    let mut graph = selected.graph;
    let routes = graph.routes()?;
    let wired: IndexSet<_> = graph
        .connections
        .iter()
        .filter(|wire| routes.source(&wire.from).is_some())
        .map(|wire| (&wire.to.node, &wire.to.port))
        .collect();
    for node in &mut graph.nodes {
        node.config
            .retain(|port, _| !wired.contains(&(&node.member.id, port)));
    }
    let (interfaces, plan) = engine.recorded(&graph)?;
    let mut from = match from {
        Some(from) => from,
        None => picture(&graph, &interfaces)?.ok_or(BARE)?,
    };
    let mut notes = selected.warnings;
    for id in requests {
        notes.push(Trouble {
            card: Some(id),
            text: "Request sends nothing on a web page. Its reply stays on this computer.".into(),
        });
    }
    for node in &graph.nodes {
        let kind = engine.metadata(&node.kind);
        if !kind.is_some_and(|kind| kind.downloads) {
            continue;
        }
        let why = "A web page can't use its downloaded models yet.";
        let title = engine.name(&node.kind).unwrap_or(&node.id);
        notes.push(Trouble {
            card: Some(node.id.clone()),
            text: format!("{title}: {why}"),
        });
    }
    let mut kinds = IndexMap::new();
    let mut signatures = IndexMap::new();
    for node in &graph.nodes {
        let file = project.nodes[&node.kind].real()?;
        kinds.insert(node.kind.clone(), files.insert_full(file).0);
        signatures.entry(node.kind.clone()).or_insert_with(|| {
            let mut data = (*interfaces[&node.id].signature).clone();
            for port in [
                &mut data.args,
                &mut data.fields,
                &mut data.inputs,
                &mut data.outputs,
            ]
            .into_iter()
            .flat_map(|ports| ports.values_mut())
            {
                port.help = None;
                port.label = None;
            }
            data
        });
    }
    if from.port.is_empty() {
        let mut outputs = interfaces[&from.node].outputs.iter();
        let unsure = || Some(outputs.find(|(_, shape)| shape.may_be_picture())?.0);
        from.port = drawn(&interfaces, &from.node)
            .or_else(unsure)
            .ok_or_else(|| format!("{} gives no picture.", from.node))?
            .clone();
    }
    let shape = interfaces[&from.node].outputs.get(&from.port);
    if !shape.is_some_and(Shape::may_be_picture) {
        return Err(unfit(&from.node, &from.port));
    }
    let (recorded, more) = record(&mut engine, &graph, folder)?;
    notes.extend(more);
    let mut kept = vec![];
    let still = match view {
        View::Photo(still, chosen) => {
            kept = chosen;
            still.ok_or_else(|| "The node shows no picture now.".into())
        }
        View::At(at) => at_time(
            &mut engine,
            &graph,
            &from,
            at,
            folder,
            &mut notes,
            &mut kept,
        ),
    };
    let still = still.inspect_err(|error| {
        notes.push(Trouble {
            card: None,
            text: format!("There is no still picture. {error}"),
        });
    });
    let title = |node: &gemma::Node| {
        let title = node.name.as_deref().or_else(|| engine.name(&node.kind))?;
        Some((node.id.clone(), title.to_owned()))
    };
    let names: BTreeMap<_, _> = graph.nodes.iter().filter_map(title).collect();
    let live = serde_json::from_slice::<Vec<_>>(&plan)?.split_off(1);
    for (node, spec) in &interfaces {
        for error in spec.misfits.values() {
            let title = names.get(node).unwrap_or(node);
            let said = error.to_string();
            let said = said.strip_prefix(&format!("{node}: ")).unwrap_or(&said);
            notes.push(Trouble {
                card: Some(node.clone()),
                text: format!("{title}: {}", closed(said)),
            });
        }
    }
    Ok(Scene {
        name,
        root,
        kinds,
        signatures,
        live,
        away: None,
        shown: (from.node, from.port),
        recorded,
        kept,
        still: still.ok(),
        notes,
        names,
    })
}

fn pack(order: &Order<'_>, kit: &Kit, folder: &Path) -> Result<Made, Failure> {
    for (place, texts) in [("page", &kit.page), ("src", &kit.engine)] {
        fs::create_dir_all(folder.join(place))?;
        for (name, text) in texts {
            fs::write(folder.join(place).join(format!("{name}.ts")), text)?;
        }
    }
    for (name, place) in CORE {
        let place = folder.join(place);
        fs::create_dir_all(place.parent().unwrap())?;
        fs::write(place, &kit.engine[name])?;
    }
    fs::write(folder.join("src/ui.ts"), toolkit())?;
    fs::write(
        folder.join("src/marks.ts"),
        include_str!("../ui/marks.ts").to_owned()
            + "\nexport default () => ({ gp: marks, kit: { roundUp } });",
    )?;
    let keys = include_str!("../page/keys.json");
    fs::write(folder.join("page/keys.json"), keys)?;
    let decoders: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/decoders.rs"));
    for (name, bytes) in decoders {
        fs::write(folder.join(format!("page/{name}.bin")), bytes)?;
    }
    let mut packer = bun_command()
        .current_dir(folder)
        .arg(folder.join("page/pack.ts"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let told = serde_json::to_writer(packer.stdin.take().unwrap(), order);
    let packed = packer.wait_with_output()?;
    if !packed.status.success() {
        return Err(String::from_utf8_lossy(&packed.stderr).trim().into());
    }
    told?;
    Ok(serde_json::from_slice(&packed.stdout)?)
}

fn make(
    subjects: Vec<Subject>,
    folder: &Path,
    stop: &Interrupt,
) -> Result<(u64, Vec<Scene>), Failure> {
    let mut files = IndexSet::new();
    let linked = subjects.iter().find_map(|subject| linked(&subject.root));
    let scenes: Result<Vec<_>, _> = subjects
        .into_iter()
        .map(|subject| scene(subject, &mut files, folder, stop))
        .collect();
    let mut scenes = scenes?;
    let out = folder.join(READY);
    let order = Order {
        program: std::env::current_exe()?,
        sources: folder.real()?.join("src"),
        libraries: libraries().ok_or("The libraries of Gemma are missing.")?,
        linked,
        out: out.clone(),
        prelude: embedded_prelude(),
        files,
        scenes: &scenes,
    };
    let mut made = pack(&order, Kit::shipped(), folder)?;
    for scene in &mut scenes {
        if made.unfit.contains(&scene.name) {
            return Err(unfit(&scene.shown.0, &scene.shown.1));
        }
        let faults = made.faults.remove(&scene.name).unwrap_or_default();
        let lacks = made.lacks.remove(&scene.name).unwrap_or_default();
        let whole = lacks.is_empty();
        let faults = faults.into_iter().map(|own| (own, ""));
        for ((node, said), before) in faults.chain(lacks.into_iter().map(|own| (own, STILL))) {
            let title = scene.names.get(&node).unwrap_or(&node);
            let text = format!("{before}{title}: {}", closed(&said));
            let card = Some(node);
            scene.notes.push(Trouble { card, text });
        }
        let words = match words(&made.plains[&scene.name]) {
            _ if !whole => json!(null),
            Ok((words, mut lost)) => {
                let broke = made.broken.remove(&scene.name);
                lost.extend(broke.map(|said| format!("The trial run broke off: {said}")));
                for fault in lost {
                    let text = format!("{LATER}{fault}");
                    scene.notes.push(Trouble { card: None, text });
                }
                let text = serde_json::to_string(&words)?;
                let name = format!("words-{}.json", mark(&text));
                fs::write(out.join(&name), &text)?;
                made.sizes.push((name.clone(), text.len() as u64));
                json!(name)
            }
            Err(fault) => {
                scene.notes.push(Trouble {
                    card: None,
                    text: format!("{STILL}{fault}"),
                });
                json!(null)
            }
        };
        let file = out.join(&scene.name).with_added_extension("json");
        let plan = fs::read_to_string(&file)?;
        fs::write(&file, plan.replacen("\"$words\"", &words.to_string(), 1))?;
    }
    Ok((made.sizes.iter().map(|(_, size)| size).sum(), scenes))
}

fn guided(folder: &Path) -> io::Result<()> {
    use io::ErrorKind::{NotADirectory, NotFound};
    let path = folder.join(GUIDE);
    if fs::symlink_metadata(&path).is_ok_and(|data| !data.is_file()) {
        return Err(io::Error::other(foreign(GUIDE)));
    }
    let own = |(head, code): (&str, &str)| head == format!("\"Gemma {}\";", mark(code));
    let reason = match fs::read_to_string(path) {
        Ok(text) if text.split_once('\n').is_some_and(own) => return Ok(()),
        Err(error) if matches!(error.kind(), NotFound | NotADirectory) => return Ok(()),
        Ok(_) => foreign(GUIDE),
        Err(error) => {
            let error = editor::plain(error);
            format!("The {GUIDE} in this folder can't be read. {error}")
        }
    };
    Err(io::Error::other(reason))
}

fn foreign(name: &str) -> String {
    format!("There is another {name} in this folder.")
}

fn same(one: &Path, other: &Path) -> bool {
    let size = |path| {
        fs::symlink_metadata(path)
            .ok()
            .filter(|data| data.is_file())
            .map(|data| data.len())
    };
    let read = |path| fs::read(path).ok();
    size(one) == size(other) && read(one).is_some_and(|text| read(other) == Some(text))
}

fn mark(text: impl AsRef<[u8]>) -> String {
    let mark = Sha256::digest(text);
    let mark = mark.iter().take(5);
    mark.map(|byte| format!("{byte:02x}")).collect()
}

fn there(path: &Path) -> io::Result<Option<Stamp>> {
    match Stamp::entry(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Ok(_) if path.is_dir() => Err(io::ErrorKind::IsADirectory.into()),
        stamp => stamp.map(Some),
    }
}

pub struct Files {
    out: PathBuf,
    goals: Vec<(PathBuf, PathBuf, Option<Stamp>)>,
    same: Vec<(PathBuf, Stamp)>,
}

pub fn files<'a>(
    made: &Path,
    names: impl IntoIterator<Item = (&'a str, &'a str)>,
    out: &Path,
) -> io::Result<Files> {
    let ready = made.join(READY);
    let names: BTreeMap<_, _> = names.into_iter().collect();
    let mut files = vec![];
    for entry in fs::read_dir(&ready)? {
        let path = entry?.path();
        let stem = path.file_stem().and_then(|stem| stem.to_str());
        let name = stem.and_then(|stem| names.get(stem));
        let (order, goal) = match (name, path.extension().and_then(|end| end.to_str())) {
            (Some(name), Some("svg")) => (1, out.join(format!("{name}.svg"))),
            (Some(name), Some("json")) => (2, out.join(format!("{name}.json"))),
            _ if path.ends_with(GUIDE) => (3, out.join(GUIDE)),
            _ => (0, out.join(path.file_name().unwrap())),
        };
        files.push((order, path, goal));
    }
    files.sort();
    let mut goals = vec![];
    let mut kept = vec![];
    for (order, path, goal) in files {
        let stamp = there(&goal)?;
        if let Some(stamp) = &stamp
            && same(&path, &goal)
        {
            kept.push((goal, stamp.clone()));
            continue;
        }
        if stamp.is_some() && order == 0 {
            let name = goal.file_name().unwrap().to_string_lossy();
            return Err(io::Error::other(foreign(&name)));
        }
        goals.push((path, goal, stamp));
    }
    guided(out)?;
    Ok(Files {
        out: out.to_owned(),
        goals,
        same: kept,
    })
}

impl Files {
    pub fn current(&self) -> io::Result<bool> {
        for (_, goal, stamp) in &self.goals {
            if there(goal)? != *stamp {
                return Ok(false);
            }
        }
        for (goal, stamp) in &self.same {
            if there(goal)?.as_ref() != Some(stamp) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn found(&self) -> Vec<(PathBuf, Stamp)> {
        self.goals
            .iter()
            .filter_map(|(_, goal, stamp)| Some((goal.clone(), stamp.clone()?)))
            .collect()
    }

    pub fn place(
        self,
        agreed: &[(PathBuf, Stamp)],
        held: impl Fn() -> io::Result<()>,
    ) -> io::Result<Vec<String>> {
        held()?;
        if self.found().iter().any(|file| !agreed.contains(file)) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let mut drafts = Sequence::default();
        for (path, goal, stamp) in &self.goals {
            drafts.stage(
                blank(&self.out)?,
                &fs::read(path)?,
                goal.clone(),
                stamp.clone(),
            )?;
        }
        let mut notes = vec![];
        let drafts = drafts.finish()?;
        held()?;
        if !self.current()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        for (_, saved) in drafts {
            match saved {
                Ok(note) => notes.extend(note),
                Err(error) if notes.is_empty() => return Err(error),
                Err(error) => {
                    notes.push(editor::plain(error).to_string());
                    return Err(io::Error::other(notes.join("\n")));
                }
            }
        }
        Ok(notes)
    }
}

pub fn lines<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let plain = |sign: char| sign.is_alphanumeric() || "-_.~".contains(sign);
    let mut lines = format!("<script type=\"module\" src=\"{GUIDE}\"></script>\n");
    for name in names {
        let signs = name.chars().map(|sign| {
            let bytes = sign.to_string().into_bytes();
            let coded = || bytes.iter().map(|byte| format!("%{byte:02X}")).collect();
            if plain(sign) {
                sign.to_string()
            } else {
                coded()
            }
        });
        let name: String = signs.collect();
        lines += &format!("<{ELEMENT} src=\"{name}.json\"></{ELEMENT}>\n");
    }
    lines
}

fn subject(word: &str, at: Duration, setup: Option<&str>) -> Result<Subject, Failure> {
    let (path, asked) = match word.rsplit_once('#') {
        Some((path, asked)) if !Path::new(word).exists() => (path, Some(asked)),
        _ => (word, None),
    };
    let (file, root, graph) = editor::load_project(path.into(), setup)?;
    let mut name = editor::project_name(&file);
    let from = asked.map(|asked| {
        let (node, port) = asked.split_once('.').unwrap_or((asked, ""));
        Endpoint {
            node: node.to_owned(),
            port: port.to_owned(),
        }
    });
    if let Some(Endpoint { node, .. }) = &from {
        if !graph.nodes.iter().any(|own| own.id == *node) {
            return Err(format!("There is no {node} in {name}.").into());
        }
        name = format!("{name}-{node}");
    }
    Ok(Subject {
        name,
        root,
        graph,
        from,
        view: View::At(at),
    })
}

#[derive(Default)]
struct Wish {
    setup: Option<String>,
    overrides: Vec<(Setting, bool)>,
    at: Duration,
}

fn export(projects: &[String], out: &Path, wish: &Wish, replace: bool) -> Result<(), Failure> {
    let subjects = projects
        .iter()
        .map(|word| subject(word, wish.at, wish.setup.as_deref()));
    let mut subjects = subjects.collect::<Result<Vec<_>, _>>()?;
    for (setting, argument) in &wish.overrides {
        let mut filled = false;
        for subject in &mut subjects {
            filled |= setting.fill(&mut subject.graph, *argument);
        }
        if !filled {
            return Err(setting.lost().into());
        }
    }
    let mut names = IndexSet::new();
    for subject in &subjects {
        if !names.insert(subject.name.clone()) {
            return Err(format!("Two of the scenes are called {}.", subject.name).into());
        }
    }
    guided(out)?;
    let own = |name| ["json", "svg"].map(|end| out.join(name).with_added_extension(end));
    let guide = out.join(GUIDE);
    let mut agreed = vec![];
    for path in names.iter().flat_map(own).chain([guide.clone()]) {
        if let Some(stamp) = there(&path)? {
            if replace {
                agreed.push((path, stamp));
            } else if path != guide {
                return Err(taken(&path).into());
            }
        }
    }
    let folder = tempfile::tempdir()?;
    let (_, scenes) = make(subjects, folder.path(), &Interrupt::default())?;
    for scene in &scenes {
        for note in &scene.notes {
            println!("{}: {note}", scene.name);
        }
    }
    fs::create_dir_all(out)?;
    let scenes_to_write = names.iter().map(|name| (name.as_str(), name.as_str()));
    let batch = files(folder.path(), scenes_to_write, out)?;
    let notes = batch.place(&agreed, || Ok(())).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            return io::Error::other(if replace {
                CHANGED.into()
            } else {
                taken(&guide)
            });
        }
        error
    })?;
    let mut files = fs::read_dir(folder.path().join(READY))?.collect::<Result<Vec<_>, _>>()?;
    files.sort_by_key(fs::DirEntry::file_name);
    for file in files {
        let name = file.file_name();
        println!("{:>10}  {}", amount(file.metadata()?.len()), name.display());
    }
    for note in notes {
        println!("{note}");
    }
    print!("\n{}", lines(names.iter().map(|name| &**name)));
    Ok(())
}

fn run(mut words: impl Iterator<Item = String>, setup: Option<&str>) -> Result<(), Failure> {
    let (mut wish, mut force, mut places) = (Wish::default(), false, vec![]);
    wish.setup = setup.map(str::to_owned);
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(USAGE);
        match &*word {
            "--force" => force = true,
            "--arg" | "--set" => wish.overrides.push((value()?.parse()?, word == "--arg")),
            "--at" => wish.at = Duration::try_from_secs_f64(value()?.parse()?)?,
            _ if word.starts_with("--") => return Err(USAGE.into()),
            _ => places.push(word),
        }
    }
    let Some(out) = places.pop().filter(|_| !places.is_empty()) else {
        return Err(USAGE.into());
    };
    export(&places, Path::new(&out), &wish, force)
}

pub fn command(words: impl Iterator<Item = String>, setup: Option<&str>) -> i32 {
    let mut words = words.peekable();
    if words.next_if(|word| word == "-").is_some() {
        let work = |job: Job, stop: &Interrupt| {
            let subject = Subject {
                name: WHOLE.into(),
                root: job.root,
                graph: job.graph,
                from: Some(job.from),
                view: View::Photo(job.still, job.kept),
            };
            let (size, scenes) = make(vec![subject], &job.to, stop)?;
            let notes = scenes.into_iter().flat_map(|scene| scene.notes);
            let notes = notes.collect();
            Ok(News::Ready { size, notes })
        };
        editor::serve(work, News::Failed);
        return 0;
    }
    let Err(error) = run(words, setup) else {
        return 0;
    };
    eprintln!("gemma page: {}", plainly(error).text);
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_plays_every_sample_across_ticks_and_after_a_hole() {
        let check = r#"
            import assert from "node:assert/strict";
            let player;
            globalThis.currentFrame = 0;
            globalThis.AudioWorkletProcessor = class { port = {} };
            globalThis.registerProcessor = (_, Player) => player = new Player({ processorOptions: { hz: 120 } });
            await import("./page/worklet.ts");
            const port = { postMessage() {} };
            player.port.onmessage({ data: port });
            const play = (start, data) => port.onmessage({ data: {
                streams: [{ group: "", device: "", start: start / 48000, end: (start + data.length / 2) / 48000 }],
                blocks: [data],
            } });
            const samples = Float32Array.from({length: 1600}, (_, i) => (i % 2 ? -1 : 1) * (1 + (i >> 1)) / 1024);
            for (const start of [0, 800]) {
                play(start, samples.slice(0, 778));
                play(start + 389, samples.slice(778));
                const heard = [];
                for (const n of [128, 64, 479, 193, 1024]) {
                    const l = new Float32Array(n), r = new Float32Array(n);
                    player.process([], [[l, r]]);
                    for (let i = 0; i < n; i++) heard.push(l[i], r[i]);
                    globalThis.currentFrame += n;
                }
                const at = heard.indexOf(samples[0]);
                assert(at > 192 && heard[at - 2] > 0 && heard[at - 2] < samples[0]);
                assert.deepEqual(heard.slice(at, at + samples.length), [...samples]);
                assert(heard[at + samples.length] > 0 && heard.slice(at + samples.length + 192).every(n => n === 0));
            }
            play(48000, new Float32Array(800).fill(0.5));
            play(0, new Float32Array(800).fill(0.25));
            const output = new Float32Array(1600);
            player.process([], [[output, new Float32Array(output.length)]]);
            assert.equal(Math.max(...output), 0.25);
            const late = 25920;
            globalThis.currentFrame += late;
            play(400, new Float32Array(late * 2).fill(0.5));
            output.fill(0);
            player.process([], [[output, new Float32Array(output.length)]]);
            assert.equal(output.indexOf(0.5), 96);
            assert.equal(output.lastIndexOf(0.5), 1039);
            for (const drift of [-300, 300]) {
                globalThis.currentFrame += 48000;
                const start = currentFrame;
                let from = 0, last = 0;
                for (let i = 0; i < 105; i++) {
                    if (i <= 100) {
                        const to = currentFrame - start + 400 + (i ? drift : 0);
                        play(from, new Float32Array((to - from) * 2).fill(0.5));
                        from = to;
                    }
                    const left = new Float32Array(512);
                    player.process([], [[left, new Float32Array(512)]]);
                    for (const value of left) {
                        assert(Math.abs(value - last) < 0.006);
                        last = value;
                    }
                    globalThis.currentFrame += 512;
                }
                assert.equal(last, 0);
            }
        "#;
        assert!(
            bun_command()
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .args(["-e", check])
                .status()
                .unwrap()
                .success()
        );
    }

    #[test]
    fn a_sound_file_is_asked_only_for_what_its_playing_positions_want() {
        let check = r#"
            import assert from "node:assert/strict";
            const { library } = await import("./page/reader.ts");
            const files = seat => Object.fromEntries(Array.from({ length: 60 }, (_, i) => ["n" + i, ["f" + i, ...seat]]));
            const played = files([0, 1]), rested = files([]), track = { rate: 48000, frames: 64, seconds: 22, chunk: 1, guard: 1 };
            const tracks = Object.fromEntries(["x", "y", "z", ...Object.values(played).map(([file]) => file)].map(file => [file, track]));
            for (const [name, ticks, at, expected, silent] of [
                ["a refused place beside another", 100, i => ({ a: ["x", 10, 11], b: ["x", 40 + (i / 40 | 0), 41 + (i / 40 | 0)] }), { x10: [0, 250, 760], x40: [0], x41: [0], x42: [400], x43: [800] }, "a"],
                ["one place in two nodes", 60, () => ({ a: ["x", 10, 11], b: ["x", 10, 11] }), { x10: [0, 0, 250] }, "ab"],
                ["to and fro", 100, i => ({ a: i % 2 ? ["x", 10, 11] : ["x", 40, 41] }), { x40: [0], x41: [0], x10: [10, 270, 790] }, "a"],
                ["one stops and one is deleted", 100, i => i < 5 ? { a: ["x", 10, 11], b: ["y", 10, 11] } : { a: ["x"] }, { x10: [0], y10: [0] }, ""],
                ["one rests in the plan", 500, i => ({ a: i > 0 && i < 450 ? null : ["x", 10, 11] }), { x10: [0, 250, 760, 1770, 4500, 4750] }, "a"],
                ["a late answer for a place already passed", 100, i => ({ a: ["x", i < 20 ? 10 : i < 40 ? 50 : 60, 61] }), { x10: [0], x50: [250], x60: [750], x61: [1250] }, ""],
                ["no answer beside others", 120, i => ({ a: ["x", 20, 21], b: ["y", 20, 21], c: ["z", i / 30 | 0, 1 + (i / 30 | 0)] }), { x20: [0, 20500], y20: [10000, 30650], z0: [20000], z1: [20000], z2: [20300], z3: [40650], z4: [40650] }, "ab"],
                ["more than the limit plays", 30, () => played, 120, ""],
                ["more than the limit rests", 40, i => i < 10 || i > 20 ? played : rested, 144, ""],
            ]) {
                const asks = {}, ran = {};
                let now = 0, quiet = "", spot, open;
                globalThis.Worker = class {
                    constructor() { open = undefined; }
                    postMessage([file, k]) {
                        if (typeof k !== "number") return;
                        assert.equal(open, undefined, name);
                        (asks[file + k] ??= []).push(now);
                        const answer = k === 10 || k === 20 ? { error: "refused", again: true } : { samples: new Float32Array(2) };
                        open = [now + (k === 20 ? 10000 : k < 50 ? 0 : 500), () => this.onmessage({ data: answer })];
                    }
                    terminate() {}
                };
                const hear = () => {
                    while (open?.[0] <= now) {
                        const [, give] = open;
                        open = undefined;
                        give();
                    }
                };
                const page = library({ worker: "", tracks }, "http://page/");
                const sound = page.sound({ wall: () => now, place: () => [spot], resolve: file => file, name: file => file, stamp: () => "", ticking: () => true, exact: () => false });
                for (let i = 0; i < ticks; i++, now += 10) {
                    const seats = at(i);
                    quiet = "";
                    hear();
                    for (spot in seats) while (seats[spot]) try {
                        const [file, present, next] = seats[spot];
                        ran[spot] = now;
                        const own = sound.open(file);
                        if (present === undefined) break;
                        if (!own.window(present)) quiet += spot;
                        own.ahead(next);
                        break;
                    } catch (error) {
                        assert.equal(error.passing, "late", error);
                        for (const reading = sound.reading(); hear(), reading();) now += 250;
                    }
                    sound.flush(id => id in seats ? ran[id] : undefined);
                }
                assert.deepEqual(typeof expected === "number" ? Object.values(asks).flat().length : asks, expected, name);
                assert.equal(quiet, silent, name);
                sound.reset();
                page.close();
            }
        "#;
        assert!(
            bun_command()
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .args(["-e", check])
                .status()
                .unwrap()
                .success()
        );
    }

    #[test]
    fn the_page_reads_keys_while_it_has_the_focus() {
        let check = r#"
            import assert from "node:assert/strict";
            const heard = new Map(), listens = (type, hear) => heard.set(type, [...heard.get(type) ?? [], hear]);
            const box = { left: 0, top: 0, width: 1, height: 1 };
            Object.assign(globalThis, {
                HTMLElement: class { matches() { return true; } }, matchMedia: () => ({ addEventListener() {} }),
                addEventListener: listens, document: { addEventListener: listens }, devicePixelRatio: 1,
            });
            const { follow, unpack } = await import("./page/facts.ts"), { served } = await import("./src/reach.ts");
            const told = {}, values = [], scene = { getBoundingClientRect: () => box };
            const watch = { tell() {
                for (const [name, value] of Object.entries(news(scene, [1, 1], ["key:"], told))) values.push(unpack(name, value));
            } };
            const { listen, news } = follow(new Set([watch]), () => scene);
            const expect = (...lists) => assert.deepEqual(values.splice(0), lists);
            const send = (type, code, key = code, on = {}) => heard.get(type).forEach(hear => hear({ type, code, key, composedPath: () => [on] }));
            assert(served("key:") && !served("pad:"));
            watch.tell();
            expect([]);
            listen(["mouse:"]);
            assert(!heard.has("keydown"));
            listen(["key:"]);
            listen(["key:"]);
            send("keydown", "ShiftLeft", "Shift");
            for (const key of ["Z", "Z"]) send("keydown", "KeyY", key);
            send("keyup", "ShiftLeft", "Shift");
            send("keyup", "KeyY", "z");
            expect(["ShiftLeft"], ["ShiftLeft", "KeyZ"], ["KeyZ"], []);
            for (const [code, key, name] of [["Digit1", "&", "Digit1"], ["Backslash", '#', "Backslash"], ["Slash", "-", "Minus"], ["Numpad1", "1", "Digit1"], ["NumpadAdd", "+", "Add"], ["Numpad4", "ArrowLeft", "ArrowLeft"], ["Space", " ", "Space"], ["KeyA", "ф", "KeyA"]]) {
                send("keydown", code, key);
                send("keyup", code, key);
                expect([name], []);
            }
            for (const type of ["keydown", "keyup"]) for (const code of ["Digit1", "Numpad1"]) {
                send(type, code, "1");
                expect(...type === "keydown" && code === "Digit1" ? [["Digit1"]] : type === "keyup" && code === "Numpad1" ? [[]] : []);
            }
            send("keydown", "KeyA", "a", new HTMLElement());
            send("keydown", "CapsLock");
            expect();
            for (const type of ["blur", "visibilitychange"]) {
                send("keydown", "KeyA", "a");
                send(type);
                expect(["KeyA"], []);
            }
            send("keydown", "MetaLeft", "Meta");
            send("keydown", "KeyC", "c");
            send("keyup", "MetaLeft", "Meta");
            expect(["MetaLeft"], ["MetaLeft", "KeyC"], []);
        "#;
        assert!(
            bun_command()
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .args(["-e", check])
                .status()
                .unwrap()
                .success()
        );
    }

    #[test]
    fn the_page_takes_the_same_image_with_a_space_and_a_literal_escape() {
        let home = tempfile::tempdir_in("target").unwrap();
        let root = home.path().join("Photo");
        fs::create_dir_all(root.join("nodes")).unwrap();
        let name = " my picture%3F.png";
        let photo = fs::read("tests/images/cutout.png").unwrap();
        fs::write(root.join(name), &photo).unwrap();
        fs::copy("tests/images/display-p3.png", root.join(name.trim())).unwrap();
        let graph = json!({"nodes":{"a":{"kind":"@gemma/graphics#image","values":{"file":gemma::address::file(name, false)}}}});
        fs::write(root.join("workspace.json"), graph.to_string()).unwrap();
        let out = home.path().join("out");
        export(&[root.display().to_string()], &out, &Wish::default(), false).unwrap();
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(out.join("Photo.json")).unwrap()).unwrap();
        assert!(plan.get("audio").is_none() && plan.get("sounds").is_none());
        assert_eq!(
            fs::read(out.join(plan["assets"][name].as_str().unwrap())).unwrap(),
            photo
        );
    }

    #[test]
    fn an_export_takes_what_the_picture_needs_and_replaces_only_its_own_files() {
        let home = tempfile::tempdir_in("target").unwrap();
        let project = home.path().join("own");
        fs::create_dir_all(project.join("nodes")).unwrap();
        let dot = "import { readFile } from 'node:fs/promises';
            import { write } from '@gemma/core';
            import { field } from '@gemma/ui';
            import { watchFile } from '@gemma/core/internal.ts';
            interface Size { width: number; height: number }
            const size: Size = { width: 1, height: 1 };
            export default class {
            static meta = { name: 'Dot', description: __dirname };
            caption = ''; page = ''; static test = 'fields caption:string page:address(.html); in caption; out image:texture';
            display() { return field('page'); }
            async execute() {
            write('page:caption', ['import.meta.url', '/usr/bin/env', import.meta.url]);
            return { image: { ...size, data: new Uint8Array(await readFile(watchFile(this.page))) } }; } }";
        fs::write(project.join("nodes/dot.ts"), dot).unwrap();
        fs::write(
            project.join("nodes/unused.ts"),
            "export default class { file = 'private.bin'; static test = 'fields file:address(.bin); in file'; execute({file}) { read('page:name'); read(file); return undefined; } }",
        )
        .unwrap();
        fs::write(project.join("private.bin"), [1, 2, 3]).unwrap();
        fs::write(project.join("dot.html"), [0; 4]).unwrap();
        fs::write(
            project.join("nodes/broken.js"),
            "export default class { outputs = 5 ",
        )
        .unwrap();
        let caption = "/usr/bin/env\nfile:///100% cotton\r\nfn draw() { } // silk";
        let cards = json!({"project":"../own", "nodes": {
            "a":{"kind":"dot", "values":{"caption":caption, "page":project.join("dot.html")}},
            "b":{"kind":"broken"},
            "c":{"kind":"unused"}
        }});
        let copy = home.path().join("copies/Dot.json");
        fs::create_dir(copy.parent().unwrap()).unwrap();
        fs::write(&copy, cards.to_string()).unwrap();
        let (words, out) = ([copy.display().to_string()], home.path().join("page"));
        let export = |replace| export(&words, &out, &Wish::default(), replace);
        export(false).unwrap();
        fs::write(out.join("index.html"), "").unwrap();
        let files = || {
            let files = fs::read_dir(&out).unwrap();
            files.filter(|file| !file.as_ref().unwrap().path().ends_with("Dot.svg"))
        };
        assert_eq!(files().count(), 10);
        let place = home.path().display().to_string();
        assert!(files().all(|file| {
            let bytes = fs::read(file.unwrap().path()).unwrap();
            !String::from_utf8_lossy(&bytes).contains(&place)
        }));
        let refused = |replace| export(replace).unwrap_err().to_string();
        assert!(refused(false).ends_with("Dot.json exists already. Use --force."));
        let guide = fs::read(out.join(GUIDE)).unwrap();
        fs::write(out.join(GUIDE), "document.querySelector('gemma-scene')").unwrap();
        assert_eq!(refused(true), "There is another gemma.js in this folder.");
        fs::write(out.join(GUIDE), guide).unwrap();
        export(true).unwrap();
        assert_eq!(files().count(), 10);
        let scene = fs::read_to_string(out.join("Dot.json")).unwrap();
        assert!(!scene.contains("broken") && !scene.contains("private.bin"));
        let scene: serde_json::Value = serde_json::from_str(&scene).unwrap();
        assert_eq!(scene["audio"]["deferred"], true);
        let spec = &scene["live"][1][0]["interface"];
        let path = spec["config"]["page"].as_str().unwrap();
        assert!(path.ends_with("/dot.html"));
        assert_eq!(spec["values"]["page"], path);
        let asset = scene["assets"][path].as_str().unwrap();
        assert_eq!(fs::read(out.join(asset)).unwrap(), [0; 4]);
        let code = fs::read_to_string(out.join(scene["nodes"].as_str().unwrap())).unwrap();
        assert!(code.contains("import.meta.url") && code.contains("/usr/bin/env"));
        assert_eq!(
            scene["live"][1][0]["interface"]["config"]["caption"],
            caption
        );
    }

    #[test]
    fn an_export_asks_once_for_all_it_replaces_and_loses_no_file() {
        let home = tempfile::tempdir_in("target").unwrap();
        let [made, out] = ["made", "page"].map(|name| home.path().join(name));
        let ready = made.join(READY);
        fs::create_dir_all(&ready).unwrap();
        fs::create_dir_all(&out).unwrap();
        let sealed = |text: &str| format!("nodes-{}.js", mark(text));
        let plan = |engine: &str, nodes: &str| {
            json!({ "engine": engine, "nodes": nodes, "assets": {}, "recorded": {}, "live": [] })
                .to_string()
        };
        let signed = |text: &str| format!("\"Gemma {}\";\n{text}", mark(text));
        let guide = signed("new");
        let (old, new, shared) = (sealed("old"), sealed("new"), sealed("shared"));
        for (name, text) in [
            ("scene.json", &*plan(&new, &new)),
            ("scene.svg", "new"),
            ("scene.js", "script"),
            (GUIDE, &guide),
            (&new, "new"),
        ] {
            fs::write(ready.join(name), text).unwrap();
        }
        let batch = || files(&made, [(WHOLE, "demo")], &out);
        let place = |agreed: &[(PathBuf, Stamp)]| batch()?.place(agreed, || Ok(()));
        let write = |name: &str, text: &str| fs::write(out.join(name), text).unwrap();
        let read = |name: &str| fs::read_to_string(out.join(name)).ok();
        let asks = |agreed: &[(PathBuf, Stamp)]| {
            assert_eq!(
                place(agreed).unwrap_err().kind(),
                io::ErrorKind::AlreadyExists
            );
            let there = batch().unwrap().found();
            let names = there
                .iter()
                .map(|(file, _)| file.file_name().unwrap().to_owned());
            (names.collect::<Vec<_>>(), there)
        };

        write("demo.svg", "mine");
        write("demo.json", &plan(&old, "notes.txt"));
        write("other.json", &plan(&shared, "engine-0.js"));
        for (name, text) in [(&old, "old"), (&shared, "shared")] {
            write(name, text);
        }
        write("notes.txt", "mine");
        write(GUIDE, "customElements.define(\"gemma-scene\", Other)");
        assert_eq!(place(&[]).unwrap_err().to_string(), foreign(GUIDE));
        write(GUIDE, &guide.replace("new", "changed"));
        assert_eq!(place(&[]).unwrap_err().to_string(), foreign(GUIDE));
        write(GUIDE, &signed("old"));
        let (names, there) = asks(&[]);
        assert_eq!(names, ["demo.svg", "demo.json", GUIDE]);
        write("demo.svg", "changed");
        let (names, again) = asks(&there);
        assert_eq!(names.len(), 3);
        assert_eq!(read(&new), None);
        assert!(place(&again).unwrap().is_empty());
        assert_eq!(read("demo.svg").unwrap(), "new");
        assert_eq!(read("scene.js").unwrap(), "script");
        assert_eq!(read(&old).unwrap(), "old");
        assert_eq!(read(&shared).unwrap(), "shared");
        assert_eq!(read("notes.txt").unwrap(), "mine");
        assert!(place(&[]).unwrap().is_empty());
        write(&new, "mine");
        assert_eq!(place(&[]).unwrap_err().to_string(), foreign(&new));
    }

    #[test]
    fn a_recording_hears_every_channel_and_stops_only_for_its_own_nodes() {
        let home = tempfile::tempdir_in("target").unwrap();
        fs::create_dir(home.path().join("nodes")).unwrap();
        let own = [
            ("half", "return { value: 0.5 };"),
            ("hear", "return { value: read('channel:Height') ?? 1 };"),
            ("say", "write('channel:Height', 7); return { value: 0 };"),
            ("count", "return { value: ++this.count };"),
            ("boom", "throw 'Boom';"),
            ("wait", "return { value: read('channel:Late') ?? 2 };"),
            ("scroll", "return { value: read('page:Scroll') ? 1 : 3 };"),
            ("file", "return { value: read('floor.txt').length };"),
        ];
        for (kind, work) in own {
            let state = if kind == "count" { "count = 0;" } else { "" };
            let code = format!(
                "import {{ read, write }} from '@gemma/core';
                export default class {{ static meta = {{ name: '{kind}' }}; {state} static test = 'out value:number'; execute() {{ {work} }} }}"
            );
            fs::write(home.path().join(format!("nodes/{kind}.ts")), code).unwrap();
        }
        let keep = "import { internal, record } from '@gemma/core/internal.ts';
            export default class {
            static [internal] = { ahead: 'progress' };
            floor = 0; progress = 0; static test = 'fields floor:number progress:number; in floor progress';
            execute({ floor }) { record(() => new Uint8Array([floor])); return undefined; } }";
        fs::write(home.path().join("nodes/keep.ts"), keep).unwrap();
        let torn = keep.replace("new Uint8Array([floor])", "{ throw 'Torn'; }");
        fs::write(home.path().join("nodes/torn.ts"), torn).unwrap();
        fs::write(home.path().join("floor.txt"), "four").unwrap();
        let late = "import { write } from '@gemma/core';
            export default class {
            static test = 'args to:save(channel:)'; constructor(to = 'channel:Late') { this.to = to; }
            execute() { if (performance.now() >= 100) write(this.to, 0); return undefined; } }";
        fs::write(home.path().join("nodes/late.ts"), late).unwrap();
        let kept = |kind: &str, floor: &str| json!({"kind": kind, "inputs": {"floor": floor, "progress": "half.value"}});
        let keep = |floor: &str| kept("keep", floor);
        let cards = json!({"nodes": {
            "half": {"kind": "half"},
            "hear": {"kind": "hear"}, "count": {"kind": "count"}, "boom": {"kind": "boom"},
            "heard": keep("hear.value"), "counted": keep("count.value"), "broken": keep("boom.value"),
            "wait": {"kind": "wait"}, "scroll": {"kind": "scroll"}, "file": {"kind": "file"},
            "waited": keep("wait.value"), "scrolled": keep("scroll.value"), "measured": keep("file.value"),
            "torn": kept("torn", "hear.value"),
            "say": {"kind": "say"}, "late": {"kind": "late"},
        }});
        fs::write(home.path().join("workspace.json"), cards.to_string()).unwrap();
        let subject = subject(home.path().to_str().unwrap(), Duration::ZERO, None).unwrap();
        let project = Project::open(&subject.root).unwrap();
        let mut engine = Engine::under(&Interrupt::default(), &subject.root).unwrap();
        let graph = select(&project, &mut engine, &subject.graph, None)
            .unwrap()
            .graph;
        let folder = tempfile::tempdir_in("target").unwrap();
        let (recorded, notes) = record(&mut engine, &graph, folder.path()).unwrap();
        let recorded = recorded
            .iter()
            .map(|(id, file)| (id.as_str(), fs::read(file).unwrap()));
        assert_eq!(
            recorded.collect::<Vec<_>>(),
            [("heard", vec![7]), ("measured", vec![4])]
        );
        let mut cards: Vec<_> = notes
            .iter()
            .filter_map(|note| note.card.as_deref())
            .collect();
        cards.sort_unstable();
        assert_eq!(cards, ["boom", "counted", "scrolled", "torn", "waited"]);
    }

    #[test]
    fn a_page_keeps_the_step_of_a_shader_input_without_its_card() {
        let home = tempfile::tempdir_in("target").unwrap();
        let project = home.path().join("Tint.json");
        let shader = "input gain: f32 = 0.25, 0 to 1;\nfn draw(at: vec2f) -> vec4f { return vec4f(gain, 0, 0, 1); }";
        let cards = json!({"nodes": {
            "tint": { "kind": "@gemma/graphics#shader", "values": { "source": shader, "size": [2, 2] } }
        }});
        fs::write(&project, cards.to_string()).unwrap();
        let subject = subject(project.to_str().unwrap(), Duration::ZERO, None).unwrap();
        let (_, scenes) = make(vec![subject], home.path(), &Interrupt::default()).unwrap();
        if let Some(note) = scenes[0].notes.first() {
            panic!("{}", note.text);
        }
        let ready = home.path().join(READY);
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(ready.join("Tint.json")).unwrap()).unwrap();
        let nodes = fs::read_to_string(ready.join(plan["nodes"].as_str().unwrap())).unwrap();
        assert!(!nodes.contains("Its input lines become ports"));
        assert!(!nodes.contains("<svg"));
    }

    #[test]
    fn a_project_can_read_a_library_card_and_import_a_shader_as_text() {
        let home = tempfile::tempdir_in("target").unwrap();
        let project = home.path().join("Own");
        fs::create_dir_all(project.join("nodes")).unwrap();
        fs::write(project.join("nodes/look.shader"), "fn draw() {}").unwrap();
        fs::write(
            project.join("nodes/own.ts"),
            "import code from './look.shader' with { type: 'text' };
            import shape from '@gemma/graphics/shape.ts';
            export default class { static test = 'out image:texture'; execute() {
                if (!code.startsWith('fn draw')) throw Error('Missing shader text');
                if (!shape.meta.icon) throw Error('Missing library icon');
                if (!shape.prototype.display) throw Error('Missing library display');
                return { image: { width: 1, height: 1, data: new Uint8Array(4) } };
            } }",
        )
        .unwrap();
        let cards = json!({"nodes": {"a": {"kind": "own"}}});
        fs::write(project.join("workspace.json"), cards.to_string()).unwrap();
        let subject = subject(project.to_str().unwrap(), Duration::ZERO, None).unwrap();
        let (_, scenes) = make(vec![subject], home.path(), &Interrupt::default()).unwrap();
        if let Some(note) = scenes[0].notes.first() {
            panic!("{}", note.text);
        }
    }

    #[test]
    fn a_page_keeps_who_sends_on_a_channel_that_was_silent_in_the_trial() {
        let home = tempfile::tempdir_in("target").unwrap();
        let project = home.path().join("Quiet");
        fs::create_dir_all(project.join("nodes")).unwrap();
        let send = "import { write } from '@gemma/core'; export default class {
            static test = 'args to:save(channel:)';
            constructor(to = '') { this.to = to; }
            execute() { write(this.to, performance.now() < 60000 ? null : 1); return undefined; } }";
        let hear = "import { read } from '@gemma/core'; export default class {
            static test = 'args from:address(channel:); out image:texture';
            constructor(from = '') { this.from = from; }
            execute() { return { image: { width: 1, height: 1, data: new Uint8Array(4).fill(read(this.from) ?? 0) } }; } }";
        fs::write(project.join("nodes/send.ts"), send).unwrap();
        let after = "import { write } from '@gemma/core'; export default class { static test = 'in image:texture';
            execute() { write('channel:a', performance.now() < 60000 ? null : 1); return undefined; } }";
        fs::write(project.join("nodes/hear.ts"), hear).unwrap();
        fs::write(project.join("nodes/after.ts"), after).unwrap();
        let cards = json!({ "nodes": {
            "late": { "kind": "send", "args": { "to": "channel:a" } },
            "other": { "kind": "send", "args": { "to": "channel:b" } },
            "hear": { "kind": "hear", "args": { "from": "channel:a" } },
            "after": { "kind": "after", "inputs": { "image": "hear.image" } },
        } });
        fs::write(project.join("workspace.json"), cards.to_string()).unwrap();
        let out = home.path().join("page");
        let words = [project.display().to_string()];
        export(&words, &out, &Wish::default(), false).unwrap();
        let plan = fs::read(out.join("Quiet.json")).unwrap();
        let plan: serde_json::Value = serde_json::from_slice(&plan).unwrap();
        let ids = plan["live"][0].as_array().unwrap();
        let there = ["hear", "late", "after", "other"].map(|id| ids.contains(&json!(id)));
        assert_eq!(there, [true, true, true, false]);
    }

    #[test]
    fn a_page_tells_nothing_that_its_scene_does_not_use() {
        let home = tempfile::tempdir_in("target").unwrap();
        let project = home.path().join("Open");
        let place = |path: &str| project.join(path);
        fs::create_dir_all(place("nodes")).unwrap();
        fs::create_dir_all(place("photos/quokka-folder")).unwrap();
        fs::write(place("photos/quokka.csv"), "quokka numbers").unwrap();
        fs::write(place("photos/quokka-folder/quokka.png"), "quokka hidden").unwrap();
        let photo = image::RgbaImage::from_pixel(8, 8, image::Rgba([90, 60, 30, 255]));
        photo.save(place("photos/visible.png")).unwrap();
        let (aside, last) = (|said: &str| ["/", said, "/"].join("*"), "/".repeat(2));
        let own = [
            &aside("quokka in a script"),
            " const code = `",
            &aside(&format!("quokka {} a program", aside(" in "))),
            "fn double(x: f32) -> f32 { return 2 * x; } ",
            &last,
            " quokka at an end`;
            export default class { file = ''; mode = 'open'; later = ''; note = ''; picks = {};
            static test = 'fields file:string mode:string later:string note:string picks:unknown; in file mode; out file:string';
            execute({ file }) {
                if (performance.now() >= 60000) return { file: this.later };
                return { file: code && this.mode === 'open' && this.picks.file === 'take' ? file : '' };
            } }",
        ];
        fs::write(place("nodes/own.ts"), own.concat()).unwrap();
        fs::write(
            place("nodes/send.ts"),
            "import { write } from '@gemma/core'; export default class { target = ''; static test = 'fields target:string; in target'; execute({target}) { write(target, null); return undefined; } }",
        )
        .unwrap();
        let shader = format!(
            "name Quokka; {last} quokka in {}\ninput photo: texture, \"quokka {last} words\"; input far: f32, \"quokka\";\n{}",
            home.path().display(),
            "fn draw(at: vec2f) -> vec4f { return textureLoad(photo, vec2u(at), 0); }",
        );
        let cards = json!({
            "nodes": {
                "folder": { "kind": "@gemma/data#folder", "name": "quokka name",
                    "values": { "kind": "Images", "folder": place("photos") } },
                "item": { "kind": "@gemma/basics#item", "inputs": { "list": "folder.files" } },
                "own": { "kind": "own", "inputs": { "file": "item.item", "mode": "item.item" },
                    "values": { "file": "quokka under a cable", "mode": "quokka mode", "picks": { "file": "take" }, "later": "later.png", "note": "kept" } },
                "image": { "kind": "@gemma/graphics#image", "inputs": { "file": "own.file" }, "values": { "file": place("photos/quokka-folder/quokka.png") } },
                "shader": { "kind": "@gemma/graphics#shader", "inputs": { "image": "image.image" }, "values": { "source": shader } },
                "reporter": { "kind": "send", "values": { "target": "page:percent" } },
                "player": { "kind": "send", "values": { "target": "sound:" } },
                "quokka": { "name": "quokka group", "nodes": {
                    "text": { "kind": "@gemma/basics#text", "values": { "text": "quokka text" } },
                    "serial": { "kind": "@gemma/devices#serial", "values": { "device": "quokka" } },
                    "sender": { "kind": "@gemma/signals#transmitter", "inputs": { "value": "text.text" },
                        "values": { "transmits": "channel:quokka channel" } },
                } },
            },
        });
        fs::write(place("workspace.json"), cards.to_string()).unwrap();
        let out = home.path().join("page");
        let words = [project.display().to_string()];
        export(&words, &out, &Wish::default(), false).unwrap();
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(out.join("Open.json")).unwrap()).unwrap();
        let steps = plan["live"][1].as_array().unwrap();
        let spec = |id: &str| &steps.iter().find(|step| step["id"] == id).unwrap()["interface"];
        let own = spec("own");
        assert_eq!(
            own["values"],
            json!({"picks":{"file":"take"},"later":"later.png","note":"kept"})
        );
        assert_eq!(own["config"]["mode"], "open");
        assert_eq!(own["locals"]["file"], "");
        assert!(spec("image")["values"].get("file").is_none());
        let ids = plan["live"][0].as_array().unwrap();
        assert!(ids.contains(&json!("reporter")) && ids.contains(&json!("player")));
        assert_eq!(plan["audio"]["deferred"], false);
        let place = home.path().display().to_string();
        let mut photos = 0;
        for file in fs::read_dir(&out).unwrap() {
            let path = file.unwrap().path();
            let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).to_lowercase();
            photos += usize::from(path.extension().unwrap() == "png");
            let found = text.find("quokka").or(text.find(&place.to_lowercase()));
            let near = |at: usize| {
                text[at.saturating_sub(40)..]
                    .chars()
                    .take(120)
                    .collect::<String>()
            };
            assert_eq!(found.map(near), None, "{}", path.display());
        }
        assert_eq!(photos, 1);
    }
}
