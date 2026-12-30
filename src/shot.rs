pub mod demos;
mod scene;
mod sheet;

use gemma_shared::Real as _;
pub use scene::Scene;
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    env, fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
    thread,
};

pub const USAGE: &str = "\
Draw nodes with the real editor and save a picture of each state.

  gemma shot [NODE]... [OPTIONS]

NODE is a node's file name (button), its full id (@gemma/basics#button) or, if
only one node has it, its title. The states come from shots.json next to a
package's package.json, or from nodes/shots.json. Without any NODE, every node is
drawn, and only sheet.png and the pictures that something is wrong with are kept.

  --state NAME       only this state (may be repeated)
  --arg KEY=JSON     draw one custom state with this constructor argument
  --set KEY=JSON     draw one custom state with this local input value
  --input PORT=JSON  the same, with this value on a cable to the input
  --at SECONDS       draw the simulation at exactly this time
  --zoom N           pixels per graph unit, from 0.25 to 4 (default 2)
  --out DIR          where the pictures go (default shots)
  --jobs N           editors to run at the same time
  --list             print the nodes and their states, and draw nothing

Prints the files and what went wrong in them. Exits with 1 if anything did.";

const UNSEEN: bool = cfg!(target_os = "linux");
const FILM: &str = "--film";
pub const VIEW: (u16, u16) = (1600, 1200);
const LARGE: usize = 300;
const TURN: usize = 40;

#[derive(Debug, Default, PartialEq)]
struct Options {
    nodes: Vec<String>,
    states: Vec<String>,
    custom: Option<gemma::Item>,
    at: Option<f64>,
    zoom: Option<f32>,
    out: Option<PathBuf>,
    jobs: Option<usize>,
    list: bool,
    help: bool,
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let (name, mut joined) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with("--") => {
                    (name.to_owned(), Some(value.to_owned()))
                }
                _ => (arg, None),
            };
            let mut value = || {
                joined
                    .take()
                    .or_else(|| args.next())
                    .ok_or_else(|| format!("{name} needs a value"))
            };
            fn number<T: std::str::FromStr>(name: &str, text: &str) -> Result<T, String> {
                text.parse()
                    .map_err(|_| format!("{name} needs a number, not {text:?}"))
            }
            fn pair(name: &str, text: &str) -> Result<(String, serde_json::Value), String> {
                let (key, value) = text
                    .split_once('=')
                    .ok_or_else(|| format!("{name} needs NAME=VALUE, not {text:?}"))?;
                let value = serde_json::from_str(value).unwrap_or_else(|_| value.into());
                Ok((key.to_owned(), value))
            }
            match name.as_str() {
                "--state" => options.states.push(value()?),
                "--arg" | "--set" => {
                    let (key, value) = pair(&name, &value()?)?;
                    let custom = options.custom.get_or_insert_default();
                    let map = if name == "--arg" {
                        &mut custom.args
                    } else {
                        &mut custom.values
                    };
                    map.get_or_insert_default().insert(key, value);
                }
                "--input" => {
                    let (key, value) = pair(&name, &value()?)?;
                    let custom = options.custom.get_or_insert_default();
                    scene::given(custom, key, value)?;
                }
                "--at" => {
                    let at: f64 = number(&name, &value()?)?;
                    if !(0. ..=3600.).contains(&at) {
                        return Err("--at must be from 0 to 3600 seconds".into());
                    }
                    options.at = Some(at);
                }
                "--zoom" => {
                    let zoom: f32 = number(&name, &value()?)?;
                    if !(0.25..=4.).contains(&zoom) {
                        return Err("--zoom must be from 0.25 to 4".into());
                    }
                    options.zoom = Some(zoom);
                }
                "--out" => options.out = Some(value()?.into()),
                "--jobs" => options.jobs = Some(number::<usize>(&name, &value()?)?.max(1)),
                "--list" => options.list = true,
                "--help" | "-h" => options.help = true,
                _ if name.starts_with('-') => return Err(format!("Unknown option {name}")),
                _ => options.nodes.push(name.clone()),
            }
            if joined.is_some() {
                return Err(format!("{name} takes no value"));
            }
        }
        if options.custom.is_some() && !options.states.is_empty() {
            return Err("--state draws a saved state. Leave out --set and --input.".into());
        }
        Ok(options)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Take {
    pub name: String,
    pub size: Option<(u32, u32)>,
    pub problems: Vec<String>,
}

impl Take {
    fn expect(&mut self, error: &str) {
        let before = self.problems.len();
        self.problems.retain(|problem| !problem.contains(error));
        if self.problems.len() == before {
            self.problems.push(format!("There is no error {error:?}"));
        }
        if self.size.is_none() && self.problems.is_empty() {
            self.problems.push("There is no picture".into());
        }
    }
}

pub type Scenes = Box<dyn Iterator<Item = Scene>>;

