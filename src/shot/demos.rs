use super::scene::Showcase;
use crate::{
    editor,
    saving::{Failure, Maker},
};
use gemma::{Interrupt, MediaBuffer, Project};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

const USAGE: &str = "\
Render the picture or short film that shows what a node does.

  gemma demos [NODE]... [--jobs N]

Each comes from demos/NODE.json in the node's package, or from demo.json in the
folder of a variant, and is kept beside it with the ending .webp. If it moves,
that is its first picture and the file with the ending .webm is the film.
Without any NODE, all of them are rendered.";
const SIZE: (u32, u32) = (1020, 680);
const FPS: u32 = 30;
const FILM: &str = "-vf scale=out_color_matrix=bt709:out_range=tv,format=yuv420p \
    -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
    -c:v libvpx-vp9 -crf 28 -b:v 0 -cpu-used 2 -row-mt 1";
const STILL: &str =
    "-pix_fmt yuv420p -c:v libwebp -preset drawing -quality 90 -compression_level 6";
const SHARED: &str = "libraries/core/demos";
const WORLD: &str = "world.wgsl";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Demo {
    show: Value,
    #[serde(default)]
    parts: BTreeMap<String, Value>,
    #[serde(default)]
    from: f64,
    #[serde(default)]
    seconds: f64,
    #[serde(default)]
    opens: f64,
}

pub fn command(args: impl Iterator<Item = String>) -> i32 {
    match run(args) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(error) => {
            eprintln!("gemma demos: {error}");
            2
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> Result<bool, Failure> {
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let (mut names, mut jobs) = (vec![], (cores / 3).clamp(1, 6));
    while let Some(arg) = args.next() {
        match &*arg {
            "--jobs" => jobs = args.next().ok_or(USAGE)?.parse::<usize>()?.max(1),
            _ if arg.starts_with('-') => return Err(USAGE.into()),
            _ => names.push(arg),
        }
    }
    let root = editor::project_root();
    let showcase = Showcase::open(&root)?;
    let mut variants = BTreeMap::new();
    for folder in glob::glob(&root.join("libraries/*/variants/*/*").to_string_lossy())? {
        let folder = folder?;
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        variants.insert(name.into_owned(), folder);
    }
    let mut files = vec![];
    if names.is_empty() {
        for place in ["demos/*.json", "variants/*/*/demo.json"] {
            let place = root.join("libraries/*").join(place);
            for file in glob::glob(&place.to_string_lossy())? {
                files.push(file?);
            }
        }
    }
    for name in &names {
        files.push(match variants.get(name) {
            Some(folder) => folder.join("demo.json"),
            None => showcase.demo(name)?,
        });
    }
    let next = Mutex::new(files.into_iter());
    let whole = Mutex::new(true);
    thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| {
                loop {
                    let Some(file) = next.lock().unwrap().next() else {
                        return;
                    };
                    let start = Instant::now();
                    let name = file.strip_prefix(&root).unwrap_or(&file).display();
                    match render(&root, &showcase, &variants, &file) {
                        Ok((frames, size, said)) => {
                            let (took, size) = (start.elapsed().as_secs_f64(), size.div_ceil(1024));
                            println!("{name}  {frames} frames  {size} KB  {took:.1} s");
                            for line in said {
                                println!("  {line}");
                            }
                        }
                        Err(error) => {
                            println!("{name}  {error}");
                            *whole.lock().unwrap() = false;
                        }
                    }
                }
            });
        }
    });
    Ok(whole.into_inner().unwrap())
}

struct Kit<'a> {
    parts: BTreeMap<String, Value>,
    variants: &'a BTreeMap<String, PathBuf>,
    folders: [PathBuf; 2],
}

impl Kit<'_> {
    fn read(&self, name: &str) -> Result<String, Failure> {
        let file = self.folders.iter().map(|folder| folder.join(name));
        let file = file.into_iter().find(|file| file.exists());
        Ok(fs::read_to_string(
            file.ok_or_else(|| format!("There is no {name}."))?,
        )?)
    }

    fn fill(&self, value: &mut Value) -> Result<(), Failure> {
        let named = |value: Option<&Value>| {
            Some(value?.as_str()?.strip_prefix('@')?.to_owned()).filter(|name| !name.contains('#'))
        };
        if let Some(name) = named(value.get("node")) {
            if let Some(part) = self.parts.get(&name) {
                let port = value.get("port").cloned();
                *value = part.clone();
                if let Some(port) = port {
                    value["port"] = port;
                }
                return self.fill(value);
            }
            if let Some(setup) = &self.variants.get(&name) {
                let setup: Value = serde_json::from_slice(&fs::read(setup.join("setup.json"))?)?;
                unfold(value, &setup);
            } else {
                let source = self.read(&format!("{name}.wgsl"))? + &self.read(WORLD)?;
                value["node"] = "shader".into();
                value["port"] = "image".into();
                value["config"] = json!({ "source": source, "size": SIZE, "resize": true });
            }
        } else if let Some(name) = named(value.get("source")) {
            value["source"] = self.read(&format!("{name}.wgsl"))?.into();
        }
        match value {
            Value::Object(fields) => fields.values_mut().try_for_each(|value| self.fill(value)),
            Value::Array(items) => items.iter_mut().try_for_each(|item| self.fill(item)),
            _ => Ok(()),
        }
    }
}

