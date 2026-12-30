#[cfg(target_os = "linux")]
use crate::common::shipped;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const WAITS: [&str; 6] = [
    "sleep",
    "timeout",
    "recv_timeout",
    "wait_timeout",
    "park_timeout",
    "yield_now",
];
const NAP: u64 = 30;
const FOREVER: u64 = 60_000;
#[cfg(target_os = "linux")]
const START: u64 = 60;
const CRATES: usize = 900;
const TWICE: usize = 76;
const BIG: [&str; 10] = [
    "ffmpeg-sys-next",
    "gpui",
    "gpui-component",
    "image",
    "naga",
    "symphonia",
    "tokio",
    "tree-sitter",
    "wgpu-core",
    "wgpu-hal",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(root().join(path)).unwrap()
}

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path
            .extension()
            .is_some_and(|kind| kind == "rs" || kind == "js" || kind == "ts")
        {
            found.push(path);
        }
    }
}

fn members() -> Vec<PathBuf> {
    let manifest = read("Cargo.toml");
    let members = manifest.split("members = [").nth(1).unwrap();
    let members = members.split(']').next().unwrap().split(',');
    let members = members.map(|name| root().join(name.trim().trim_matches('"')));
    members.chain([root().to_owned()]).collect()
}

fn test_modules(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let lines = (0..).zip(text.lines());
    let mut tests = false;
    lines.filter_map(move |(at, line)| {
        let inside = std::mem::replace(&mut tests, line == "#[cfg(test)]");
        inside.then(|| Some((at, line.split_once("mod ")?.1)))?
    })
}

fn files_of(path: &Path, text: &str) -> Vec<PathBuf> {
    let owner = path.file_stem().unwrap();
    let folder = if ["mod", "lib", "main"].iter().any(|&root| owner == root) {
        path.parent().unwrap().to_owned()
    } else {
        path.with_extension("")
    };
    let names = test_modules(text).filter_map(|(_, name)| name.strip_suffix(';'));
    names
        .flat_map(|name| [folder.join(format!("{name}.rs")), folder.join(name)])
        .collect()
}

fn number(text: &str) -> Option<u64> {
    let digits = text.find(|c: char| !c.is_ascii_digit() && c != '_');
    let digits = &text[..digits.unwrap_or(text.len())];
    digits.replace('_', "").parse().ok()
}

fn fault(line: &str) -> Option<String> {
    for (at, _) in line.match_indices('(') {
        let start = line[..at].rfind(|c: char| !c.is_alphanumeric() && c != '_');
        let (before, call) = line[..at].split_at(start.map_or(0, |start| start + 1));
        if WAITS.contains(&call) && !(call == "sleep" && before.ends_with('.')) {
            return Some(format!(
                "calls {call}: a test waits only with the functions of tests/patience.rs"
            ));
        }
    }
    for call in ["Bun.sleep(", "Bun.sleepSync("] {
        for (at, _) in line.match_indices(call) {
            let ms = number(&line[at + call.len()..]).unwrap_or(0);
            if ms > NAP && ms != FOREVER {
                return Some(format!(
                    "sleeps {ms} ms, {} more than the {NAP} of a node in a test, or {FOREVER} if it never ends",
                    ms - NAP
                ));
            }
        }
    }
    None
}

