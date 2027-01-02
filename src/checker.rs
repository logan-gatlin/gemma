use crate::{SHIPPED, bun_command, libraries, project::SCRIPTS, signatures::NodeSignature};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gemma_shared::Real as _;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, OnceLock, Weak, mpsc},
    thread,
    time::Duration,
};

fn bun(home: &Path) -> io::Result<Command> {
    let mut command = bun_command();
    let path = Path::new(command.get_program());
    if !path.is_absolute() || SHIPPED && path.parent() != std::env::current_exe()?.parent() {
        return Err(io::Error::other("Could not find Gemma’s Bun."));
    }
    command
        .current_dir(home)
        .arg("--no-install")
        .env_remove("BUN_OPTIONS")
        .env_remove("NODE_OPTIONS");
    Ok(command)
}

fn prepare() -> io::Result<PathBuf> {
    let home = libraries()
        .and_then(Path::parent)
        .ok_or_else(|| io::Error::other("Gemma’s libraries are missing."))?;
    if SHIPPED {
        return Ok(home.join("types"));
    }
    let types = home.join("target/types");
    fs::create_dir_all(home.join("target"))?;
    let lock = fs::File::create(home.join("target/types.lock"))?;
    lock.lock()?;
    let output = bun(home)?
        .args(["release/types.js", ".", "target/types"])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(types)
}

pub fn declarations() -> Result<&'static Path, String> {
    static TYPES: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    TYPES
        .get_or_init(|| prepare().map_err(|e| format!("Could not prepare Gemma’s types. {e}")))
        .as_deref()
        .map_err(Clone::clone)
}

struct Helper {
    child: Child,
    replies: mpsc::Receiver<String>,
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Helper {
    fn start(root: &Path) -> io::Result<Self> {
        crate::trust::check(root).map_err(io::Error::other)?;
        let types = declarations().map_err(io::Error::other)?;
        let home = libraries().unwrap().parent().unwrap();
        let script = if SHIPPED {
            "checker/helper.js"
        } else {
            "reader/helper.ts"
        };
        let mut child = bun(home)?
            .arg(home.join(script))
            .arg(root)
            .arg(types)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let output = child.stdout.take().unwrap();
        let (send, replies) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, replies })
    }

    fn ask(&mut self, request: &[u8], revision: u64, entries: &[PathBuf]) -> io::Result<Analysis> {
        if self.child.try_wait()?.is_some() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.child.stdin.as_mut().unwrap().write_all(request)?;
        let line = self
            .replies
            .recv_timeout(Duration::from_secs(30))
            .map_err(io::Error::other)?;
        let reply: Reply = serde_json::from_str(&line)?;
        if reply.revision != revision || reply.results.len() != entries.len() {
            return Err(io::Error::other(
                "Gemma received types for a different edit.",
            ));
        }
        Ok(Analysis {
            results: entries.iter().cloned().zip(reply.results).collect(),
            dependencies: reply.dependencies,
            folders: reply.folders,
            users: reply.users,
            uncertain: reply.uncertain,
        })
    }
}

type Answer = Result<Arc<NodeSignature>, String>;

#[derive(Deserialize)]
struct Reply {
    revision: u64,
    uncertain: bool,
    folders: BTreeMap<PathBuf, BTreeSet<String>>,
    results: Vec<Answer>,
    dependencies: BTreeMap<PathBuf, String>,
    users: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

#[derive(Clone, Default, PartialEq)]
pub struct Analysis {
    pub uncertain: bool,
    folders: BTreeMap<PathBuf, BTreeSet<String>>,
    results: BTreeMap<PathBuf, Answer>,
    dependencies: BTreeMap<PathBuf, String>,
    users: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

impl Eq for Analysis {}

fn importable(name: &str) -> bool {
    let kind = Path::new(name).extension().and_then(|kind| kind.to_str());
    kind.is_some_and(|kind| kind == "json" || SCRIPTS.contains(&kind))
}

fn other_modules(folder: &Path, names: &BTreeSet<String>) -> bool {
    let mut lost: BTreeSet<_> = names.iter().filter(|name| importable(name)).collect();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let file = || entry.file_type().is_ok_and(|kind| kind.is_file());
        if !names.contains(&name) && (importable(&name) || !file()) {
            return true;
        }
        lost.remove(&name);
    }
    !lost.is_empty()
}

pub fn source_path(path: &Path) -> PathBuf {
    if cfg!(windows) {
        if let Ok(file) = path.real() {
            return file;
        }
        if let (Some(folder), Some(name)) = (path.parent(), path.file_name())
            && let Ok(folder) = folder.real()
        {
            return folder.join(name);
        }
    }
    path.to_owned()
}

impl Extend<(PathBuf, NodeSignature)> for Analysis {
    fn extend<T: IntoIterator<Item = (PathBuf, NodeSignature)>>(&mut self, entries: T) {
        self.results.extend(
            entries
                .into_iter()
                .map(|(path, node)| (source_path(&path), Ok(Arc::new(node)))),
        );
    }
}

impl Analysis {
    pub fn signature(&self, path: &Path) -> Result<Option<Arc<NodeSignature>>, String> {
        self.results
            .get(path)
            .or_else(|| {
                if cfg!(windows) && !self.results.is_empty() {
                    self.results.get(&source_path(path))
                } else {
                    None
                }
            })
            .cloned()
            .transpose()
    }

