use super::screen::{Does, Kind, Screen, Spot, dies_with_us, why};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    collections::BTreeMap,
    fs,
    io::{BufRead as _, BufReader, Write as _},
    net::{Ipv4Addr, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Deserialize)]
pub struct Seen {
    pub drawn: bool,
    pub saved: bool,
    pub troubles: BTreeMap<String, String>,
    pub cards: BTreeMap<String, [f32; 4]>,
    pub grips: BTreeMap<String, Spot>,
    pub paper: Vec<Spot>,
    pub chat: [f32; 4],
    pub projects: Vec<Spot>,
    pub inputs: BTreeMap<String, Spot>,
    pub outputs: BTreeMap<String, Spot>,
    pub handles: Vec<Grip>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Grip {
    pub keys: Vec<String>,
    pub drags: bool,
    pub types: bool,
    pub room: [f32; 4],
    pub spots: Vec<Spot>,
}

const SLACK: Duration = Duration::from_millis(20);
const KEPT: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Times {
    pub hand: Vec<f64>,
    pub touches: Vec<[f64; 2]>,
    pub picture: Vec<f64>,
    pub stuck: Vec<f64>,
    pub worst: Option<Slow>,
    pub waits: usize,
    pub lost: usize,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Slow {
    pub chain: Vec<Part>,
    pub ran: Vec<Ran>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Part {
    pub part: String,
    pub ms: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Ran {
    pub node: String,
    pub ms: f64,
}

pub fn copy(from: &Path, to: &Path) -> Does<()> {
    fs::create_dir_all(to).map_err(why)?;
    let all = fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?;
    for entry in all.flatten() {
        let (own, goal) = (entry.path(), to.join(entry.file_name()));
        if own.is_dir() {
            copy(&own, &goal)?;
        } else {
            fs::copy(&own, &goal).map_err(|e| format!("{}: {e}", own.display()))?;
        }
    }
    Ok(())
}

const INSTALLED: &str = "/var/tmp/gemma-feel-installed";

fn tidy() {
    for own in fs::read_dir(INSTALLED).into_iter().flatten().flatten() {
        let used = own.metadata().and_then(|about| about.modified());
        let spent = used.is_ok_and(|used| used.elapsed().is_ok_and(|time| time > KEPT));
        if spent {
            let _ = fs::remove_dir_all(own.path());
        }
    }
}

#[derive(Clone)]
pub struct Build {
    home: PathBuf,
    pub said: String,
}

impl Build {
    pub fn of([file, commit]: &[String; 2]) -> Does<Self> {
        let key = Path::new(file).file_name().and_then(|name| name.to_str());
        let key = key.ok_or("--gemma needs a file from feel/build.sh")?;
        let home = Path::new(INSTALLED).join(key.trim_end_matches(".tar.xz"));
        fs::create_dir_all(&home).map_err(why)?;
        let used = fs::File::open(&home).map_err(why)?;
        used.lock().map_err(why)?;
        used.set_modified(SystemTime::now()).map_err(why)?;
        let build = Self {
            home,
            said: String::new(),
        };
        if !build.program().exists() {
            tidy();
            build.install(Path::new(file))?;
        }
        drop(used);
        let version = surroundings(&build.program(), &build.home, "")
            .arg("version")
            .output()
            .map_err(why)?;
        let version = String::from_utf8_lossy(&version.stdout);
        Ok(Self {
            said: format!(
                "{}, the release as it is shipped, {}",
                version.trim(),
                commit
            ),
            ..build
        })
    }

    fn shelf(&self) -> PathBuf {
        self.home.join(".local/share/gemma")
    }

    fn program(&self) -> PathBuf {
        self.shelf().join("current/gemma")
    }

    fn install(&self, archive: &Path) -> Does<()> {
        let fresh = tempfile::Builder::new()
            .prefix("gemma-feel-new-")
            .tempdir_in("/var/tmp")
            .map_err(why)?;
        let mut tar = Command::new("tar");
        tar.arg("-xJf").arg(archive).arg("-C").arg(fresh.path());
        let done = tar.status().map_err(why)?;
        if !done.success() {
            return Err(format!("{} cannot be unpacked", archive.display()));
        }
        fs::create_dir_all(&self.home).map_err(why)?;
        let whole = fs::read_dir(fresh.path()).map_err(why)?.flatten().next();
        let whole = whole.ok_or("The archive is empty")?.path();
        let told = surroundings(&whole.join("program/gemma"), &self.home, "")
            .arg("install")
            .output()
            .map_err(why)?;
        if told.status.success() && self.program().exists() {
            return Ok(());
        }
        let said = [told.stdout, told.stderr].map(|own| String::from_utf8_lossy(&own).into_owned());
        Err(format!("Gemma is not installed: {}", said.concat()))
    }

    fn lend(&self, home: &Path) -> Does<PathBuf> {
        use std::os::unix::fs::symlink;
        for folder in [".local/share", ".local/bin"] {
            fs::create_dir_all(home.join(folder)).map_err(why)?;
        }
        symlink(self.shelf(), home.join(".local/share/gemma")).map_err(why)?;
        let sign = home.join(".local/bin/gemma");
        symlink(home.join(".local/share/gemma/current/gemma"), &sign).map_err(why)?;
        Ok(sign)
    }
}

pub struct Editor {
    home: tempfile::TempDir,
    pub root: PathBuf,
    gemma: PathBuf,
    program: Child,
    pub screen: Screen,
    pub ticks: Cell<bool>,
}

impl Drop for Editor {
    fn drop(&mut self) {
        unsafe { libc::killpg(self.program.id() as i32, libc::SIGTERM) };
        for _ in 0..40 {
            if matches!(self.program.try_wait(), Ok(Some(_))) {
                break;
            }
            sleep(Duration::from_millis(50));
        }
        unsafe { libc::killpg(self.program.id() as i32, libc::SIGKILL) };
        let _ = self.program.wait();
    }
}

fn allow(home: &Path, root: &Path) -> Does<()> {
    use std::os::unix::fs::MetadataExt as _;
    let seen = fs::metadata(root).map_err(why)?;
    let born = (seen.created().ok()).and_then(|born| born.duration_since(UNIX_EPOCH).ok());
    let born = born.unwrap_or_default();
    let id = format!(
        "{} {}.{:09}",
        seen.ino(),
        born.as_secs(),
        born.subsec_nanos()
    );
    let list = home.join(".local/state/gemma");
    fs::create_dir_all(&list).map_err(why)?;
    let place = json!([{"folder": root, "id": id, "files": ["workspace.json"]}]);
    fs::write(list.join("trusted.json"), place.to_string()).map_err(why)
}

fn surroundings(gemma: &Path, home: &Path, display: &str) -> Command {
    let quiet = Path::new("/usr/bin/bwrap").exists() && Path::new("/dev/snd").exists();
    let mut command = if quiet {
        let mut command = Command::new("/usr/bin/bwrap");
        command.args(["--dev-bind", "/", "/", "--tmpfs", "/dev/snd"]);
        if Path::new("/dev/input").exists() {
            command.args(["--tmpfs", "/dev/input"]);
        }
        command.args(["--die-with-parent", "--"]).arg(gemma);
        command
    } else {
        Command::new(gemma)
    };
    command
        .env_clear()
        .env("PATH", "/usr/local/bin:/usr/bin:/bin");
    command.env("HOME", home).env("LANG", "C.UTF-8");
    command.env("XDG_RUNTIME_DIR", home.join("run"));
    command.env("GEMMA_DOOR", home.join("door"));
    command.env("GPUI_X11_SCALE_FACTOR", "1");
    command.env("ALSA_CONFIG_PATH", "/dev/null");
    command.env("GEMMA_SITE", "http://127.0.0.1:9");
    command.env("DISPLAY", display).current_dir(home);
    command
}

impl Editor {
    pub fn open(build: &Build, project: &Path, kind: Kind) -> Does<Self> {
        use std::os::unix::{fs::PermissionsExt as _, process::CommandExt as _};
        let home = tempfile::Builder::new()
            .prefix("gemma-feel-")
            .tempdir_in("/var/tmp")
            .map_err(why)?;
        for folder in ["run", "door", ".config", ".cache/gemma"] {
            fs::create_dir_all(home.path().join(folder)).map_err(why)?;
        }
        for folder in ["run", "door"] {
            let own = fs::Permissions::from_mode(0o700);
            fs::set_permissions(home.path().join(folder), own).map_err(why)?;
        }
        let root = home.path().join("Documents/Gemma/Projects/Feel");
        copy(project, &root)?;
        allow(home.path(), &root)?;
        if let Some(known) = std::env::home_dir().map(|home| home.join(".cache/gemma")) {
            let own = home.path().join(".cache/gemma");
            if known.join("bun").is_dir() {
                std::os::unix::fs::symlink(known.join("bun"), own.join("bun")).map_err(why)?;
            }
            for folder in ["nodes", "texts"] {
                if known.join(folder).is_dir() {
                    copy(&known.join(folder), &own.join(folder))?;
                }
            }
        }
        let gemma = build.lend(home.path())?;
        let screen = Screen::open(kind)?;
        let log = fs::File::create(home.path().join("log")).map_err(why)?;
        let mut command = surroundings(&gemma, home.path(), &screen.name);
        command.env("GEMMA_PROJECT", &root);
        dies_with_us(&mut command);
        command.stdin(Stdio::null()).process_group(0);
        command.stdout(log.try_clone().map_err(why)?).stderr(log);
        let program = command.spawn().map_err(why)?;
        let editor = Self {
            root,
            gemma,
            home,
            program,
            screen,
            ticks: Cell::new(false),
        };
        editor.screen.fill()?;
        Ok(editor)
    }

    pub fn over(&mut self) -> bool {
        matches!(self.program.try_wait(), Ok(Some(_)))
    }

    pub fn memory(&self) -> PathBuf {
        self.home.path().join(".local/state/gemma")
    }

    pub fn log(&self) -> String {
        let log = fs::read_to_string(self.home.path().join("log")).unwrap_or_default();
        let own = log.lines().filter(|line| !line.contains("MESA"));
        let own: Vec<_> = own.collect();
        own[own.len().saturating_sub(6)..].join("\n")
    }

    pub fn worked(&self) -> Duration {
        let home = format!("HOME={}", self.home.path().display());
        let all = fs::read_dir("/proc").into_iter().flatten().flatten();
        let own = all.filter(|own| {
            let given = fs::read(own.path().join("environ")).unwrap_or_default();
            given
                .split(|byte| *byte == 0)
                .any(|own| own == home.as_bytes())
        });
        let ticks = own.filter_map(|own| {
            let told = fs::read_to_string(own.path().join("stat")).ok()?;
            let mut rest = told.rsplit_once(") ")?.1.split(' ').skip(11);
            let mut next = || rest.next()?.parse::<u64>().ok();
            Some(next()? + next()?)
        });
        Duration::from_millis(ticks.sum::<u64>() * 10)
    }

    fn door(&self) -> Option<(u16, u64)> {
        let folder = fs::read_dir(self.home.path().join("run/gemma")).ok()?;
        let mut doors = folder.flatten().map(|entry| entry.path());
        let door = doors.find(|path| path.extension().is_some_and(|kind| kind == "door"))?;
        serde_json::from_slice(&fs::read(door).ok()?).ok()
    }

    fn ask(&self, question: &Value) -> Does<Value> {
        let (port, word) = self.door().ok_or("The editor has no door")?;
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(why)?;
        let patience = Some(Duration::from_secs(8));
        stream.set_read_timeout(patience).map_err(why)?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        writeln!(reader.get_mut(), "{word}").map_err(why)?;
        reader.read_line(&mut line).map_err(why)?;
        writeln!(reader.get_mut(), "{question}").map_err(why)?;
        line.clear();
        reader.read_line(&mut line).map_err(why)?;
        serde_json::from_str(&line).map_err(why)
    }

    pub fn seen(&self, card: &str) -> Does<Seen> {
        let told = self.ask(&json!({"seconds": 0., "seek": card}))?;
        serde_json::from_value(told).map_err(|_| {
            "The window does not answer. Releases from before `just feel` cannot be used".into()
        })
    }

    pub fn times(&self, since: Instant) -> Does<Times> {
        let told =
            self.ask(&json!({"seconds": 0., "since": (since.elapsed() + SLACK).as_secs_f64()}))?;
        serde_json::from_value(told).map_err(why)
    }

    pub fn ready(&self, most: Duration) -> Does<Seen> {
        let begun = Instant::now();
        let mut last = String::from("it never drew a card");
        while begun.elapsed() < most {
            match self.seen("") {
                Ok(seen) if seen.drawn && !seen.cards.is_empty() => return Ok(seen),
                Ok(_) => {}
                Err(error) => last = error,
            }
            sleep(Duration::from_millis(100));
        }
        Err(format!("The project does not open: {last}\n{}", self.log()))
    }

    pub fn guest(&self) -> Does<Guest> {
        let mut command = surroundings(&self.gemma, self.home.path(), &self.screen.name);
        let notes = self.home.path().join("guest.log");
        let mut program = command
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(&notes).map_err(why)?)
            .spawn()
            .map_err(why)?;
        let hears = program.stdout.take().ok_or("The guest is mute")?;
        let mut guest = Guest {
            program,
            hears: BufReader::new(hears),
            notes,
            count: 0,
            mark: String::new(),
        };
        guest.ask(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "feel", "version": "1"}}),
        )?;
        let said = guest.tool("call_me", json!({"name": "Guest"}))?;
        let mark = said
            .split_once("Your mark is ")
            .and_then(|(_, rest)| rest.split_once(':'));
        guest.mark = mark.map(|(mark, _)| mark.to_owned()).unwrap_or_default();
        if guest.mark.is_empty() {
            return Err(format!("The guest got no mark: {said}"));
        }
        Ok(guest)
    }
}

