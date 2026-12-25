use crate::{
    editor::{self, amount},
    export::taken,
    saving::Failure,
};
use gemma::{
    Endpoint, Engine, Graph, Interfaces, Kit, Project, Shape, bun_command, embedded_prelude,
    libraries, toolkit,
};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Stdio,
};

const USAGE: &str = "Usage: gemma page PROJECT[#NODE.PORT]... FOLDER [--force]";
const BARE: &str = "There is no picture in this project.";

#[derive(Serialize)]
struct Scene {
    name: String,
    root: PathBuf,
    kinds: IndexMap<String, usize>,
    live: Vec<Box<RawValue>>,
    shown: (String, String),
    recorded: BTreeMap<String, PathBuf>,
    #[serde(skip)]
    names: BTreeMap<String, String>,
    #[serde(skip)]
    notes: Vec<String>,
}

#[derive(Serialize)]
struct Order<'a> {
    sources: PathBuf,
    libraries: &'a Path,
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
    let drawn = outputs.find(|(_, shape)| matches!(shape, Shape::Texture { .. }));
    drawn.map(|(port, _)| port)
}

fn picture(
    engine: &Engine,
    graph: &Graph,
    interfaces: &Interfaces,
) -> Result<Option<Endpoint>, Failure> {
    let routes = graph.routes()?;
    let screen = graph.connections.iter().find_map(|wire| {
        let node = graph.nodes.iter().find(|node| node.id == wire.to.node)?;
        engine.metadata(&node.kind)?.window.as_ref()?;
        let from = routes.source(&wire.from)?;
        let shape = interfaces.get(&from.node)?.outputs.get(&from.port)?;
        matches!(shape, Shape::Texture { .. }).then(|| from.clone())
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
) -> Result<(Recorded, Vec<String>), Failure> {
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
        Err(error) => notes.push(format!("Nothing could be worked out beforehand. {error}")),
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
                        notes.push(format!("{own} is worked out in the page, forward only, because {other} keeps changing what goes in."));
                    }
                }
            }
        }
    }
    Ok((recorded, notes))
}

fn scene(word: &str, files: &mut IndexSet<PathBuf>, folder: &Path) -> Result<Scene, Failure> {
    let (path, asked) = match word.rsplit_once('#') {
        Some((path, asked)) if !Path::new(word).exists() => (path, Some(asked)),
        _ => (word, None),
    };
    let mut path = PathBuf::from(path);
    if path.is_dir() {
        path.push("workspace.json");
    }
    let path = path
        .canonicalize()
        .map_err(|_| format!("There is no project in {}.", path.display()))?;
    let root = path.parent().ok_or("Missing project folder")?;
    let mut name = root
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut graph = editor::graph(&path)?;
    let project = Project::open(root)?;
    let mut engine = Engine::in_project(root, embedded_prelude(), None)?;
    for node in &graph.nodes {
        let _ = project.equip(&mut engine, &node.kind);
    }
    let missing = |node: &str| format!("There is no {node} in {name}.");
    let from = match asked {
        Some(asked) => {
            let (node, port) = asked.split_once('.').unwrap_or((asked, ""));
            if !graph.nodes.iter().any(|own| own.id == node) {
                return Err(missing(node).into());
            }
            let (node, port) = (node.to_owned(), port.to_owned());
            Some(Endpoint { node, port })
        }
        None => {
            let known = graph.nodes.iter();
            let known = known.filter(|node| engine.metadata(&node.kind).is_some());
            let known = known.map(|node| node.id.clone()).collect();
            let whole = graph.clone().only(&known);
            let (interfaces, _) = engine.recorded(&whole)?;
            picture(&engine, &whole, &interfaces)?
        }
    };
    let mut from = from.ok_or(BARE)?;
    graph = engine.settled(graph);
    let needed = graph.feeding([&*from.node])?;
    graph = graph.only(&needed);
    let mut kinds = IndexMap::new();
    for node in &graph.nodes {
        project.equip(&mut engine, &node.kind)?;
        let file = project.nodes[&node.kind].canonicalize()?;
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
        Some(Shape::Texture { .. })
    ) {
        return Err(format!("{}.{} is not a picture.", from.node, from.port).into());
    }
    if asked.is_some() {
        name = format!("{name}-{}", from.node);
    }
    let (recorded, notes) = record(&mut engine, &graph, folder)?;
    let title = |node: &gemma::Node| Some((node.id.clone(), engine.name(&node.kind)?.to_owned()));
    Ok(Scene {
        name,
        root: root.to_owned(),
        kinds,
        live: serde_json::from_slice::<Vec<_>>(&plan)?.split_off(1),
        shown: (from.node, from.port),
        recorded,
        notes,
        names: graph.nodes.iter().filter_map(title).collect(),
    })
}