fn unfold(value: &mut Value, setup: &Value) {
    let graph = &setup["workspace"]["graph"];
    let given = value["inputs"].take();
    let given = given.as_object().into_iter().flatten();
    let given: BTreeMap<&str, &Value> = given.map(|(key, value)| (&**key, value)).collect();
    let main = setup["main"].as_str().unwrap_or_default();
    let port = value["port"].as_str().unwrap_or("value");
    let (node, port) = port.split_once('.').unwrap_or((main, port));
    let mut made = part(graph, node, main, &given);
    made["port"] = port.into();
    if let Some(config) = value["config"].as_object() {
        for (key, value) in config {
            made["config"][key] = value.clone();
        }
    }
    *value = made;
}

fn part(graph: &Value, id: &str, main: &str, given: &BTreeMap<&str, &Value>) -> Value {
    let list = |name: &str| graph[name].as_array().into_iter().flatten();
    let node = list("nodes")
        .find(|node| node["id"] == id)
        .unwrap_or(&Value::Null);
    let mut inputs = json!({});
    for cable in list("connections").filter(|cable| cable["to"]["node"] == id) {
        let from = &cable["from"];
        let mut feed = part(
            graph,
            from["node"].as_str().unwrap_or_default(),
            main,
            given,
        );
        feed["port"] = from["port"].clone();
        inputs[cable["to"]["port"].as_str().unwrap_or_default()] = feed;
    }
    for (key, value) in given {
        let (node, port) = key.split_once('.').unwrap_or((main, key));
        if node == id {
            inputs[port] = (*value).clone();
        }
    }
    json!({ "node": node["kind"], "config": node["config"], "inputs": inputs })
}

fn maker(look: &str, file: &Path) -> Result<Maker, Failure> {
    let raw = format!(
        "-v error -y -f rawvideo -pix_fmt rgba -s {}x{} -r {FPS} -i -",
        SIZE.0, SIZE.1
    );
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args(raw.split(' ')).args(look.split_whitespace());
    Maker::start(ffmpeg.arg(file), &Interrupt::default())
}

fn render(
    root: &Path,
    showcase: &Showcase,
    variants: &BTreeMap<String, PathBuf>,
    file: &Path,
) -> Result<(u32, u64, Vec<String>), Failure> {
    let mut demo: Demo = serde_json::from_slice(&fs::read(file)?)?;
    let kit = Kit {
        parts: demo.parts,
        variants,
        folders: [file.with_file_name(""), root.join(SHARED)],
    };
    kit.fill(&mut demo.show)?;
    let (graph, from) = showcase.graph(&serde_json::from_value(demo.show)?)?;
    let project = Project::open(root)?;
    let mut engine = project.engine(&graph)?;
    let mut plan = engine.compile(&graph)?;
    plan.export_only(&from, false, &BTreeMap::new())?;
    let [count, first, opens] =
        [demo.seconds, demo.from, demo.opens].map(|time| (time * f64::from(FPS)).round() as u32);
    let count = count.max(1);
    let mut rest = vec![];
    let made = ["webp", "webm"].map(|kind| file.with_extension(kind));
    let mut still = maker(STILL, &made[0])?;
    let mut film = if count > 1 {
        Some(maker(FILM, &made[1])?)
    } else {
        None
    };
    for frame in 0..first + count {
        let time = u64::from(frame) * 1_000_000_000 / u64::from(FPS) + 1000;
        let values = plan.run_at(Duration::from_nanos(time))?;
        if frame < first {
            continue;
        }
        let size = values
            .get(&from.node)
            .and_then(|given| given.get(&from.port));
        let size =
            size.map(|given| ["width", "height"].map(|side| given["texture"][side].as_u64()));
        if size != Some([SIZE.0, SIZE.1].map(|side| Some(side.into()))) {
            return Err(format!("The picture has to be {} × {}.", SIZE.0, SIZE.1).into());
        }
        let MediaBuffer::Bytes(pixels) = plan.read_buffer(&from.node, &from.port, None)? else {
            return Err("This is no picture.".into());
        };
        if frame < first + opens {
            rest.push(pixels);
            continue;
        }
        if frame == first + opens {
            still.feed(&pixels)?;
        }
        if let Some(film) = &mut film {
            film.feed(&pixels)?;
        }
    }
    if let Some(film) = &mut film {
        rest.iter().try_for_each(|pixels| film.feed(pixels))?;
    }
    let said = plan
        .warned()
        .into_iter()
        .map(|(id, said)| format!("{id}: {said}"));
    let said = said.collect();
    still.finish()?;
    let mut size = fs::metadata(&made[0])?.len();
    if let Some(film) = film {
        film.finish()?;
        size += fs::metadata(&made[1])?.len();
    } else if made[1].exists() {
        fs::remove_file(&made[1])?;
    }
    Ok((count, size, said))
}