    pub fn verify(&self) -> Result<(), String> {
        if self.current() {
            Ok(())
        } else {
            Err("An imported file changed during this edit. Try applying it again.".into())
        }
    }

    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.dependencies.keys().chain(self.folders.keys())
    }

    pub fn importers(&self, file: &Path) -> impl Iterator<Item = &PathBuf> {
        self.users.get(file).into_iter().flatten()
    }

    pub fn changed_imports<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = &'a PathBuf> {
        self.users
            .keys()
            .filter(|path| self.dependencies.get(*path) != other.dependencies.get(*path))
    }

    pub fn current(&self) -> bool {
        self.edits().is_some_and(|files| files.is_empty())
    }

    fn edits(&self) -> Option<Vec<&PathBuf>> {
        if self
            .folders
            .iter()
            .any(|(folder, names)| other_modules(folder, names))
        {
            return None;
        }
        let mut edits = Vec::new();
        for (file, state) in &self.dependencies {
            match state.as_str() {
                "directory" if file.is_dir() => {}
                "file" if file.is_file() => {}
                "missing" if !file.exists() => {}
                "directory" | "file" | "missing" => return None,
                hash => {
                    let bytes = fs::read(file).ok()?;
                    if STANDARD.encode(Sha256::digest(bytes)) != hash {
                        if !crate::project::module_file(file) {
                            return None;
                        }
                        edits.push(file);
                    }
                }
            }
        }
        Some(edits)
    }
}

#[derive(Default)]
struct Session {
    helper: Option<Helper>,
    root: PathBuf,
    revision: u64,
    previous: Arc<Analysis>,
    digest: [u8; 32],
}

#[derive(Clone, Default)]
pub struct Checker(Arc<Mutex<Session>>);

impl Checker {
    pub fn for_project(root: &Path) -> Self {
        type Sessions = BTreeMap<PathBuf, Weak<Mutex<Session>>>;
        static PROJECTS: Mutex<Sessions> = Mutex::new(BTreeMap::new());
        let root = source_path(root);
        let mut projects = PROJECTS.lock().unwrap();
        if let Some(session) = projects.get(&root).and_then(Weak::upgrade) {
            return Self(session);
        }
        projects.retain(|_, session| session.strong_count() > 0);
        let checker = Self::default();
        projects.insert(root, Arc::downgrade(&checker.0));
        checker
    }

    pub fn check<'a>(
        &self,
        root: &Path,
        nodes: impl Iterator<Item = (&'a Path, &'a str)>,
        overlay: Option<(&Path, &str)>,
    ) -> Arc<Analysis> {
        let mut files: BTreeMap<_, _> = nodes
            .filter(|(_, text)| crate::signatures::forwarded(text).is_none())
            .map(|(path, text)| (source_path(path), text))
            .collect();
        if files.is_empty() {
            return Arc::default();
        }
        let entries = files.keys().cloned().collect::<Vec<_>>();
        if let Some((path, text)) = overlay {
            files.insert(source_path(path), text);
        }
        let root = source_path(root);
        let mut state = self.0.lock().unwrap();
        if state.root != root {
            *state = Session {
                root,
                ..Session::default()
            };
        }
        let digest: [u8; 32] =
            Sha256::digest(serde_json::to_vec(&(&entries, &files)).unwrap()).into();
        let edits = state.previous.edits();
        if edits.as_ref().is_some_and(Vec::is_empty) && state.digest == digest {
            return state.previous.clone();
        }
        let edits = edits.filter(|_| !state.previous.uncertain);
        let revision = state.revision + 1;
        let mut request = serde_json::to_vec(
            &json!({ "entries": entries, "files": files, "revision": revision, "edits": edits }),
        )
        .unwrap();
        request.push(b'\n');
        state.revision = revision;
        for _ in 0..2 {
            let mut attempt = || -> io::Result<Analysis> {
                if state.helper.is_none() {
                    state.helper = Some(Helper::start(&state.root)?);
                }
                state
                    .helper
                    .as_mut()
                    .unwrap()
                    .ask(&request, revision, &entries)
            };
            if let Ok(analysis) = attempt() {
                state.digest = digest;
                state.previous = Arc::new(analysis);
                return state.previous.clone();
            }
            state.helper = None;
        }
        let message = "Gemma could not read this node’s types.".to_owned();
        Arc::new(Analysis {
            uncertain: true,
            results: entries
                .into_iter()
                .map(|path| (path, Err(message.clone())))
                .collect(),
            ..Analysis::default()
        })
    }
}