pub struct Guest {
    program: Child,
    hears: BufReader<std::process::ChildStdout>,
    notes: PathBuf,
    count: u64,
    mark: String,
}

impl Drop for Guest {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

impl Guest {
    pub fn number(&self) -> i32 {
        self.program.id() as i32
    }

    fn say(&mut self, method: &str, params: &Value) -> Does<u64> {
        self.count += 1;
        let said = json!({"jsonrpc": "2.0", "id": self.count, "method": method, "params": params});
        let pipe = self.program.stdin.as_mut().ok_or("The guest is gone")?;
        writeln!(pipe, "{said}").map_err(why)?;
        Ok(self.count)
    }

    fn ask(&mut self, method: &str, params: Value) -> Does<Value> {
        let id = self.say(method, &params)?;
        loop {
            let mut line = String::new();
            if self.hears.read_line(&mut line).map_err(why)? == 0 {
                let notes = fs::read_to_string(&self.notes).unwrap_or_default();
                return Err(format!("The guest is gone. {}", notes.trim()));
            }
            let told: Value = serde_json::from_str(&line).map_err(why)?;
            if told["id"] == id {
                return Ok(told["result"].clone());
            }
        }
    }

    fn call(&self, tool: &str, mut with: Value) -> Value {
        if !self.mark.is_empty() {
            with["as"] = self.mark.as_str().into();
        }
        json!({"name": tool, "arguments": with})
    }

    pub fn sends(&mut self, tool: &str, with: Value) -> Does<()> {
        let call = self.call(tool, with);
        self.say("tools/call", &call).map(|_| ())
    }

    pub fn tool(&mut self, tool: &str, with: Value) -> Does<String> {
        let call = self.call(tool, with);
        let said = self.ask("tools/call", call)?;
        let text = said["content"][0]["text"].as_str().unwrap_or_default();
        match said["isError"].as_bool() {
            Some(true) => Err(format!("{tool}: {text}")),
            _ => Ok(text.to_owned()),
        }
    }
}
