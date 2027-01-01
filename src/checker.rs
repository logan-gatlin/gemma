use crate::{SHIPPED, bun_command, libraries, signatures::NodeSignature};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gemma_shared::Real as _;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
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
        })
    }
}

type Answer = Result<Arc<NodeSignature>, String>;

#[derive(Deserialize)]
struct Reply {
    revision: u64,
    results: Vec<Answer>,
    dependencies: BTreeMap<PathBuf, String>,
}

#[derive(Clone, Default, PartialEq)]
pub struct Analysis {
    results: BTreeMap<PathBuf, Answer>,
    dependencies: BTreeMap<PathBuf, String>,
}

impl Eq for Analysis {}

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
        self.dependencies.keys()
    }

    pub fn current(&self) -> bool {
        self.dependencies
            .iter()
            .all(|(file, state)| match state.as_str() {
                "directory" => file.is_dir(),
                "file" => file.is_file(),
                "missing" => !file.exists(),
                hash => {
                    fs::read(file).is_ok_and(|bytes| STANDARD.encode(Sha256::digest(bytes)) == hash)
                }
            })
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
        let reset = !state.previous.current();
        if !reset && state.digest == digest {
            return state.previous.clone();
        }
        state.revision += 1;
        let revision = state.revision;
        let mut request = serde_json::to_vec(
            &json!({ "entries": entries, "files": files, "revision": revision, "reset": reset }),
        )
        .unwrap();
        request.push(b'\n');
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