#[test]
fn after_a_checker_exit_the_new_process_gets_the_latest_edit() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().real().unwrap().join("project");
    fs::create_dir(&root).unwrap();
    let path = root.join("node.ts");
    let other = root.join("plain.js");
    fs::write(
        root.join("tsconfig.json"),
        json!({
            "extends": declarations().unwrap().join("tsconfig.json"),
            "compilerOptions": {"strict": false, "strictNullChecks": false}
        })
        .to_string(),
    )
    .unwrap();
    let checker = Checker::default();
    let read = |key: &str| {
        let text = format!(
            "import {{ field }} from '@gemma/ui';
            export default class {{
                inputs = 2;
                outputs = 1;
                execute(row: {{ n:number }}) {{ return {{ {key}: this.inputs + this.outputs }}; }}
            }}"
        );
        let result = checker.check(
            &root,
            [
                (
                    other.as_path(),
                    "export default class { execute() { return { label: 'ok' }; } }",
                ),
                (path.as_path(), text.as_str()),
            ]
            .into_iter(),
            None,
        );
        let plain = result.signature(&other).unwrap().unwrap();
        assert!(plain.outputs.keys().map(String::as_str).eq(["label"]));
        let signature = result.signature(&path).unwrap().unwrap();
        assert!(
            signature
                .fields
                .keys()
                .map(String::as_str)
                .eq(["inputs", "outputs"])
        );
        assert!(signature.outputs.keys().map(String::as_str).eq([key]));
    };
    read("before");
    read("changed");
    {
        let mut state = checker.0.lock().unwrap();
        let child = &mut state.helper.as_mut().unwrap().child;
        child.kill().unwrap();
        child.wait().unwrap();
    }
    read("after");
    fs::rename(&root, root.with_file_name("renamed")).unwrap();
}

#[test]
fn only_files_that_code_can_import_make_the_types_outdated() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().real().unwrap();
    fs::create_dir(root.join("nodes")).unwrap();
    fs::write(root.join("tsconfig.json"), "{}").unwrap();
    fs::write(root.join("byte.ts"), "export const byte = 2;").unwrap();
    let path = root.join("nodes/own.ts");
    let text = "import { byte } from '../byte';
        export default class { execute() { return { byte }; } }";
    fs::write(&path, text).unwrap();
    let nodes = [(path.as_path(), text)];
    let types = Checker::default().check(&root, nodes.into_iter(), None);
    assert!(types.signature(&path).unwrap().is_some());
    assert!(types.current());
    fs::write(root.join(".gemma-draft"), "").unwrap();
    fs::write(root.join("proof.txt"), "1").unwrap();
    assert!(types.current());
    fs::write(root.join("byte.tsx"), "").unwrap();
    assert!(!types.current());
}

#[test]
fn a_link_to_the_installed_types_does_not_hide_static_imports() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let current = folder.path().real().unwrap().join("current");
    gemma_shared::system::link(declarations().unwrap(), &current).unwrap();
    let root = folder.path().real().unwrap().join("project");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("tsconfig.json"),
        json!({ "extends": current.join("tsconfig.json") }).to_string(),
    )
    .unwrap();
    let file = root.join("own.ts");
    let code = "import { plate } from '@gemma/ui';
        export default class { display() { return plate(); } }";
    let analysis = Checker::default().check(&root, [(file.as_path(), code)].into_iter(), None);
    assert!(analysis.signature(&file).unwrap().is_some());
    assert!(!analysis.uncertain);
}
