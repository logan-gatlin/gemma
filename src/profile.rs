mod socket;

use crate::touch::{Numbers, Spread};
use gemma::profiler::{Recording, Row};
use gemma_shared::Real as _;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fmt::{self, Write as _},
    path::PathBuf,
};

pub use socket::{focus, serve};

const USAGE: &str = "\
Record what a running Gemma spends its time on.

  gemma profile [OPTIONS]

Start Gemma first and leave it running. Do the slow thing while this records.

  --seconds N   how long to record, from 0.1 to 60 (default 5)
  --json        print everything that was measured as JSON
  --pid N       which editor, if several are running
  --list        print the running editors, and record nothing";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub pid: u32,
    pub root: PathBuf,
    pub optimized: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Request {
    seconds: f64,
    #[serde(default)]
    seek: Option<String>,
    #[serde(default)]
    since: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Seen {
    pub drawn: bool,
    pub running: bool,
    pub saved: bool,
    pub troubles: BTreeMap<String, String>,
    pub zoom: f32,
    pub cards: BTreeMap<String, [f32; 4]>,
    pub grips: BTreeMap<String, [f32; 2]>,
    pub paper: Vec<[f32; 2]>,
    pub chat: [f32; 4],
    pub projects: Vec<[f32; 2]>,
    pub inputs: BTreeMap<String, [f32; 2]>,
    pub outputs: BTreeMap<String, [f32; 2]>,
    pub handles: Vec<Grip>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grip {
    pub keys: Vec<String>,
    pub drags: bool,
    pub types: bool,
    pub room: [f32; 4],
    pub spots: Vec<[f32; 2]>,
}

const SECONDS: std::ops::RangeInclusive<f64> = 0.1..=60.;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    #[serde(flatten)]
    pub editor: Hello,
    #[serde(flatten)]
    pub recording: Recording,
    pub touch: Numbers,
    pub state: Option<State>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub running: bool,
    pub ticks: u32,
    pub rate: f64,
    pub fault: Option<String>,
    pub nodes: BTreeMap<String, NodeInfo>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeInfo {
    pub kind: String,
    pub title: String,
    pub file: Option<PathBuf>,
}

pub enum Ask {
    Watch,
    State(gemma::profiler::Owner, std::sync::mpsc::Sender<State>),
    Seek(String, std::sync::mpsc::Sender<Seen>),
}

#[derive(Debug, PartialEq)]
struct Options {
    seconds: f64,
    json: bool,
    pid: Option<u32>,
    list: bool,
    help: bool,
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            seconds: 5.,
            json: false,
            pid: None,
            list: false,
            help: false,
        };
        let mut args = args.into_iter();
        while let Some(name) = args.next() {
            let mut value = || args.next().ok_or(format!("{name} needs a value"));
            match name.as_str() {
                "--seconds" => {
                    options.seconds = (value()?.parse().ok())
                        .filter(|seconds| SECONDS.contains(seconds))
                        .ok_or("--seconds must be from 0.1 to 60")?;
                }
                "--pid" => {
                    options.pid = Some(value()?.parse().map_err(|_| "--pid needs a number")?);
                }
                "--json" => options.json = true,
                "--list" => options.list = true,
                "--help" | "-h" => options.help = true,
                _ => return Err(format!("Unknown option {name}")),
            }
        }
        Ok(options)
    }
}

pub fn command(args: impl Iterator<Item = String>) -> i32 {
    match run(args) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("gemma profile: {error}");
            2
        }
    }
}

fn run(args: impl IntoIterator<Item = String>) -> Result<(), String> {
    let options = Options::parse(args)?;
    if options.help {
        println!("{USAGE}");
        return Ok(());
    }
    let editors = socket::editors()?;
    if options.list {
        print!("{}", list(editors.iter().map(|(hello, _)| hello)));
        return Ok(());
    }
    let hellos: Vec<_> = editors.iter().map(|(hello, _)| hello.clone()).collect();
    let root = crate::editor::project_root();
    let index = choose(&hellos, options.pid, &root.real().unwrap_or(root))?;
    let (_, connection) = editors.into_iter().nth(index).unwrap();
    let report = connection.record(Request {
        seconds: options.seconds,
        seek: None,
        since: None,
    })?;
    if options.json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    } else {
        print!("{report}");
    }
    Ok(())
}

