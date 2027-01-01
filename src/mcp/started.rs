use super::{room::written, table::Content, wire};
use crate::release;
use gemma_shared::system;
use serde_json::{Value, json};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{self, BufRead as _, BufReader, Read as _, Write as _},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, LazyLock, mpsc},
    thread,
    time::Duration,
};

pub const NAME: &str = "Claude";
pub const STARTS: bool = cfg!(test);
pub const HOLD: &str = "hold";
pub const SEAT: &str = "GEMMA_SEAT";
const OWN: &str = "mcp__gemma__";
const LEAVES: Duration = Duration::from_secs(1);
const MOANS: usize = 4096;
const GONE: &str = "No conversation found";
const DAMAGED: &str = "--resume requires a valid session";
const KEPT: [&str; 3] = [
    "CLAUDE_CONFIG_DIR",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_GIT_BASH_PATH",
];
const FLAGS: &str = "-p --output-format stream-json --input-format stream-json --verbose --include-partial-messages --restricted --setting-sources= --strict-mcp-config --disable-slash-commands --no-chrome --permission-mode dontAsk --allowed-tools mcp__gemma";

#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    Off,
    Missing,
    SignedOut,
    Limit(Option<String>),
    Forgot,
    Unsafe,
    Old,
    NoNode,
    Failed(String),
}

#[derive(Debug, PartialEq)]
pub enum Heard {
    Begun(String),
    Reads,
    Opens,
    Words(String),
    Plans(String, usize),
    Closes,
    Rests(Result<(), Why>),
    Tries(Option<u64>),
    Gone(Why),
}

enum Asked {
    Turn(Vec<Content>),
    Stop,
}

pub struct Program(mpsc::Sender<Asked>, #[expect(dead_code)] Arc<()>);

#[derive(Clone)]
pub struct Talk {
    pub id: String,
    pub copied: bool,
}

#[derive(Default)]
struct Ear {
    writes: bool,
    plan: Option<(String, Option<usize>)>,
    full: bool,
    trouble: Option<(String, String)>,
}

fn names() -> &'static [&'static str] {
    match cfg!(windows) {
        true => &["claude.exe", "claude.cmd"],
        false => &["claude"],
    }
}

fn among(places: &[PathBuf]) -> Option<PathBuf> {
    let places = places.iter().filter(|place| place.is_absolute());
    let mut files = places.flat_map(|place| names().iter().map(|name| place.join(name)));
    files.find(|file| system::runs(file))
}

fn split(path: &OsStr) -> Vec<PathBuf> {
    env::split_paths(path).collect()
}

#[cfg(unix)]
fn told_by_shell() -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStrExt as _;
    const ASKS: Duration = Duration::from_secs(5);
    let usual = if cfg!(target_os = "macos") {
        "/bin/zsh"
    } else {
        "/bin/sh"
    };
    let shell = env::var_os("SHELL").filter(|shell| !shell.is_empty());
    let mut shell = Command::new(shell.unwrap_or_else(|| usual.into()));
    shell.args(["-l", "-i", "-c", "/usr/bin/env"]);
    shell.stdin(Stdio::null()).stdout(Stdio::piped());
    let Ok(mut shell) = system::session_apart(shell.stderr(Stdio::null())).spawn() else {
        return vec![];
    };
    let mut says = shell.stdout.take().expect("the pipe of a shell");
    let (tell, told) = mpsc::channel();
    thread::spawn(move || {
        let mut said = vec![];
        let _ = says.read_to_end(&mut said);
        let _ = tell.send(said);
    });
    let said = told.recv_timeout(ASKS).unwrap_or_default();
    system::end_group(&shell);
    let _ = shell.wait();
    let mut lines = said.split(|byte| *byte == b'\n');
    let path = lines.find_map(|line| line.strip_prefix(b"PATH="));
    path.map(|path| split(OsStr::from_bytes(path)))
        .unwrap_or_default()
}

#[cfg(not(unix))]
fn told_by_shell() -> Vec<PathBuf> {
    vec![]
}