pub fn command(args: impl Iterator<Item = String>) -> Result<Scenes, i32> {
    let args: Vec<_> = args.collect();
    if args.first().is_some_and(|arg| arg == FILM) {
        let scenes = std::io::stdin().lines().map_while(Result::ok);
        return Ok(Box::new(scenes.map(|line| {
            serde_json::from_str(&line).expect("a scene from gemma shot")
        })));
    }
    Err(match run(args) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(error) => {
            eprintln!("gemma shot: {error}");
            2
        }
    })
}

fn run(args: Vec<String>) -> Result<bool, String> {
    let options = Options::parse(args)?;
    if options.help {
        println!("{USAGE}");
        return Ok(true);
    }
    let root = crate::editor::project_root();
    let showcase = scene::Showcase::open(&root)?;
    if options.list {
        print!("{showcase}");
        return Ok(true);
    }
    let out = options.out.clone().unwrap_or_else(|| "shots".into());
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let out = out.real().map_err(|e| format!("{}: {e}", out.display()))?;
    let whole = options.nodes.is_empty();
    let room = tempfile::Builder::new();
    let room = match Path::new("/var/tmp") {
        large if large.is_dir() => room.tempdir_in(large),
        _ => room.tempdir(),
    };
    let room = room.map_err(|e| format!("Cannot make a folder: {e}"))?;
    let folder = if whole { room.path() } else { &out };
    let scenes = showcase.scenes(&options, folder)?;
    let driver = UNSEEN.then(software).transpose()?;
    let _turn = (scenes.len() > LARGE).then(turn);
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let most = if UNSEEN { (cores / 2).clamp(1, 12) } else { 1 };
    let jobs = options
        .jobs
        .unwrap_or_else(|| most.min(scenes.len().div_ceil(3)))
        .min(scenes.len());
    let threads = (cores / jobs).clamp(1, 8);
    let library = scene::library(&scenes).map_err(|e| format!("Cannot write a node: {e}"))?;

    let set = Set {
        driver,
        threads,
        library: library.path(),
        scenes: Mutex::new(scenes.iter().cloned().collect()),
    };
    let takes = Mutex::new(vec![]);
    thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| film(&set, &|take| takes.lock().unwrap().push(take)));
        }
    });
    let mut takes = takes.into_inner().unwrap();
    takes.sort_by_key(|take| scenes.iter().position(|scene| scene.name == take.name));
    for take in &mut takes {
        let scene = scenes.iter().find(|scene| scene.name == take.name);
        if let Some(error) = scene.and_then(|scene| scene.error.as_ref()) {
            take.expect(error);
        }
    }

    let shown = env::current_dir()
        .ok()
        .and_then(|dir| Some(out.strip_prefix(dir).ok()?.to_owned()))
        .unwrap_or_else(|| out.clone());
    for take in &takes {
        if whole && take.problems.is_empty() {
            continue;
        }
        if whole && take.size.is_some() {
            let kept = file(&out, &take.name);
            fs::copy(file(folder, &take.name), &kept)
                .map_err(|e| format!("{}: {e}", kept.display()))?;
        }
        let file = file(&shown, &take.name);
        match take.size {
            Some((width, height)) => println!("{}  {width}x{height}", file.display()),
            None => println!("{}  not drawn", file.display()),
        }
        for problem in &take.problems {
            println!("  {}", problem.trim_end().replace('\n', "\n  "));
        }
    }
    let drawn: Vec<_> = takes
        .iter()
        .filter_map(|take| Some((take.name.as_str(), take.size?)))
        .collect();
    if drawn.len() > 1 {
        sheet::save(folder, &drawn, &out)?;
        println!(
            "{}  all {} together",
            shown.join("sheet.png").display(),
            drawn.len()
        );
    }
    let failed = takes.iter().filter(|take| !take.problems.is_empty());
    let failed: Vec<_> = failed.map(|take| take.name.as_str()).collect();
    if !failed.is_empty() {
        let (count, names) = (failed.len(), failed.join(", "));
        println!("{count} of {} have problems: {names}", takes.len());
    }
    Ok(failed.is_empty())
}

fn turn() -> Option<fs::File> {
    let file = fs::File::create(env::temp_dir().join("gemma-shot.lock")).ok()?;
    if file.try_lock().is_err() {
        eprintln!("Waiting for another large drawing on this computer");
        file.lock().ok()?;
    }
    Some(file)
}

struct Set<'a> {
    driver: Option<PathBuf>,
    threads: usize,
    library: &'a Path,
    scenes: Mutex<VecDeque<Scene>>,
}

impl Set<'_> {
    fn next(&self) -> Option<Scene> {
        self.scenes.lock().unwrap().pop_front()
    }
}