fn list<'a>(editors: impl Iterator<Item = &'a Hello>) -> String {
    let line = |hello: &Hello| format!("{}  {}\n", hello.pid, hello.root.display());
    editors.map(line).collect()
}

fn choose(editors: &[Hello], pid: Option<u32>, root: &std::path::Path) -> Result<usize, String> {
    let matching = |test: &dyn Fn(&Hello) -> bool| -> Vec<usize> {
        let numbered = editors.iter().enumerate();
        numbered.filter(|(_, e)| test(e)).map(|(i, _)| i).collect()
    };
    if let Some(pid) = pid {
        let found = matching(&|e| e.pid == pid);
        return found
            .first()
            .copied()
            .ok_or(format!("No running editor has the pid {pid}. Try --list."));
    }
    if editors.is_empty() {
        return Err("Gemma is not running, or its build is too old. Start it first.".into());
    }
    let here = matching(&|e| e.root == root);
    let found = if here.is_empty() {
        matching(&|_| true)
    } else {
        here
    };
    match found[..] {
        [only] => Ok(only),
        _ => Err(format!(
            "Several editors are running. Choose one with --pid:\n{}",
            list(found.iter().map(|i| &editors[*i])).trim_end()
        )),
    }
}

const NODES: usize = 20;
const COLUMNS: [&str; 5] = [
    "execute",
    "preview",
    "display",
    "card: build",
    "card: paint",
];
const BACKGROUND: &str = "background";

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            editor,
            recording,
            touch,
            state,
        } = self;
        let seconds = recording.seconds;
        let share = |ms: f64| ms / seconds / 10.;
        writeln!(
            f,
            "Gemma {} in {}, {seconds:.1} s",
            editor.pid,
            editor.root.display()
        )?;
        if !editor.optimized {
            writeln!(f, "This is a debug build. Its Rust code is slower.")?;
        }
        let title = |id: &str| {
            let info = state.as_ref().and_then(|state| state.nodes.get(id));
            info.map_or(id.to_owned(), |info| info.title.clone())
        };
        let line = |f: &mut fmt::Formatter<'_>, name: &str, spread: &Spread| {
            writeln!(
                f,
                "{name}: {:.0} ms, 95 % within {:.0} ms, longest {:.0} ms ({} times)",
                spread.middle_ms, spread.p95_ms, spread.longest_ms, spread.count
            )
        };
        match &touch.picture {
            Some(picture) => line(f, "From hand to picture", picture)?,
            None => writeln!(f, "From hand to picture: nothing was changed")?,
        }
        if let Some(hand) = &touch.hand {
            line(f, "From hand to the thing under it", hand)?;
        }
        if let Some(worst) = &touch.worst {
            let said = worst.said(title);
            writeln!(f, "The longest, {:.0} ms: {said}", worst.longest())?;
            for part in &worst.chain {
                write!(f, "{:>9.1} ms  {}", part.ms, part.part)?;
                if part.times > 1 {
                    write!(f, ", {} times", part.times)?;
                }
                writeln!(f)?;
            }
            for ran in &worst.ran {
                let node = title(&ran.node);
                writeln!(
                    f,
                    "{:>9.1} ms    {} {node}, {} times",
                    ran.ms, ran.stage, ran.times
                )?;
            }
        }
        if touch.lost > 0 {
            writeln!(f, "No picture came: {} times", touch.lost)?;
        }
        if let Some(stuck) = &touch.stuck {
            line(f, "The window did not answer", stuck)?;
        }
        if let Some(gaps) = &touch.gaps {
            line(f, "Gaps between two pictures", gaps)?;
        }
        if let Some(ticks) = &touch.late_ticks {
            line(f, "Ticks came late by", ticks)?;
        }
        match state {
            None => writeln!(f, "The window did not answer. Its main thread is stuck.")?,
            Some(state) => {
                let ticks = recording.counters.get("ticks").copied().unwrap_or(0) as f64;
                let speed = ticks / seconds / f64::from(state.ticks);
                let what = if state.fault.is_some() {
                    "stopped by an error"
                } else if !state.running {
                    "paused"
                } else if ticks == 0. {
                    "asleep, nothing in the graph changes"
                } else {
                    "running"
                };
                writeln!(
                    f,
                    "Simulation {what}: {ticks} ticks, {speed:.2}× of {}× at {} Hz",
                    state.rate, state.ticks
                )?;
                if let Some(fault) = &state.fault {
                    writeln!(f, "  {fault}")?;
                }
            }
        }
        let whole = |name: &str| recording.rows.iter().find(|row| row.stage == name);
        if let Some(frame) = whole("frame") {
            writeln!(
                f,
                "Window: {:.1} frames/s, {:.1} ms each, 95% within {:.1} ms, longest {:.1} ms",
                frame.count as f64 / seconds,
                frame.avg_ms,
                frame.p95_ms.unwrap_or(frame.max_ms),
                frame.max_ms
            )?;
        } else {
            writeln!(f, "Window: nothing was drawn")?;
        }

        if let Some(queue) = whole("sound: tick to queue") {
            writeln!(
                f,
                "Sound reached the queue in {:.1} ms on average, 95% within {:.1} ms, longest {:.1} ms",
                queue.avg_ms,
                queue.p95_ms.unwrap_or(queue.max_ms),
                queue.max_ms
            )?;
        }
        if let Some(block) = whole("sound: block") {
            let lost = recording.counters.get("sound: lost blocks").unwrap_or(&0);
            writeln!(
                f,
                "Sound: {} blocks, longest {:.1} ms, {lost} lost",
                block.count, block.max_ms
            )?;
        }

        let mut nodes: BTreeMap<&str, [Option<&Row>; COLUMNS.len()]> = BTreeMap::new();
        for row in &recording.rows {
            if let Some(node) = &row.node
                && let Some(column) = COLUMNS.iter().position(|name| *name == row.stage)
            {
                nodes.entry(node).or_default()[column] = Some(row);
            }
        }
        let total = |rows: &[Option<&Row>; COLUMNS.len()]| -> f64 {
            rows.iter().flatten().map(|row| row.total_ms).sum()
        };
        let mut nodes: Vec<_> = nodes.into_iter().collect();
        nodes.sort_by(|(_, a), (_, b)| total(b).total_cmp(&total(a)));
        if !nodes.is_empty() {
            writeln!(f, "\nNodes: % of one core (longest single run in ms)")?;
            write!(f, "{:>7}", "total")?;
            for name in COLUMNS {
                write!(f, "{name:>17}")?;
            }
            writeln!(f, "  node")?;
        }
        for (id, rows) in nodes.iter().take(NODES) {
            write!(f, "{:>6.2}%", share(total(rows)))?;
            for row in rows {
                let cell = row.map_or("-".into(), |row| {
                    format!("{:.2}% ({:.2})", share(row.total_ms), row.max_ms)
                });
                write!(f, "{cell:>17}")?;
            }
            write!(f, "  {id}")?;
            let info = state.as_ref().and_then(|state| state.nodes.get(*id));
            if let Some(file) = info.and_then(|info| info.file.as_ref()) {
                let file = file.strip_prefix(&editor.root).unwrap_or(file);
                write!(f, "  {}", file.display())?;
            }
            writeln!(f)?;
        }
        if nodes.len() > NODES {
            let more = nodes.len() - NODES;
            writeln!(f, "        {more} more with --json")?;
        }

        let mut table = String::new();
        for row in &recording.rows {
            let stage = match &row.node {
                None => row.stage.clone(),
                Some(node) if row.stage == BACKGROUND => format!("{BACKGROUND}: {node}"),
                Some(_) => continue,
            };
            let p95 = row.p95_ms.unwrap_or(row.max_ms);
            write!(
                table,
                "{:>6.2}%{:>9}{:>10.3}{p95:>10.3}{:>10.3}  {stage}",
                share(row.total_ms),
                row.count,
                row.avg_ms,
                row.max_ms
            )?;
            table.push_str(if row.running {
                "  (still running)\n"
            } else {
                "\n"
            });
        }
        if !table.is_empty() {
            writeln!(f, "\nStages: % of one core. Some contain others.")?;
            writeln!(
                f,
                "{:>7}{:>9}{:>10}{:>10}{:>10}  stage",
                "total", "count", "avg ms", "p95 ms", "max ms"
            )?;
            write!(f, "{table}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello(pid: u32, root: &str) -> Hello {
        Hello {
            pid,
            root: root.into(),
            optimized: true,
        }
    }

    #[test]
    fn the_editor_of_this_project_comes_first() {
        let editors = [hello(1, "/a"), hello(2, "/b"), hello(3, "/b")];
        let choose = |n: usize, pid, root: &str| choose(&editors[..n], pid, root.as_ref());
        assert!(choose(0, None, "/a").unwrap_err().contains("not running"));
        assert_eq!(choose(1, None, "/elsewhere"), Ok(0));
        assert_eq!(choose(2, None, "/b"), Ok(1));
        assert!(choose(2, None, "/elsewhere").is_err());
        assert!(choose(3, None, "/b").unwrap_err().contains("--pid"));
        assert_eq!(choose(3, Some(3), "/a"), Ok(2));
        assert!(choose(3, Some(9), "/a").is_err());
    }

    #[test]
    fn options_are_checked() {
        let parse = |args: &[&str]| Options::parse(args.iter().map(|s| s.to_string()));
        assert_eq!(parse(&["--seconds", "0.5"]).unwrap().seconds, 0.5);
        for bad in [
            &["--seconds", "61"][..],
            &["--seconds", "NaN"],
            &["--pid"],
            &["x"],
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_report_ranks_nodes_and_names_their_files() {
        let row = |stage: &str, node: Option<&str>, total_ms| Row {
            stage: stage.into(),
            node: node.map(Into::into),
            count: 10,
            total_ms,
            avg_ms: total_ms / 10.,
            p95_ms: None,
            max_ms: total_ms,
            running: false,
        };
        let info = |file: &str| NodeInfo {
            kind: "k".into(),
            title: "K".into(),
            file: Some(file.into()),
        };
        let report = Report {
            editor: hello(1, "/p"),
            recording: Recording {
                seconds: 2.,
                rows: vec![
                    row("execute", Some("quick"), 30.),
                    row("execute", Some("heavy"), 20.),
                    row("display", Some("heavy"), 20.),
                    row("background", Some("quick"), 900.),
                    row("request: play", None, 60.),
                ],
                counters: [("ticks".into(), 1000)].into(),
            },
            touch: Numbers::default(),
            state: Some(State {
                running: true,
                ticks: 1000,
                rate: 1.,
                fault: None,
                nodes: [("heavy".into(), info("/p/nodes/heavy.js"))].into(),
            }),
        };
        let text = report.to_string();
        assert!(text.contains("0.50× of 1×"), "{text}");
        assert!(text.contains("heavy  nodes/heavy.js"), "{text}");
        assert!(text.contains("background: quick"), "{text}");
        assert!(text.find("heavy") < text.find("quick"), "{text}");
        let json = serde_json::to_string(&report).unwrap();
        let back: Report = serde_json::from_str(&json).unwrap();
        assert_eq!(back.to_string(), text);
    }
}
