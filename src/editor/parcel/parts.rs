use super::{
    Hold, Presentation,
    files::{shown, walk, words},
    visuals,
};
use crate::{
    editor::{
        catalog::Library,
        sources::{Sources, split},
        stash::nodes::SHELF,
        types,
    },
    release::licenses,
};
use gemma_shared::Real as _;
use gemma_start::PROGRAM;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    env::consts::{ARCH, EXE_SUFFIX, OS},
    fs, io,
    path::{Path, PathBuf},
    sync::LazyLock,
};

const MODULES: &str = "node_modules";
const KEPT: &str = "libraries";
const OWN: &str = "@gemma/";

fn manifest(dir: &Path) -> io::Result<Value> {
    Ok(serde_json::from_slice(&fs::read(
        dir.join("package.json"),
    )?)?)
}

fn wants<'a>(manifest: &'a Value, keys: &'a [&str]) -> impl Iterator<Item = &'a String> {
    let lists = keys.iter().filter_map(|key| manifest[key].as_object());
    lists.flat_map(|list| list.keys())
}

fn worth(path: &Path) -> bool {
    static LEFT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\.(d\.[cm]?ts|map|md|markdown)$|^(\.bin|\.cache|@types|node_modules)$")
            .unwrap()
    });
    static BUILT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(linux|darwin|win32)-(x64|arm64|universal)$").unwrap());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let own = match (OS, ARCH) {
        ("macos", _) => "darwin-universal",
        ("windows", "aarch64") => "win32-arm64",
        ("windows", _) => "win32-x64",
        (_, "aarch64") => "linux-arm64",
        _ => "linux-x64",
    };
    !LEFT.is_match(&name) && (!BUILT.is_match(&name) || name == own)
}

#[derive(Default)]
struct Packages {
    shipped: BTreeSet<String>,
    placed: BTreeMap<String, PathBuf>,
    libraries: PathBuf,
    root: PathBuf,
    whole: bool,
}

impl Packages {
    fn follow(
        &mut self,
        hold: &mut Hold,
        from: &Path,
        base: &str,
        keys: &[&str],
    ) -> io::Result<()> {
        let list = manifest(from)?;
        for name in wants(&list, keys) {
            self.add(hold, from, base, name)?;
        }
        Ok(())
    }

    fn add(&mut self, hold: &mut Hold, from: &Path, base: &str, name: &str) -> io::Result<()> {
        const ALL: &[&str] = &["dependencies", "optionalDependencies", "peerDependencies"];
        if let Some(short) = name.strip_prefix(OWN)
            && self.libraries.join(short).join("package.json").is_file()
        {
            if self.shipped.insert(short.into()) {
                self.follow(hold, &self.libraries.join(short), MODULES, ALL)?;
            }
            return Ok(());
        }
        let mut around = from.ancestors().map(|dir| dir.join(MODULES).join(name));
        let Some(real) = around.find_map(|dir| dir.real().ok()) else {
            return Ok(());
        };
        let mut to = format!("{base}/{name}");
        match self.placed.get(&to) {
            Some(known) if *known == real => return Ok(()),
            Some(_) => {
                let owner = manifest(from)?;
                let owner = owner["name"].as_str().unwrap_or_default().to_owned();
                to = format!("{base}/{owner}/{MODULES}/{name}");
                if self.placed.contains_key(&to) {
                    return Ok(());
                }
            }
            None => {}
        }
        self.placed.insert(to.clone(), real.clone());
        match real.strip_prefix(&self.root) {
            Ok(inner) if shown(inner) => {
                let up = "../".repeat(name.split('/').count());
                hold.link(to, format!("{up}{}", inner.display()))?;
                if !self.whole {
                    member(hold, &real, inner)?;
                }
            }
            _ => walk(&real, &to, &worth, &mut |to, path| {
                hold.file(to, path).map(drop)
            })?,
        }
        self.follow(hold, &real, base, ALL)
    }
}

fn shelf(hold: &mut Hold, dir: &Path, short: &str, kinds: &BTreeSet<&str>) -> io::Result<()> {
    let take = |path: &Path| {
        let name = path.file_name().unwrap_or_default();
        let spare = [
            "variants",
            "groups",
            "demos",
            "shots.json",
            "tsconfig.json",
            "package.json",
        ];
        worth(path) && !spare.iter().any(|spare| name == *spare)
    };
    walk(dir, &format!("{KEPT}/{short}"), &take, &mut |to, path| {
        hold.file(to, path).map(drop)
    })?;
    let list = trimmed(dir, &|id| kinds.contains(&*format!("{OWN}{short}#{id}")))?;
    hold.text(format!("{KEPT}/{short}/package.json"), list)
        .map(drop)
}

