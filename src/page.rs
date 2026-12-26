use crate::{
    editor::{self, amount, blank},
    export::{Export, Setting, Trouble, closed, plainly, taken},
    keeping::{self, Taken},
    saving::Failure,
};
use gemma::{
    CORE, Endpoint, Engine, Graph, Interfaces, Interrupt, Kit, Project, Shape, bun_command,
    embedded_prelude, libraries, project::linked, toolkit,
};
use gemma_shared::Real as _;
use image::{
    ExtendedColorType, ImageEncoder as _, codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize, de::IgnoredAny};
use serde_json::{json, value::RawValue};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    ops::Range,
    path::{Path, PathBuf},
    process::Stdio,
};

const USAGE: &str = "Usage: gemma page PROJECT[#NODE.PORT]... FOLDER [--set NODE.KEY=JSON] [--at SECONDS] [--force]";
const WIDEST: u32 = 1920;
const BLOCK: usize = 16;
const FPS: u32 = 60;
const SETTLED: u32 = 10;
const SCROLL: &str = "@gemma/devices#scroll";
const SCROLLED: [f64; 4] = [0.75, 0.625, 0.5, 0.375];
const BARE: &str = "There is no picture in this project.";
pub const GUIDE: &str = "gemma.js";
const ELEMENT: &str = "gemma-scene";
const WHOLE: &str = "scene";
const READY: &str = "ready";

pub struct Subject {
    pub name: String,
    pub root: PathBuf,
    pub graph: Graph,
    pub from: Option<Endpoint>,
    pub at: Option<f64>,
}

#[derive(Serialize, Deserialize)]
pub struct Job {
    pub root: PathBuf,
    pub graph: Graph,
    pub from: Endpoint,
    pub to: PathBuf,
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
    live: Vec<Box<RawValue>>,
    shown: (String, String),
    recorded: BTreeMap<String, PathBuf>,
    still: Option<Still>,
    #[serde(skip)]
    names: BTreeMap<String, String>,
    #[serde(skip)]
    notes: Vec<Trouble>,
}

#[derive(Serialize)]
struct Still {
    size: (u32, u32),
    colors: PathBuf,
    cover: Option<PathBuf>,
}

#[derive(Serialize)]
struct Order<'a> {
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
}

fn drawn<'a>(interfaces: &'a Interfaces, node: &str) -> Option<&'a String> {
    let mut outputs = interfaces.get(node)?.outputs.iter();
    let drawn = outputs.find(|(_, shape)| matches!(shape, Shape::Texture));
    drawn.map(|(port, _)| port)
}