#[test]
fn tests_wait_only_with_the_functions_that_count_it() {
    let (mut files, mut only_tests) = (vec![], vec![]);
    for member in members() {
        for folder in ["src", "tests"] {
            sources(&member.join(folder), &mut files);
        }
        only_tests.push(member.join("tests"));
    }
    let files: Vec<_> = files
        .into_iter()
        .map(|path| (fs::read_to_string(&path).unwrap(), path))
        .collect();
    only_tests.extend(files.iter().flat_map(|(text, path)| files_of(path, text)));
    let mut faults = vec![];
    for (text, path) in &files {
        let name = path.strip_prefix(root()).unwrap();
        if name == "tests/patience.rs" {
            continue;
        }
        let start = if only_tests.iter().any(|tests| path.starts_with(tests)) {
            0
        } else {
            let inline = test_modules(text).find(|(_, name)| name.ends_with('{'));
            inline.map_or(usize::MAX, |(at, _)| at)
        };
        for (n, line) in (1..).zip(text.lines()).skip(start) {
            let fault = fault(line);
            faults.extend(fault.map(|said| format!("{}:{n} {said}.", name.display())));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[cfg(target_os = "linux")]
#[test]
fn tests_take_library_nodes_only_with_the_function_that_counts_them() {
    let mut files = Vec::new();
    sources(&root().join("tests"), &mut files);
    files.retain(|file| file.extension().is_some_and(|kind| kind == "rs"));
    let nodes = shipped().nodes.values();
    let nodes: Vec<_> = nodes
        .map(|file| file.strip_prefix(root()).unwrap().to_str().unwrap())
        .collect();
    let mut wrong = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap();
        for node in nodes.iter().filter(|node| text.contains(**node)) {
            let file = file.strip_prefix(root()).unwrap().display();
            wrong.push(format!("{file} names {node}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "A test takes a node with library_node or node_file:\n{}",
        wrong.join("\n")
    );
}

#[cfg(target_os = "linux")]
#[test]
fn an_engine_starts_with_little_work() {
    let start = || drop(gemma::Engine::new().unwrap());
    start();
    let Some(used) = crate::meter::instructions(start) else {
        return;
    };
    let used = used.div_ceil(1_000_000);
    println!("{used} million instructions");
    assert!(
        used <= START,
        "An engine runs {used} million instructions to start, {} more than {START}.",
        used - START
    );
}

#[test]
fn every_crate_has_one_test_program_and_no_debug_info() {
    for member in members() {
        let path = member.join("Cargo.toml");
        let manifest = fs::read_to_string(&path).unwrap();
        let programs = manifest.matches("[[test]]").count();
        assert!(
            programs <= 1,
            "{} builds {programs} test programs, {} more than one: add a module to tests/main.rs.",
            path.display(),
            programs - 1
        );
        let own = member.join("tests").is_dir();
        assert!(
            !own || manifest.contains("autotests = false"),
            "{} needs `autotests = false`, or every file in tests/ becomes a program.",
            path.display()
        );
    }
    let manifest = read("Cargo.toml");
    let mut profile = "";
    for line in manifest.lines() {
        if line.starts_with('[') {
            profile = line;
        }
        let debug = profile.starts_with("[profile.") && line.starts_with("debug = ");
        assert!(
            !debug || line == "debug = false",
            "{profile} in Cargo.toml has `{line}`: debug info makes each build of the tests several times as expensive."
        );
    }
    assert!(
        manifest.contains("[profile.dev]") && manifest.contains("debug = false"),
        "[profile.dev] in Cargo.toml needs `debug = false`."
    );
}

#[test]
fn big_crates_are_built_once() {
    let lock = read("Cargo.lock");
    let mut versions = BTreeMap::<&str, Vec<&str>>::new();
    for package in lock.split("[[package]]").skip(1) {
        let field = |key: &str| package.split(key).nth(1)?.split('"').next();
        let (name, version) = (field("name = \"").unwrap(), field("version = \"").unwrap());
        versions.entry(name).or_default().push(version);
    }
    for name in BIG {
        let all = versions.get(name).map_or(&[][..], Vec::as_slice);
        assert!(
            all.len() == 1,
            "Cargo.lock has {name} in {} versions, {all:?}: it is too big to be built more than once.",
            all.len()
        );
    }
    let count: usize = versions.values().map(Vec::len).sum();
    assert!(
        count <= CRATES,
        "Cargo.lock has {count} crates, {} more than {CRATES}.",
        count - CRATES
    );
    let twice: Vec<_> = versions.iter().filter(|(_, all)| all.len() > 1).collect();
    let more = twice.len().saturating_sub(TWICE);
    assert!(
        more == 0,
        "Cargo.lock has {} crates in more than one version, {more} more than {TWICE}: {twice:?}",
        twice.len()
    );
}