fn pack(order: &Order<'_>, kit: &Kit, folder: &Path) -> Result<Made, Failure> {
    for (place, texts) in [("page", &kit.page), ("src", &kit.engine)] {
        fs::create_dir_all(folder.join(place))?;
        for (name, text) in texts {
            fs::write(folder.join(place).join(format!("{name}.js")), text)?;
        }
    }
    fs::write(folder.join("src/ui.js"), toolkit())?;
    let mut packer = bun_command()
        .arg(folder.join("page/pack.js"))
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

fn make(projects: &[String], out: &Path, replace: bool) -> Result<(), Failure> {
    let mut files = IndexSet::new();
    let folder = tempfile::tempdir()?;
    let scenes: Result<Vec<_>, _> = projects
        .iter()
        .map(|word| scene(word, &mut files, folder.path()))
        .collect();
    let scenes = scenes?;
    let mut names = IndexSet::new();
    if let Some(twice) = scenes.iter().find(|scene| !names.insert(&scene.name)) {
        return Err(format!("Two of the scenes are called {}.", twice.name).into());
    }
    let own = scenes.iter().map(|scene| format!("{}.json", scene.name));
    let mut own = own
        .chain(["gemma.js".to_owned()])
        .map(|file| out.join(file));
    if !replace && let Some(file) = own.find(|file| file.exists()) {
        return Err(taken(&file).into());
    }
    let kit = Kit::shipped();
    let order = Order {
        sources: folder.path().join("src"),
        libraries: libraries().ok_or("The libraries of Gemma are missing.")?,
        out: std::path::absolute(out)?,
        prelude: embedded_prelude(),
        files,
        scenes: &scenes,
    };
    let made = pack(&order, kit, folder.path())?;
    for (file, size) in &made.sizes {
        println!("{:>10}  {file}", amount(*size));
    }
    for scene in &scenes {
        for note in &scene.notes {
            println!("{}: {note}", scene.name);
        }
        for (node, said) in made.faults.get(&scene.name).into_iter().flatten() {
            let title = scene.names.get(node).unwrap_or(node);
            println!("{}: {title}: {said}", scene.name);
        }
    }
    println!("\n<script type=\"module\" src=\"gemma.js\"></script>");
    for Scene { name, .. } in &scenes {
        println!("<gemma-scene src=\"{name}.json\"></gemma-scene>");
    }
    Ok(())
}

pub fn command(words: impl Iterator<Item = String>) -> i32 {
    let (force, words): (Vec<_>, Vec<_>) = words.partition(|word| word == "--force");
    let [projects @ .., out] = &*words else {
        eprintln!("{USAGE}");
        return 2;
    };
    if projects.is_empty() {
        eprintln!("{USAGE}");
        return 2;
    }
    let Err(error) = make(projects, Path::new(out), !force.is_empty()) else {
        return 0;
    };
    let said = match error.downcast::<io::Error>() {
        Ok(error) => editor::plain(*error).to_string(),
        Err(error) => error.to_string(),
    };
    eprintln!("gemma page: {said}");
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
        let dot = "export default { name: 'Dot', outputs: { image: texture(1, 1) }, execute() {
            return { image: createTexture({ width: 1, height: 1 }, new Uint8Array(4)) }; } }";
        fs::write(project.join("nodes/dot.js"), dot).unwrap();
        fs::write(
            project.join("nodes/broken.js"),
            "export default { outputs: 5 ",
        )
        .unwrap();
        let cards = r#"{"graph":{"nodes":[{"id":"a","kind":"dot"},{"id":"b","kind":"broken"}]}}"#;
        fs::write(project.join("workspace.json"), cards).unwrap();
        let (words, out) = ([project.display().to_string()], home.path().join("page"));
        make(&words, &out, false).unwrap();
        fs::write(out.join("index.html"), "").unwrap();
        let files = || fs::read_dir(&out).unwrap().count();
        assert_eq!(files(), 4);
        let refused = make(&words, &out, false).unwrap_err().to_string();
        assert!(refused.ends_with("Dot.json exists already. Use --force."));
        make(&words, &out, true).unwrap();
        assert_eq!(files(), 4);
        let scene = fs::read_to_string(out.join("Dot.json")).unwrap();
        assert!(!scene.contains("broken"));
    }
}