fn usual() -> Vec<PathBuf> {
    let home = dirs::home_dir().into_iter();
    let own = home.flat_map(|home| [".local/bin", ".claude/local"].map(|own| home.join(own)));
    let own = own.chain(dirs::config_dir().map(|own| own.join("npm")));
    let all = ["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from);
    own.chain(all).collect()
}

pub fn found() -> Option<(PathBuf, OsString)> {
    static SHELL: LazyLock<Vec<PathBuf>> = LazyLock::new(told_by_shell);
    let path = env::var_os("PATH").unwrap_or_default();
    let mut places = split(&path);
    if let Some(claude) = among(&places) {
        return Some((claude, path));
    }
    places.extend(SHELL.iter().cloned());
    places.extend(usual());
    let claude = among(&places)?;
    Some((claude, env::join_paths(&places).unwrap_or(path)))
}

fn gemma() -> io::Result<PathBuf> {
    let own = env::current_exe().ok().filter(|own| own.is_file());
    own.map_or_else(release::program, Ok)
}

fn changes_who_pays(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_uppercase();
    (name.starts_with("ANTHROPIC_") || name.starts_with("CLAUDE")) && !KEPT.contains(&&*name)
}

fn whole(id: &str) -> bool {
    let parts: Vec<_> = id.split('-').collect();
    let hex = |part: &&str| part.bytes().all(|byte| byte.is_ascii_hexdigit());
    parts.iter().map(|part| part.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(hex)
}

fn began(folder: &Path, mark: &str, talk: Option<&Talk>) -> Result<Child, Why> {
    if talk.is_some_and(|talk| !whole(&talk.id)) {
        return Err(Why::Forgot);
    }
    let (claude, path) = found().ok_or(Why::Missing)?;
    let begun = || -> io::Result<_> {
        fs::create_dir_all(folder)?;
        let server = json!({"mcpServers": {"gemma": {
            "command": gemma()?,
            "args": ["mcp"],
            "env": {SEAT: mark, wire::PLACE: wire::place()?}
        }}});
        let mut program = Command::new(system::own()?);
        program.args(["mcp", HOLD]).arg(claude);
        program.args(FLAGS.split(' ')).args(["--tools", ""]);
        program.args(["--mcp-config", &server.to_string()]);
        if let Some(talk) = talk {
            program.args(["--resume", &talk.id]);
            if talk.copied {
                program.arg("--fork-session");
            }
        }
        for (name, _) in env::vars_os().filter(|(name, _)| changes_who_pays(name)) {
            program.env_remove(name);
        }
        program.env("PATH", path).current_dir(folder);
        program.stdin(Stdio::piped()).stdout(Stdio::piped());
        system::unseen(program.stderr(Stdio::piped())).spawn()
    };
    begun().map_err(|error| Why::Failed(error.to_string()))
}

fn ended(said: &str) -> Why {
    let lacks = ["No such file", "not found", "not recognized"];
    if said.contains("unknown option") {
        Why::Old
    } else if said.contains(DAMAGED) {
        Why::Forgot
    } else if said.contains("node") && lacks.iter().any(|lack| said.contains(lack)) {
        Why::NoNode
    } else {
        let line = said.lines().rfind(|line| !line.trim().is_empty());
        let line = line.map(|line| line.trim().chars().take(300).collect());
        Why::Failed(line.unwrap_or_else(|| "It closed without saying why.".into()))
    }
}

fn run(mut program: Child, asked: mpsc::Receiver<Asked>, tell: &impl Fn(Heard)) -> Why {
    let pipes = program.stdin.take().zip(program.stdout.take());
    let (mut asks, hears) = pipes.expect("the pipes of a program");
    let mut moans = program.stderr.take().expect("the pipe of a program");
    thread::spawn(move || {
        for (at, asked) in asked.into_iter().enumerate() {
            let line = match asked {
                Asked::Turn(parts) => turn(parts),
                Asked::Stop => json!({
                    "type": "control_request",
                    "request_id": format!("stop-{at}"),
                    "request": {"subtype": "interrupt"}
                }),
            };
            if writeln!(asks, "{line}").is_err() {
                return;
            }
        }
    });
    let moans = thread::spawn(move || {
        let mut said = vec![];
        let mut part = [0; 4096];
        while let Ok(count @ 1..) = moans.read(&mut part) {
            said.extend_from_slice(&part[..count]);
            said.drain(..said.len().saturating_sub(MOANS));
        }
        String::from_utf8_lossy(&said).into_owned()
    });
    let mut ear = Ear::default();
    for line in BufReader::new(hears).lines().map_while(Result::ok) {
        if let Ok(line) = serde_json::from_str(&line) {
            ear.hear(&line).into_iter().for_each(tell);
        }
    }
    let _ = program.wait();
    ended(&moans.join().unwrap_or_default())
}

impl Program {
    pub fn start(
        folder: PathBuf,
        mark: String,
        talk: Option<Talk>,
        tell: impl Fn(Heard) + Send + 'static,
    ) -> Self {
        let (ask, asked) = mpsc::channel();
        let lives = Arc::new(());
        let wanted = Arc::downgrade(&lives);
        thread::spawn(move || {
            found();
            if wanted.strong_count() == 0 {
                return;
            }
            let program = began(&folder, &mark, talk.as_ref());
            let why = program.map(|program| run(program, asked, &tell));
            tell(Heard::Gone(why.unwrap_or_else(|why| why)));
        });
        Self(ask, lives)
    }

    pub fn turn(&self, parts: Vec<Content>) {
        let _ = self.0.send(Asked::Turn(parts));
    }

    pub fn stop(&self) {
        let _ = self.0.send(Asked::Stop);
    }
}

fn turn(parts: Vec<Content>) -> Value {
    let parts = parts.into_iter().map(written);
    let parts = parts.map(|part| match part["picture"].as_str() {
        Some(data) => json!({"type": "image", "source": {
            "type": "base64",
            "media_type": super::kind(data),
            "data": data
        }}),
        None => json!({"type": "text", "text": part["text"]}),
    });
    let parts: Vec<_> = parts.collect();
    json!({"type": "user", "message": {"role": "user", "content": parts}})
}

impl Ear {
    fn hear(&mut self, line: &Value) -> Option<Heard> {
        let word = |key: &str| line[key].as_str().unwrap_or_default();
        if !line["parent_tool_use_id"].is_null() {
            return None;
        }
        match word("type") {
            "system" if word("subtype") == "init" => {
                let tools = line["tools"].as_array()?;
                let own = |tool: &Value| tool.as_str().is_some_and(|tool| tool.starts_with(OWN));
                Some(match tools.iter().all(own) {
                    false => Heard::Rests(Err(Why::Unsafe)),
                    true if tools.is_empty() => {
                        Heard::Rests(Err(Why::Failed("It did not find Gemma’s tools.".into())))
                    }
                    true => Heard::Begun(word("session_id").into()),
                })
            }
            "system" if word("subtype") == "api_retry" => {
                Some(Heard::Tries(line["error_status"].as_u64()))
            }
            "stream_event" => self.follow(&line["event"]),
            "rate_limit_event" => {
                self.full = line["rate_limit_info"]["status"] == "rejected";
                None
            }
            "assistant" => {
                if let Some(error) = line["error"].as_str() {
                    let said = line["message"]["content"][0]["text"].as_str();
                    self.trouble = Some((error.into(), said.unwrap_or_default().into()));
                }
                None
            }
            "result" => {
                self.writes = false;
                let trouble = self.trouble.take();
                let stopped = word("terminal_reason").starts_with("aborted");
                if line["is_error"] != true || stopped {
                    return Some(Heard::Rests(Ok(())));
                }
                Some(Heard::Rests(Err(self.why(line, trouble))))
            }
            _ => None,
        }
    }

    fn follow(&mut self, event: &Value) -> Option<Heard> {
        match event["type"].as_str()? {
            "message_start" => Some(Heard::Reads),
            "content_block_start" => {
                let block = &event["content_block"];
                self.writes = block["type"] == "text";
                let tool = block["name"]
                    .as_str()
                    .and_then(|name| name.strip_prefix(OWN));
                self.plan = (tool == Some("do")).then(Default::default);
                self.writes.then_some(Heard::Opens)
            }
            "content_block_delta" if self.writes => {
                let words = event["delta"]["text"].as_str()?;
                Some(Heard::Words(words.into()))
            }
            "content_block_delta" => {
                let (plan, told) = self.plan.as_mut()?;
                plan.push_str(event["delta"]["partial_json"].as_str()?);
                let (task, steps) = planned(plan)?;
                (told.replace(steps) != Some(steps)).then_some(Heard::Plans(task, steps))
            }
            "content_block_stop" => {
                let planned = self.plan.take().is_some();
                let wrote = std::mem::take(&mut self.writes);
                (wrote || planned).then_some(Heard::Closes)
            }
            _ => None,
        }
    }

    fn why(&self, line: &Value, trouble: Option<(String, String)>) -> Why {
        let errors = line["errors"].as_array().into_iter().flatten();
        let errors: Vec<_> = errors.filter_map(Value::as_str).collect();
        if errors
            .iter()
            .any(|e| e.contains(GONE) || e.contains(DAMAGED))
        {
            return Why::Forgot;
        }
        let (error, said) = trouble.unwrap_or_default();
        let until = said.split_once("resets ").map(|(_, at)| at.to_owned());
        match error.as_str() {
            "authentication_failed" => Why::SignedOut,
            "rate_limit" if self.full || until.is_some() => Why::Limit(until),
            _ => {
                let said = Some(said).filter(|said| !said.is_empty());
                let said = said.or_else(|| Some(line["result"].as_str()?.to_owned()));
                Why::Failed(said.unwrap_or_else(|| errors.join(" ")))
            }
        }
    }
}

fn planned(plan: &str) -> Option<(String, usize)> {
    let (_, task) = plan.split_once("\"task\":")?;
    let task = serde_json::Deserializer::from_str(task)
        .into_iter()
        .next()?;
    Some((task.ok()?, plan.matches("\"do\":").count()))
}

pub fn hold(mut words: impl Iterator<Item = String>) -> i32 {
    let Some(program) = words.next() else {
        return 2;
    };
    let mut program = Command::new(program);
    program.args(words);
    program.stdin(Stdio::piped()).stdout(Stdio::piped());
    let _ = system::lead_family();
    let mut program = match system::unseen(&mut program).spawn() {
        Ok(program) => program,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let pipes = program.stdin.take().zip(program.stdout.take());
    let (mut asks, mut hears) = pipes.expect("the pipes of a program");
    let (end, ends) = mpsc::channel();
    let ended = end.clone();
    thread::spawn(move || {
        let _ = io::copy(&mut io::stdin().lock(), &mut asks);
        drop(asks);
        let _ = end.send(false);
    });
    thread::spawn(move || {
        let _ = io::copy(&mut hears, &mut io::stdout().lock());
        let _ = ended.send(true);
    });
    if ends.recv() == Ok(false) {
        let _ = ends.recv_timeout(LEAVES);
    }
    let _ = program.kill();
    let _ = program.wait();
    system::end_family()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_with_a_tool_that_is_not_of_gemma_is_refused() {
        let init = |tools: &[&str]| {
            let line =
                json!({"type": "system", "subtype": "init", "session_id": "a", "tools": tools});
            Ear::default().hear(&line)
        };
        assert_eq!(init(&["mcp__gemma__look"]), Some(Heard::Begun("a".into())));
        for tools in [&["mcp__gemma__look", "Bash"][..], &["mcp__other__look"]] {
            assert_eq!(init(tools), Some(Heard::Rests(Err(Why::Unsafe))));
        }
        assert!(matches!(init(&[]), Some(Heard::Rests(Err(_)))));
    }

    #[test]
    fn a_batch_is_told_while_it_is_written() {
        let mut ear = Ear::default();
        let mut hear = |event: Value| ear.hear(&json!({"type": "stream_event", "event": event}));
        let mut told = vec![];
        hear(json!({
            "type": "content_block_start",
            "content_block": {"type": "tool_use", "name": "mcp__gemma__do"}
        }));
        for part in [
            "{\"task\": \"Draw",
            " clouds\", \"steps\": [{\"do",
            "\":\"place\"}, {\"do\":",
        ] {
            told.extend(hear(json!({
                "type": "content_block_delta",
                "delta": {"type": "input_json_delta", "partial_json": part}
            })));
        }
        assert_eq!(
            told,
            [0, 2].map(|steps| Heard::Plans("Draw clouds".into(), steps))
        );
        let end = hear(json!({"type": "content_block_stop"}));
        assert_eq!(end, Some(Heard::Closes));
    }

    #[test]
    fn claude_is_found_where_it_lies() {
        let place = tempfile::tempdir().unwrap();
        let claude = place.path().join(names()[names().len() - 1]);
        fs::write(&claude, "").unwrap();
        system::let_run(&fs::File::open(&claude).unwrap()).unwrap();
        assert_eq!(among(&[place.path().to_owned()]), Some(claude));
    }
}