fn trimmed(dir: &Path, used: &dyn Fn(&str) -> bool) -> io::Result<String> {
    let mut list = manifest(dir)?;
    if let Some(Value::Object(nodes)) = list.pointer_mut("/gemma/nodes") {
        nodes.retain(|id, _| used(id));
    }
    if let Some(Value::Object(groups)) = list.pointer_mut("/gemma/groups") {
        for group in groups.values_mut() {
            if let Some(nodes) = group.as_array_mut() {
                nodes.retain(|id| id.as_str().is_some_and(used));
            }
        }
    }
    Ok(list.to_string())
}

fn member(hold: &mut Hold, dir: &Path, inner: &Path) -> io::Result<()> {
    if inner.as_os_str().is_empty() {
        return Ok(());
    }
    walk(dir, &hold.own(&words(inner)), &worth, &mut |to, path| {
        hold.file(to, path).map(drop)
    })
}

pub fn own(hold: &mut Hold, sources: &Sources, kinds: &BTreeSet<&str>) -> io::Result<()> {
    let project = &sources.project;
    let root = &*project.root;
    let inner = |path: &Path| {
        let inner = path.strip_prefix(root).ok();
        inner.filter(|inner| shown(inner)).map(Path::to_owned)
    };
    let mine = |kind: &&&str| split(kind).0 != SHELF && !sources.ships(kind);
    for kind in kinds.iter().filter(mine) {
        for path in sources
            .company(kind)
            .into_iter()
            .chain([sources.path(kind)])
        {
            if let Some(inner) = inner(&path) {
                hold.file(hold.own(&words(&inner)), path)?;
            }
        }
        let package = project.packages.get(split(kind).0);
        if let Some((dir, inner)) =
            package.and_then(|package| Some((&package.dir, inner(&package.dir)?)))
        {
            member(hold, dir, &inner)?;
        }
    }
    let gemma = project.libraries.as_deref().and_then(Path::parent);
    if gemma != Some(root) && root.join("package.json").is_file() {
        let list = trimmed(root, &|id| kinds.contains(id))?;
        hold.text(hold.own("package.json"), list)?;
    }
    let config = root.join("tsconfig.json");
    if config.is_file() && !types::made(&config) {
        hold.file(hold.own("tsconfig.json"), config)?;
    }
    Ok(())
}

pub fn load(
    hold: &mut Hold,
    sources: &Sources,
    library: &Library,
    kinds: &BTreeSet<&str>,
    whole: bool,
    inventory: &gemma::Inventory,
) -> io::Result<()> {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"["']@gemma/([\w-]+)"#).unwrap());
    let project = &sources.project;
    let libraries = project.libraries.clone();
    let libraries = libraries.ok_or_else(|| io::Error::other("The nodes of Gemma are missing."))?;
    let mut packages = Packages {
        libraries,
        root: project.root.clone(),
        whole,
        ..Packages::default()
    };
    let base = hold.own(MODULES);
    let own = hold.pieces.contains_key(&hold.own("package.json"));
    let named = kinds.iter().flat_map(|kind| sources.whole(kind));
    let named: BTreeSet<_> = named
        .flat_map(|text| {
            let names = NAMED.captures_iter(&text).map(|name| name[1].to_owned());
            names.collect::<Vec<_>>()
        })
        .collect();
    let used = kinds.iter().map(|kind| split(kind).0);
    let used = used
        .filter_map(|name| name.strip_prefix(OWN))
        .map(str::to_owned);
    for name in used.chain(named).chain(["core".into()]) {
        packages.add(
            hold,
            &packages.libraries.clone(),
            MODULES,
            &format!("{OWN}{name}"),
        )?;
    }
    if own {
        packages.follow(hold, &project.root, &base, &["dependencies"])?;
    }
    for short in &packages.shipped {
        shelf(hold, &packages.libraries.join(short), short, kinds)?;
    }
    if gemma::SHIPPED {
        hold.file(
            format!("{KEPT}/signatures.json"),
            packages.libraries.join("signatures.json"),
        )?;
    }
    let signatures: BTreeMap<_, _> = library
        .values()
        .filter(|node| {
            node.listed && kinds.contains(node.stem.as_str()) && !sources.ships(&node.stem)
        })
        .map(|node| (&node.stem, &node.interface.signature))
        .collect();
    hold.text("types.json".into(), serde_json::to_vec(&signatures)?)?;
    let around = packages.libraries.parent();
    if let Some(checkout) = around.filter(|dir| dir.join("src/bun.ts").is_file()) {
        let script = |path: &Path| {
            path.extension()
                .is_some_and(|kind| kind == "js" || kind == "ts" || kind == "json")
        };
        for folder in ["src", "ui"] {
            walk(&checkout.join(folder), folder, &script, &mut |to, path| {
                hold.file(to, path).map(drop)
            })?;
        }
    }
    hold.add(
        PROGRAM.into(),
        gemma_start::Cargo::File(gemma_shared::system::own()?),
        true,
    )?;
    let mut program = |name: &str| {
        let path = gemma::program(name);
        let there = path.is_absolute();
        if there {
            hold.file(format!("{name}{EXE_SUFFIX}"), path.clone())?;
        }
        Ok::<_, io::Error>(there.then_some(path))
    };
    program("gemma-engine")?;
    let foreign = !packages.placed.keys().all(|to| to.starts_with(MODULES));
    let film = foreign || inventory.film || kinds.contains("@gemma/graphics#video");
    let save = foreign
        || kinds
            .iter()
            .filter_map(|kind| library.get(*kind))
            .any(|kind| kind.metadata.saves);
    let live = foreign
        || !inventory.captures.is_empty()
        || !inventory.displays.is_empty()
        || !matches!(visuals(project, kinds.iter().copied()), Presentation::None);
    let film = if film { program("gemma-film")? } else { None };
    if live {
        program("gemma-live")?;
    }
    if save {
        program("ffmpeg")?;
    }
    let beside = film.as_deref().and_then(Path::parent);
    if let Some(lib) = beside.map(|dir| dir.join("lib")).filter(|lib| lib.is_dir()) {
        walk(&lib, "lib", &|_| true, &mut |to, path| {
            hold.file(to, path).map(drop)
        })?;
    }
    for entry in beside.map(fs::read_dir).transpose()?.into_iter().flatten() {
        let path = entry?.path();
        if path.extension().is_some_and(|kind| kind == "dll") {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            hold.file(name.into_owned(), path.clone())?;
        }
    }
    if let Some(folder) = licenses() {
        walk(&folder, "licenses", &|_| true, &mut |to, path| {
            hold.file(to, path).map(drop)
        })?;
    }
    Ok(())
}

