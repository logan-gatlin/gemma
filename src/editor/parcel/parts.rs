use super::{
    Hold,
    files::{shown, walk},
};
use crate::{
    editor::{
        catalog::Library,
        sources::{Sources, split},
    },
    release::licenses,
};
use gemma_start::PROGRAM;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    env::consts::{ARCH, OS},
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
        LazyLock::new(|| Regex::new(r"^(linux|darwin|win32)-(x64|arm64)$").unwrap());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let system = match OS {
        "macos" => "darwin",
        "windows" => "win32",
        os => os,
    };
    let own = format!(
        "{system}-{}",
        if ARCH == "aarch64" { "arm64" } else { "x64" }
    );
    !LEFT.is_match(&name) && (!BUILT.is_match(&name) || name == own)
}

#[derive(Default)]
struct Packages {
    shipped: BTreeSet<String>,
    placed: BTreeMap<String, PathBuf>,
    libraries: PathBuf,
    root: PathBuf,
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
        let Some(real) = around.find_map(|dir| dir.canonicalize().ok()) else {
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
            }
            _ => walk(&real, &to, &worth, &mut |to, path| {
                hold.file(to, path).map(drop)
            })?,
        }
        self.follow(hold, &real, base, ALL)
    }
}

fn helpers(sources: &Sources, library: &Library, kinds: &BTreeSet<&str>) -> [bool; 3] {
    let texts: Vec<_> = kinds.iter().flat_map(|kind| sources.whole(kind)).collect();
    let calls = |name| texts.iter().any(|text| text.contains(name));
    let nodes = || kinds.iter().filter_map(|kind| library.get(*kind));
    [
        calls("openFilm"),
        calls("openLive") || nodes().any(|kind| kind.metadata.camera),
        nodes().any(|kind| kind.metadata.saves),
    ]
}

fn shelf(hold: &mut Hold, dir: &Path, short: &str, kinds: &BTreeSet<&str>) -> io::Result<()> {
    let take = |path: &Path| {
        let name = path.file_name().unwrap_or_default();
        let spare = [
            "variants",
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
    let mut list = manifest(dir)?;
    let used = |id: &str| kinds.contains(&*format!("{OWN}{short}#{id}"));
    if let Some(nodes) = list["gemma"]["nodes"].as_object_mut() {
        nodes.retain(|id, _| used(id));
    }
    if let Some(groups) = list["gemma"]["groups"].as_object_mut() {
        for group in groups.values_mut() {
            if let Some(nodes) = group.as_array_mut() {
                nodes.retain(|id| id.as_str().is_some_and(used));
            }
        }
    }
    hold.text(format!("{KEPT}/{short}/package.json"), list.to_string())?;
    hold.link(
        format!("{MODULES}/{OWN}{short}"),
        format!("../../{KEPT}/{short}"),
    )?;
    Ok(())
}

pub fn load(
    hold: &mut Hold,
    sources: &Sources,
    library: &Library,
    kinds: &BTreeSet<&str>,
) -> io::Result<()> {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"["']@gemma/([\w-]+)"#).unwrap());
    let project = &sources.project;
    let libraries = project.libraries.clone();
    let libraries = libraries.ok_or_else(|| io::Error::other("The nodes of Gemma are missing."))?;
    let mut packages = Packages {
        libraries,
        root: project.root.clone(),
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
    let around = packages.libraries.parent();
    if let Some(checkout) = around.filter(|dir| dir.join("src/bun.js").is_file()) {
        let script = |path: &Path| {
            path.extension()
                .is_some_and(|kind| kind == "js" || kind == "json")
        };
        for folder in ["src", "ui"] {
            walk(&checkout.join(folder), folder, &script, &mut |to, path| {
                hold.file(to, path).map(drop)
            })?;
        }
    }
    hold.add(
        PROGRAM.into(),
        gemma_start::Cargo::File("/proc/self/exe".into()),
        true,
    )?;
    let mut program = |name: &str| {
        let path = gemma::program(name);
        let there = path.is_absolute();
        there
            .then(|| hold.file(name.into(), path.clone()))
            .transpose()?;
        Ok::<_, io::Error>(there.then_some(path))
    };
    program("gemma-engine")?;
    let foreign = !packages.placed.keys().all(|to| to.starts_with(MODULES));
    let [film, live, save] = helpers(sources, library, kinds).map(|used| used || foreign);
    let film = if film { program("gemma-film")? } else { None };
    if live {
        program("gemma-live")?;
    }
    if save {
        program("ffmpeg")?;
    }
    let shared = film.map(|film| film.with_file_name("lib"));
    if let Some(lib) = shared.filter(|lib| lib.is_dir()) {
        walk(&lib, "lib", &|_| true, &mut |to, path| {
            hold.file(to, path).map(drop)
        })?;
    }
    if let Some(folder) = licenses() {
        walk(&folder, "licenses", &|_| true, &mut |to, path| {
            hold.file(to, path).map(drop)
        })?;
    }
    Ok(())
}