pub fn picture(
    graph: &Graph,
    interfaces: &Interfaces,
    hangs: impl Fn(&str) -> bool,
) -> Result<Option<Endpoint>, Failure> {
    let routes = graph.routes()?;
    let screen = graph.connections.iter().find_map(|wire| {
        let node = graph.nodes.iter().find(|node| node.id == wire.to.node)?;
        let from = routes.source(&wire.from).filter(|_| hangs(&node.kind))?;
        let shape = interfaces.get(&from.node)?.outputs.get(&from.port)?;
        matches!(shape, Shape::Texture).then(|| from.clone())
    });
    if screen.is_some() {
        return Ok(screen);
    }
    let mut best = None;
    for node in &graph.nodes {
        if let Some(port) = drawn(interfaces, &node.id) {
            let behind = graph.feeding([&*node.id])?.len();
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
    let ahead = graph.nodes.iter().filter(|node| {
        let port = engine
            .metadata(&node.kind)
            .and_then(|kind| kind.ahead.as_ref());
        let mut wires = graph.connections.iter();
        port.is_some_and(|port| wires.any(|wire| wire.to.node == node.id && wire.to.port == *port))
    });
    let ahead: Vec<_> = ahead.map(|node| &*node.id).collect();
    let (mut recorded, mut notes) = (Recorded::new(), vec![]);
    if ahead.is_empty() {
        return Ok((recorded, notes));
    }
    let apart = graph.clone().only(&graph.feeding(ahead)?);
    let made = engine
        .compile_loosely(&apart)
        .and_then(|mut plan| plan.recordings());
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
                    Err(moves) => {
                        let (own, other) = (title(&id), title(&moves));
                        notes.push(Trouble {
                            card: Some(id),
                            text: format!("{own} is worked out in the page, forward only, because {other} keeps changing what goes in."),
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

fn shoot(
    (project, engine): (&Project, &mut Engine),
    graph: &Graph,
    from: &Endpoint,
    frames: Range<u32>,
    fps: u32,
    file: PathBuf,
    stop: &Interrupt,
) -> Result<Vec<PathBuf>, Failure> {
    let named = |frame: u32| file.with_extension(format!("{frame:04}.png"));
    let files = frames.clone().map(named).collect();
    let job = Export {
        root: project.root.clone(),
        graph: graph.clone(),
        shown: BTreeMap::new(),
        from: from.clone(),
        file: file.with_extension("%04d.png"),
        frames,
        fps,
        size: None,
        taken: Taken::Refuse,
    };
    job.write(project, engine, stop, None)?;
    Ok(files)
}

fn finished(
    (project, engine): (&Project, &mut Engine),
    graph: &Graph,
    from: &Endpoint,
    own: &Path,
    stop: &Interrupt,
) -> Result<PathBuf, Failure> {
    let mut graph = graph.clone();
    let mut shots = vec![];
    for (i, page) in SCROLLED.iter().enumerate() {
        let scrolls = graph.nodes.iter_mut().filter(|node| node.kind == SCROLL);
        let scrolls = scrolls.map(|node| node.config.insert("page".into(), json!(page)));
        if scrolls.count() == 0 && i > 0 {
            break;
        }
        let first = if i == 0 { 0 } else { SETTLED };
        let file = own.join(format!("still-{i}"));
        shots.extend(shoot(
            (project, engine),
            &graph,
            from,
            first..SETTLED + 1,
            1,
            file,
            stop,
        )?);
    }
    let much = |file: &PathBuf| fs::metadata(file).map_or(0, |file| file.len());
    let fullest = shots.iter().max_by_key(|file| much(file));
    let (last, fullest) = (&shots[SETTLED as usize], fullest.ok_or(BARE)?);
    let last = Some(last).filter(|last| 2 * much(last) >= much(fullest));
    Ok(last.unwrap_or(fullest).clone())
}

fn still_of(file: &Path, own: &Path) -> Result<Still, Failure> {
    let mut paper = image::open(file)?;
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
        at,
    } = subject;
    let project = Project::open(&root)?;
    let mut engine = Engine::under(stop, &root)?;
    for node in &graph.nodes {
        let _ = project.equip(&mut engine, &node.kind);
    }
    let from = match from {
        Some(from) => Some(from),
        None => {
            let known = graph.nodes.iter();
            let known = known.filter(|node| engine.metadata(&node.kind).is_some());
            let known = known.map(|node| node.id.clone()).collect();
            let whole = graph.clone().only(&known);
            let (interfaces, _) = engine.recorded(&whole)?;
            let kind = |kind: &str| engine.metadata(kind);
            let hangs = |own: &str| kind(own).is_some_and(|kind| kind.window.is_some());
            picture(&whole, &interfaces, hangs)?
        }
    };
    let mut from = from.ok_or(BARE)?;
    graph = engine.settled(graph);
    let drives = |node: &gemma::Node| engine.metadata(&node.kind).is_some_and(|kind| kind.drives);
    let driving = graph.nodes.iter().filter(|node| drives(node));
    let needed = graph.feeding(driving.map(|node| &*node.id).chain([&*from.node]))?;
    let mut notes = vec![];
    for node in &graph.nodes {
        let kind = engine.metadata(&node.kind);
        let silent = kind.is_some_and(|kind| kind.speaker);
        let bare = kind.is_some_and(|kind| !kind.downloads.is_empty()) && needed.contains(&node.id);
        let why = match (silent, bare) {
            (true, _) => "A web page can't play sounds yet.",
            (_, true) => "A web page can't use its downloaded models yet.",
            _ => continue,
        };
        let title = engine.name(&node.kind).unwrap_or(&node.id);
        notes.push(Trouble {
            card: Some(node.id.clone()),
            text: format!("{title}: {why}"),
        });
    }
    graph = graph.only(&needed);
    let mut kinds = IndexMap::new();
    for node in &graph.nodes {
        project.equip(&mut engine, &node.kind)?;
        let file = project.nodes[&node.kind].real()?;
        kinds.insert(node.kind.clone(), files.insert_full(file).0);
    }
    let (interfaces, plan) = engine.recorded(&graph)?;
    if from.port.is_empty() {
        let port = drawn(&interfaces, &from.node);
        from.port = port
            .ok_or_else(|| format!("{} gives no picture.", from.node))?
            .clone();
    }
    if !matches!(
        interfaces[&from.node].outputs.get(&from.port),
        Some(Shape::Texture)
    ) {
        return Err(format!("{}.{} is not a picture.", from.node, from.port).into());
    }
    let (recorded, more) = record(&mut engine, &graph, folder)?;
    notes.extend(more);
    let own = tempfile::tempdir_in(folder)?.keep();
    let still = match at {
        None => finished((&project, &mut engine), &graph, &from, &own, stop),
        Some(at) => {
            let frame = (at * f64::from(FPS)).round() as u32;
            let frames = frame..frame.saturating_add(1);
            let shot = shoot(
                (&project, &mut engine),
                &graph,
                &from,
                frames,
                FPS,
                own.join("still"),
                stop,
            );
            shot.map(|mut files| files.remove(0))
        }
    };
    let still = still.and_then(|file| still_of(&file, &own));
    let still = still.inspect_err(|error| {
        notes.push(Trouble {
            card: None,
            text: format!("There is no still picture. {error}"),
        });
    });
    let title = |node: &gemma::Node| {
        let name = engine.name(&node.kind)?;
        let spec = interfaces.get(&node.id);
        let title = spec.map_or(name, |spec| spec.title(name));
        Some((node.id.clone(), title.to_owned()))
    };
    let names: BTreeMap<_, _> = graph.nodes.iter().filter_map(title).collect();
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
        live: serde_json::from_slice::<Vec<_>>(&plan)?.split_off(1),
        shown: (from.node, from.port),
        recorded,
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
    let mut packer = bun_command()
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
    let order = Order {
        sources: folder.join("src"),
        libraries: libraries().ok_or("The libraries of Gemma are missing.")?,
        linked,
        out: folder.join(READY),
        prelude: embedded_prelude(),
        files,
        scenes: &scenes,
    };
    let mut made = pack(&order, Kit::shipped(), folder)?;
    for scene in &mut scenes {
        for (node, said) in made.faults.remove(&scene.name).into_iter().flatten() {
            let title = scene.names.get(&node).unwrap_or(&node);
            let text = format!("{title}: {}", closed(&said));
            let card = Some(node);
            scene.notes.push(Trouble { card, text });
        }
    }
    Ok((made.sizes.iter().map(|(_, size)| size).sum(), scenes))
}

#[derive(Deserialize)]
struct Put {
    engine: String,
    nodes: String,
    assets: BTreeMap<String, String>,
    recorded: BTreeMap<String, String>,
    #[serde(rename = "live")]
    _live: IgnoredAny,
}

impl Put {
    fn files(&self) -> impl Iterator<Item = &String> {
        let files = self.assets.values().chain(self.recorded.values());
        files.chain([&self.nodes])
    }
}

fn put(folder: &Path) -> io::Result<BTreeMap<String, Put>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let name = path.file_stem().and_then(|name| name.to_str());
        let Some(name) = name.filter(|_| path.extension().is_some_and(|end| end == "json")) else {
            continue;
        };
        let text = fs::read(&path).ok();
        if let Some(own) = text.and_then(|text| serde_json::from_slice(&text).ok()) {
            found.insert(name.to_owned(), own);
        }
    }
    Ok(found)
}

pub fn clash(folder: &Path, name: &str) -> Option<PathBuf> {
    let guide = folder.join(GUIDE);
    let foreign = fs::read_to_string(&guide).is_ok_and(|text| !text.contains(ELEMENT));
    let own = ["json", "svg"].map(|end| folder.join(format!("{name}.{end}")));
    let mut taken = own.into_iter().filter(|file| file.exists());
    taken.next().or(foreign.then_some(guide))
}

pub fn place(
    made: &Path,
    name: Option<&str>,
    out: &Path,
    scene: impl Fn(&Path) -> Taken,
) -> io::Result<Vec<String>> {
    let ready = made.join(READY);
    fs::create_dir_all(out)?;
    let (before, after) = (put(out)?, put(&ready)?);
    let named = |own: &str| name.unwrap_or(own).to_owned();
    let fresh: BTreeSet<_> = after.keys().map(|own| named(own)).collect();
    let mut files: Vec<_> = fs::read_dir(&ready)?.collect::<Result<_, _>>()?;
    let last = |file: &fs::DirEntry| {
        let path = file.path();
        let stem = path.file_stem().and_then(|stem| stem.to_str());
        match stem.is_some_and(|stem| after.contains_key(stem)) {
            true if path.extension().is_some_and(|end| end == "json") => 2,
            true => 1,
            false => 3 * u8::from(file.file_name() == GUIDE),
        }
    };
    files.sort_by_key(last);
    let (mut drafts, mut said) = (vec![], vec![]);
    for file in files {
        let path = file.path();
        let whole = path.file_stem().and_then(|stem| stem.to_str());
        let (to, taken) = match whole.filter(|stem| after.contains_key(*stem)) {
            Some(stem) => {
                let mut to = out.join(named(stem)).into_os_string();
                to.push(".");
                to.push(path.extension().unwrap_or_default());
                let to = PathBuf::from(to);
                let taken = scene(&to);
                (to, taken)
            }
            None => (out.join(file.file_name()), Taken::Replace),
        };
        let mut draft = blank(out)?;
        io::copy(&mut fs::File::open(&path)?, &mut draft)?;
        drafts.push((draft.into_temp_path(), to, taken));
    }
    for (draft, to, taken) in drafts {
        said.extend(keeping::put(draft, &to, &taken)?.1);
    }
    let stays = |(name, _): &(&String, &Put)| !fresh.contains(*name);
    let kept = before.iter().filter(stays).map(|(_, put)| put);
    let mut used: BTreeSet<_> = kept.chain(after.values()).flat_map(Put::files).collect();
    used.extend(after.values().map(|put| &put.engine));
    let old = before
        .values()
        .flat_map(|put| put.files().chain([&put.engine]));
    for file in old.filter(|file| !used.contains(file)) {
        if let Some(file) = Path::new(file).file_name() {
            let _ = fs::remove_file(out.join(file));
        }
    }
    let engine = after.values().next().map(|put| &put.engine);
    let strange = before.iter().filter(stays);
    let strange = strange.filter(|(_, put)| Some(&put.engine) != engine);
    said.extend(strange.map(|(name, _)| outdated(name)));
    Ok(said)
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

fn subject(word: &str, at: Option<f64>) -> Result<Subject, Failure> {
    let (path, asked) = match word.rsplit_once('#') {
        Some((path, asked)) if !Path::new(word).exists() => (path, Some(asked)),
        _ => (word, None),
    };
    let mut path = PathBuf::from(path);
    if path.is_dir() {
        path.push("workspace.json");
    }
    let path = path
        .real()
        .map_err(|_| format!("There is no project in {}.", path.display()))?;
    let root = path.parent().ok_or("Missing project folder")?.to_owned();
    let mut name = root
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let graph = editor::graph(&path)?;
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
        at,
    })
}

#[derive(Default)]
struct Wish {
    settings: Vec<Setting>,
    at: Option<f64>,
}

fn export(projects: &[String], out: &Path, wish: &Wish, replace: bool) -> Result<(), Failure> {
    let subjects = projects.iter().map(|word| subject(word, wish.at));
    let mut subjects = subjects.collect::<Result<Vec<_>, _>>()?;
    for setting in &wish.settings {
        let mut filled = false;
        for subject in &mut subjects {
            filled |= setting.fill(&mut subject.graph);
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
    let mut own = names.iter().filter_map(|name| clash(out, name));
    if let Some(file) = own.next().filter(|_| !replace) {
        return Err(taken(&file).into());
    }
    let folder = tempfile::tempdir()?;
    let (_, scenes) = make(subjects, folder.path(), &Interrupt::default())?;
    let said = place(folder.path(), None, out, |_| Taken::Replace)?;
    let mut files = fs::read_dir(folder.path().join(READY))?.collect::<Result<Vec<_>, _>>()?;
    files.sort_by_key(fs::DirEntry::file_name);
    for file in files {
        let name = file.file_name();
        println!("{:>10}  {}", amount(file.metadata()?.len()), name.display());
    }
    for scene in &scenes {
        for note in &scene.notes {
            println!("{}: {note}", scene.name);
        }
    }
    for said in said {
        println!("{said}");
    }
    print!("\n{}", lines(names.iter().map(|name| &**name)));
    Ok(())
}

fn outdated(name: &str) -> String {
    format!("{name} was exported by another version of Gemma. Export it again.")
}

fn run(mut words: impl Iterator<Item = String>) -> Result<(), Failure> {
    let (mut wish, mut force, mut places) = (Wish::default(), false, vec![]);
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(USAGE);
        match &*word {
            "--force" => force = true,
            "--set" => wish.settings.push(value()?.parse()?),
            "--at" => wish.at = Some(value()?.parse()?),
            _ if word.starts_with("--") => return Err(USAGE.into()),
            _ => places.push(word),
        }
    }
    let Some(out) = places.pop().filter(|_| !places.is_empty()) else {
        return Err(USAGE.into());
    };
    export(&places, Path::new(&out), &wish, force)
}

pub fn command(words: impl Iterator<Item = String>) -> i32 {
    let mut words = words.peekable();
    if words.next_if(|word| word == "-").is_some() {
        let work = |job: Job, stop: &Interrupt| {
            let subject = Subject {
                name: WHOLE.into(),
                root: job.root,
                graph: job.graph,
                from: Some(job.from),
                at: None,
            };
            let (size, scenes) = make(vec![subject], &job.to, stop)?;
            let notes = scenes.into_iter().flat_map(|scene| scene.notes);
            let notes = notes.collect();
            Ok(News::Ready { size, notes })
        };
        editor::serve(work, News::Failed);
        return 0;
    }
    let Err(error) = run(words) else {
        return 0;
    };
    eprintln!("gemma page: {}", plainly(error).text);
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_export_takes_what_the_picture_needs_and_replaces_only_its_own_files() {
        let home = tempfile::tempdir().unwrap();
        let project = home.path().join("Dot");
        fs::create_dir_all(project.join("nodes")).unwrap();
        let dot = "interface Size { width: number; height: number }
            const size: Size = { width: 1, height: 1 };
            export default { name: 'Dot', outputs: { image: texture(size) }, execute() {
            return { image: createTexture(size, new Uint8Array(4)) }; } }";
        fs::write(project.join("nodes/dot.ts"), dot).unwrap();
        fs::write(
            project.join("nodes/broken.js"),
            "export default { outputs: 5 ",
        )
        .unwrap();
        let cards = r#"{"nodes":{"a":{"kind":"dot"},"b":{"kind":"broken"}}}"#;
        fs::write(project.join("workspace.json"), cards).unwrap();
        let (words, out) = ([project.display().to_string()], home.path().join("page"));
        let export = |replace| export(&words, &out, &Wish::default(), replace);
        export(false).unwrap();
        fs::write(out.join("index.html"), "").unwrap();
        let files = || {
            let files = fs::read_dir(&out).unwrap();
            files.filter(|file| !file.as_ref().unwrap().path().ends_with("Dot.svg"))
        };
        assert_eq!(files().count(), 5);
        let refused = export(false).unwrap_err().to_string();
        assert!(refused.ends_with("exists already. Use --force."));
        let old =
            r#"{"engine":"engine-0.js","nodes":"nodes-0.js","assets":{},"recorded":{},"live":[]}"#;
        fs::write(out.join("Dot.json"), old).unwrap();
        fs::write(out.join("Other.json"), old).unwrap();
        fs::write(out.join("engine-0.js"), "").unwrap();
        fs::write(out.join("nodes-0.js"), "").unwrap();
        export(true).unwrap();
        assert!(!out.join("engine-0.js").exists());
        assert!(out.join("nodes-0.js").exists());
        assert_eq!(files().count(), 7);
        let scene = fs::read_to_string(out.join("Dot.json")).unwrap();
        assert!(!scene.contains("broken"));
    }
}