fn film(set: &Set, done: &dyn Fn(Take)) {
    while let Some(scene) = set.next() {
        let mut scene = Some(scene);
        if let Err(error) = shoot(&mut scene, set, done)
            && let Some(scene) = scene
        {
            done(Take {
                name: scene.name,
                size: None,
                problems: vec![error],
            });
        }
    }
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn display() -> Result<(Running, String), String> {
    let (width, height) = VIEW;
    let mut server = Command::new("Xvfb")
        .args(["-displayfd", "1", "-nolisten", "tcp", "-dpi", "96"])
        .args(["-screen", "0", &format!("{width}x{height}x24")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Cannot start Xvfb: {e}"))?;
    let output = server.stdout.take().unwrap();
    let server = Running(server);
    let mut number = String::new();
    let read = BufReader::new(output).read_line(&mut number);
    if read.is_err() || number.trim().is_empty() {
        return Err("Xvfb did not start".into());
    }
    Ok((server, format!(":{}", number.trim())))
}

fn software() -> Result<PathBuf, String> {
    let version = Command::new("Xvfb").arg("-version").output();
    version.map_err(|e| {
        format!("Cannot start Xvfb: {e}. Install xvfb (xorg-server-xvfb on Arch Linux).")
    })?;
    let driver = ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d"]
        .iter()
        .flat_map(|dir| fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("lvp_icd"))
        });
    driver.ok_or_else(|| {
        "No software Vulkan driver. Install mesa-vulkan-drivers (vulkan-swrast on Arch Linux)."
            .into()
    })
}

fn shoot(scene: &mut Option<Scene>, set: &Set, done: &dyn Fn(Take)) -> Result<(), String> {
    let program = env::current_exe().map_err(|e| e.to_string())?;
    let log = tempfile::tempfile().map_err(|e| e.to_string())?;
    let mut editor = Command::new(program);
    let mut _server = None;
    if let Some(driver) = &set.driver {
        let (server, display) = display()?;
        _server = Some(server);
        editor
            .env("DISPLAY", display)
            .env_remove("WAYLAND_DISPLAY")
            .env("GPUI_X11_SCALE_FACTOR", "1")
            .env("VK_DRIVER_FILES", driver)
            .env("VK_ICD_FILENAMES", driver)
            .env("LP_NUM_THREADS", set.threads.to_string())
            .env("ALSA_CONFIG_PATH", "/dev/null");
    }
    let mut editor = editor
        .args(["shot", FILM])
        .env("TZ", "UTC")
        .env("GEMMA_LIBRARY", set.library)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(log.try_clone().map_err(|e| e.to_string())?)
        .spawn()
        .map_err(|e| format!("Cannot start the editor: {e}"))?;
    let mut input = editor.stdin.take().unwrap();
    let output = editor.stdout.take().unwrap();
    let mut editor = Running(editor);
    let mut send = |scene: &Scene| {
        let _ = writeln!(input, "{}", serde_json::to_string(scene).unwrap());
    };
    scene.iter().for_each(&mut send);
    let mut drawn = 0;
    for line in BufReader::new(output).lines().map_while(Result::ok) {
        let Ok(take) = serde_json::from_str::<Take>(&line) else {
            continue;
        };
        done(take);
        drawn += 1;
        *scene = if drawn < TURN { set.next() } else { None };
        let Some(scene) = scene else {
            return Ok(());
        };
        send(scene);
    }
    if drawn > 0 && editor.0.wait().is_ok_and(|status| status.success()) {
        set.scenes.lock().unwrap().extend(scene.take());
        return Ok(());
    }
    Err(format!("The editor stopped.\n{}", tail(log)))
}

fn tail(mut log: fs::File) -> String {
    use std::io::{Read, Seek};
    let mut text = vec![];
    let _ = log.rewind();
    let _ = log.read_to_end(&mut text);
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<_> = text.lines().collect();
    lines[lines.len().saturating_sub(12)..].join("\n")
}

fn file(out: &Path, name: &str) -> PathBuf {
    out.join(format!("{name}.png"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(args: &[&str]) -> Result<Options, String> {
        Options::parse(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn arguments_accept_both_forms_and_bare_words() {
        let options = parse(&[
            "trig",
            "--arg",
            "unit=Degrees",
            "--set=copies=3",
            "--input",
            "value=[1,2,3]",
            "--zoom=3",
            "--at",
            "1.5",
        ])
        .unwrap();
        assert_eq!(options.nodes, ["trig"]);
        assert_eq!((options.zoom, options.at), (Some(3.), Some(1.5)));
        let custom = options.custom.unwrap();
        let values = custom.values.unwrap();
        assert_eq!(custom.args.unwrap()["unit"], json!("Degrees"));
        assert_eq!(values["copies"], json!(3));
        assert_eq!(custom.inputs["value"].as_deref(), Some("source1.color"));
    }

    #[test]
    fn mistakes_in_arguments_are_named() {
        for (args, reason) in [
            (&["--zoom"][..], "needs a value"),
            (&["--zoom", "big"], "needs a number"),
            (&["--zoom", "9"], "0.25 to 4"),
            (&["--at", "-1"], "0 to 3600"),
            (&["--set", "pressed"], "NAME=VALUE"),
            (&["--list=yes"], "takes no value"),
            (&["--colour"], "Unknown option"),
            (&["--state", "on", "--set", "a=1"], "--state"),
        ] {
            let error = parse(args).unwrap_err();
            assert!(error.contains(reason), "{args:?}: {error}");
        }
    }
}