pub fn lend(hold: &mut Hold, sources: &Sources, kinds: &BTreeSet<&str>) -> io::Result<()> {
    let project = &sources.project;
    let mut nodes = BTreeMap::<_, BTreeMap<_, _>>::new();
    let mut roots = BTreeMap::new();
    let mut code = Vec::new();
    for kind in kinds {
        let (name, id) = split(kind);
        if sources.ships(kind) || name == SHELF {
            continue;
        }
        let main = sources.path(kind);
        let root = project
            .packages
            .get(name)
            .map_or(&project.root, |pkg| &pkg.dir);
        let base = if name.is_empty() {
            String::new()
        } else {
            format!("{MODULES}/{name}/")
        };
        let inner = inside(&main, root)?;
        nodes.entry(name).or_default().insert(id, inner.clone());
        hold.file(hold.own(&format!("{base}{inner}")), main.clone())?;
        let text = fs::read_to_string(&main)?;
        if ["import", "require", "from"]
            .iter()
            .any(|word| text.contains(word))
        {
            roots.insert(main.clone(), (root, base));
            code.push((main, text, root));
        }
    }
    if nodes.is_empty() {
        return Ok(());
    }
    let mut packages = Packages {
        libraries: project.libraries.clone().unwrap_or_default(),
        ..Packages::default()
    };
    if !code.is_empty() {
        let entries: Vec<_> = code
            .iter()
            .map(|(file, text, root)| (file.as_path(), text.as_str(), root.as_path()))
            .collect();
        let imports = crate::editor::packages::imports(
            &project.root,
            &entries,
            true,
            project.libraries.as_deref(),
        )
        .map_err(io::Error::other)?;
        for import in imports {
            if import.builtin {
                continue;
            }
            let (root, base) = &roots[&import.entry];
            if let Some(name) = import.name {
                if !name.starts_with(OWN) && !nodes.contains_key(name.as_str()) {
                    packages.add(hold, root, &hold.own(MODULES), &name)?;
                }
            } else if let Some(path) = import.path {
                let inner = inside(&path, root)?;
                hold.file(hold.own(&format!("{base}{inner}")), path)?;
            }
        }
    }
    let declarations = nodes.remove("").unwrap_or_default();
    let mut dependencies = BTreeMap::new();
    for (name, entries) in nodes {
        let package = project
            .packages
            .get(name)
            .ok_or_else(|| io::Error::other(format!("Missing package {name}.")))?;
        let list =
            serde_json::json!({"name":name,"version":package.version,"gemma":{"nodes":entries}});
        hold.text(
            hold.own(&format!("{MODULES}/{name}/package.json")),
            list.to_string(),
        )?;
        dependencies.insert(name, "*");
    }
    let list = serde_json::json!({"dependencies":dependencies,"gemma":{"nodes":declarations}});
    hold.text(hold.own("package.json"), list.to_string())?;
    Ok(())
}

fn inside(path: &Path, root: &Path) -> io::Result<String> {
    if let Ok(inner) = path.strip_prefix(root)
        && shown(inner)
        && path.real()?.starts_with(root)
    {
        Ok(words(inner))
    } else {
        Err(io::Error::other(format!(
            "{} is outside the node's folder.",
            path.display()
        )))
    }
}
