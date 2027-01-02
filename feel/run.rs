use super::{
    cases::{CASES, Case, Entry, SHORT, STEADY, Stage, repeat},
    editor::{Build, Editor, copy},
    projects,
    screen::{Does, Kind, SIZE, Shot, Spot, no_card},
    table::{self, Book, Row, card, cores},
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread::{self, sleep},
    time::{Duration, Instant},
};

const USAGE: &str = "\
Use the Gemma that is shipped like a person on a private screen and measure how soon it answers.

  just feel [OPTIONS] [NAME...]

  NAME              only this case, or all whose name holds this
  --list            print the cases with the part each is in
  --part N          only this part, which ends within 50 seconds on a computer with a graphics card
  --against COMMIT  the release of this commit too, used in turns with this one
  --short           only what matters most, and nothing more after two minutes
  --slow N          repeat entry N of `gemma slow`, and nothing else
  --rounds N        how often to do everything (default 1)
  --raw             every single touch as Gemma counts it and as it comes to the screen
  --xvfb            the plain screen, even where a better one could be had
  --gemma FILE WHAT the release to use and what to call it, from feel/build.sh
  --judge FILE WHAT the release that tells what the end must look like (default: the one measured)
  --before          count this run as the one to compare with
  --install         unpack the release and end
  --join            put the tables of all parts in --out together
  --projects DIR    where the real projects are (default target/feel/projects)
  --out DIR         where rows and pictures go (default target/feel/seen)";

const EDGE: f32 = 6.;
const REMEMBERS: &str = "box";
const WRONG: f64 = 0.12;
const TICKS: [&str; 4] = ["films", "cube-ticking", "stars-running", "running"];
const SHORTLY: Duration = Duration::from_secs(110);
const BEGINS: Duration = Duration::from_secs(30);
const JUDGES: Duration = Duration::from_secs(43);
const ENDS: Duration = Duration::from_secs(48);

pub struct Options {
    names: Vec<String>,
    gemma: [String; 2],
    against: Option<[String; 2]>,
    judge: Option<[String; 2]>,
    rounds: usize,
    raw: bool,
    short: bool,
    slow: Option<String>,
    part: Option<u8>,
    before: bool,
    install: bool,
    join: bool,
    kind: Kind,
    projects: PathBuf,
    pub out: PathBuf,
    begun: Instant,
}

impl Options {
    fn hurries(&self, after: Duration) -> bool {
        self.part.is_some() && self.begun.elapsed() > after
    }
}

struct Still {
    project: PathBuf,
    cards: BTreeMap<String, [f32; 4]>,
    alive: Vec<String>,
    settled: bool,
    ticks: bool,
    first: Shot,
    last: Shot,
    ended: Spot,
    mouse: Spot,
}

struct Outcome {
    row: Row,
    still: Option<Still>,
}

fn options(mut words: impl Iterator<Item = String>) -> Does<Option<Options>> {
    let mut options = Options {
        names: vec![],
        gemma: Default::default(),
        against: None,
        judge: None,
        rounds: 1,
        raw: false,
        short: false,
        slow: None,
        part: None,
        before: false,
        install: false,
        join: false,
        kind: Kind::best(),
        projects: "target/feel/projects".into(),
        out: "target/feel/seen".into(),
        begun: Instant::now(),
    };
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(format!("{word} needs a value"));
        let number = |text: String| {
            let number = text.parse::<u8>();
            number.map_err(|_| format!("{word} needs a number"))
        };
        match word.as_str() {
            "--list" => {
                for case in CASES {
                    println!("{:2}  {}", case.part, case.name);
                }
                return Ok(None);
            }
            "--parts" => {
                println!("{}", CASES.iter().map(|case| case.part).max().unwrap_or(0));
                return Ok(None);
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(None);
            }
            "--against" => options.against = Some([value()?, value()?]),
            "--judge" => options.judge = Some([value()?, value()?]),
            "--slow" => options.slow = Some(format!("slow-{}", value()?)),
            "--raw" => options.raw = true,
            "--short" => options.short = true,
            "--xvfb" => options.kind = Kind::Plain,
            "--before" => options.before = true,
            "--install" => options.install = true,
            "--join" => options.join = true,
            "--part" => options.part = Some(number(value()?)?),
            "--rounds" => options.rounds = number(value()?)?.into(),
            "--gemma" => options.gemma = [value()?, value()?],
            "--projects" => options.projects = value()?.into(),
            "--out" => options.out = value()?.into(),
            word if word.starts_with('-') => return Err(format!("Unknown option {word}")),
            _ => options.names.push(word),
        }
    }
    Ok(Some(options))
}

fn project(options: &Options, name: &str) -> Does<PathBuf> {
    let made = Path::new("target/feel/made").join(name);
    let build = match name {
        "stars-running" => {
            projects::stars(&made, &options.projects)?;
            return Ok(made);
        }
        "canvas" => projects::canvas,
        "running" => projects::running,
        "films" => projects::films,
        "points" => projects::points,
        _ => {
            let real = options.projects.join(name);
            let there = real.join("workspace.json").exists();
            return there
                .then_some(real)
                .ok_or(format!("There is no project {name}"));
        }
    };
    build(&made)?;
    Ok(made)
}

fn inside([x, y, wide, tall]: [f32; 4]) -> Option<[usize; 4]> {
    let [right, bottom] = SIZE.map(f32::from);
    let edges = [
        (x + EDGE).max(4.),
        (y + EDGE).max(64.),
        (x + wide - EDGE).min(right - 4.),
        (y + tall - EDGE).min(bottom - 74.),
    ];
    let [left, top, right, bottom] = edges.map(f32::round);
    let large = right - left >= 24. && bottom - top >= 24.;
    large.then(|| [left, top, right, bottom].map(|n| n as usize))
}

fn visit(editor: &Editor) -> Does<impl Drop + use<>> {
    struct Leaves(Arc<AtomicBool>, Option<thread::JoinHandle<()>>);
    impl Drop for Leaves {
        fn drop(&mut self) {
            self.0.store(true, Relaxed);
            let _ = self.1.take().map(thread::JoinHandle::join);
        }
    }
    let (mut guest, done) = (editor.guest()?, Arc::new(AtomicBool::new(false)));
    let ends = done.clone();
    let works = thread::spawn(move || {
        let asks = [
            ("look", serde_json::json!({})),
            ("find", serde_json::json!({"what": "glow"})),
            ("look", serde_json::json!({"at": "canvas"})),
        ];
        for (tool, with) in asks.iter().cycle() {
            if ends.load(Relaxed) || guest.tool(tool, with.clone()).is_err() {
                break;
            }
            sleep(Duration::from_millis(150));
        }
    });
    Ok(Leaves(done, Some(works)))
}

fn rest(editor: &Editor) -> Does<(Shot, Instant, bool)> {
    let bare = no_card();
    let late = Instant::now() + Duration::from_secs(if bare { 150 } else { 10 });
    let mut last: Option<(Shot, Instant)> = None;
    let mut quiet = 0;
    loop {
        let (begun, before) = (Instant::now(), editor.worked());
        let most = Duration::from_secs(if editor.ticks.get() { 2 } else { 5 });
        let (shot, at) = editor.screen.still(Duration::from_millis(450), most)?;
        let worked = editor.worked().saturating_sub(before);
        quiet = if worked < begun.elapsed() / 8 {
            quiet + 1
        } else {
            0
        };
        last = last.filter(|last| last.0 == shot).or(Some((shot, at)));
        let calm = !bare || editor.ticks.get() || quiet > 1;
        let spent = Instant::now() > late;
        if spent && !calm {
            editor.ticks.set(true);
        }
        let done = calm && editor.seen("")?.drawn;
        if done || spent {
            let (shot, at) = last.ok_or("There is no picture")?;
            return Ok((shot, at, done));
        }
    }
}

fn play(
    (build, kind): (&Build, Kind),
    editor: &Editor,
    case: &Case,
    entry: Option<&Entry>,
    keep: &Path,
) -> Does<Outcome> {
    let now = Instant::now();
    let guest = case.guest.then(|| visit(editor)).transpose()?;
    let mut stage = Stage {
        entry,
        editor,
        build,
        kind,
        begun: now,
        ended: now,
        moving: vec![],
        single: vec![],
        shown: vec![],
        answers: false,
    };
    (case.does)(&mut stage)?;
    let screen = &editor.screen;
    let most = Duration::from_secs(5);
    sleep(Duration::from_millis(300));
    let most_late = Duration::from_secs(if no_card() { 50 } else { 25 });
    while !editor.seen("")?.drawn && stage.ended.elapsed() < most_late {
        sleep(Duration::from_millis(20));
    }
    let mut times = editor.times(stage.begun)?;
    while times.waits > 0 && stage.ended.elapsed() < most_late {
        sleep(Duration::from_millis(100));
        times = editor.times(stage.begun)?;
    }
    if stage.answers && times.hand.is_empty() {
        return Err("The editor did not answer the input".into());
    }
    drop(guest);
    let (first, settled, done) = rest(editor)?;
    let rested = screen.at();
    let quiet = settled.elapsed() >= Duration::from_millis(400);
    let settles = settled.saturating_duration_since(stage.ended);
    let Stage {
        moving,
        single,
        shown,
        begun,
        ended,
        ..
    } = stage;
    let ms = |time: Duration| time.as_secs_f64() * 1000.;
    let mut gaps = vec![];
    let held = moving
        .iter()
        .map(|[_, to]| to.saturating_duration_since(begun));
    let held = held.max().unwrap_or_default();
    for [from, to] in moving {
        let mut last = from;
        for at in screen.frames(from, to).into_iter().chain([to]) {
            gaps.push(ms(at - last));
            last = at;
        }
    }
    let frames = screen.frames(begun, ended + most);
    let outside = single.iter().filter_map(|at| {
        let next = frames.iter().find(|frame| *frame > at)?;
        Some(ms(*next - *at))
    });
    let outside = outside.chain(shown.into_iter().map(ms)).collect();
    let ends = single.iter().skip(1).copied().chain([ended + most]);
    let raw = single.iter().zip(ends).map(|(at, end)| {
        let own: Vec<_> = frames
            .iter()
            .filter(|own| *own > at && *own < &end)
            .collect();
        [own.first(), own.last()].map(|own| own.map_or(0., |own| ms(**own - *at)))
    });
    let raw = raw.collect();
    let seen = editor.seen("")?;
    if let Some(spot) = seen.paper.first() {
        screen.glide(*spot, 60)?;
        screen.click(1)?;
    }
    let mut seen = editor.seen("")?;
    for _ in 0..if no_card() { 900 } else { 200 } {
        if seen.saved {
            break;
        }
        sleep(Duration::from_millis(100));
        seen = editor.seen("")?;
    }
    if !seen.saved {
        return Err("The project is never saved".into());
    }
    let (last, ..) = rest(editor)?;
    let mut later = vec![];
    for pause in [150, 250, 900, 2000] {
        if quiet && later.len() > 1 {
            break;
        }
        sleep(Duration::from_millis(pause));
        later.push(screen.shot()?);
    }
    let alive = seen.cards.iter().filter(|(_, room)| {
        let room = inside(**room);
        room.is_some_and(|room| {
            !quiet && last.differs(&first, room, [0, 0]) > 0.
                || later
                    .iter()
                    .any(|later| last.differs(later, room, [0, 0]) > 0.)
        })
    });
    let alive = alive.map(|(id, _)| id.clone()).collect();
    let copied = keep.join(case.name);
    let _ = fs::remove_dir_all(&copied);
    copy(&editor.root, &copied)?;
    Ok(Outcome {
        row: Row {
            name: case.name.into(),
            times,
            gaps,
            held: (!held.is_zero()).then_some(ms(held)),
            outside,
            raw,
            settles: quiet.then_some(ms(settles)),
            soon: case.soon,
            bare: no_card(),
            ..Row::default()
        },
        still: Some(Still {
            project: copied,
            cards: seen.cards,
            alive,
            settled: quiet && done,
            ticks: editor.ticks.get(),
            first,
            last,
            ended: rested,
            mouse: screen.at(),
        }),
    })
}

fn measure(
    side: &Side,
    cases: &[&'static Case],
    options: &Options,
    keep: &Path,
    book: &mut Book,
) -> Vec<Outcome> {
    let (mut all, start) = (vec![], Instant::now());
    let entry = options.slow.as_ref().and_then(|name| {
        let told = fs::read(options.projects.join(format!("{name}.json"))).ok()?;
        let told: serde_json::Value = serde_json::from_slice(&told).ok()?;
        serde_json::from_value::<Entry>(told["slow"].clone()).ok()
    });
    for group in cases.chunk_by(|a, b| a.project == b.project) {
        let mut editor = None;
        for case in group {
            let begun = Instant::now();
            if options.short && begun - start > SHORTLY || options.hurries(BEGINS) {
                println!("{} was left out, there was no time for it", case.name);
                continue;
            }
            let done = (|| {
                let open = match editor.take() {
                    Some(editor) => editor,
                    None => {
                        let editor = Editor::open(
                            &side.build,
                            &project(options, case.project)?,
                            options.kind,
                        )?;
                        editor.ticks.set(TICKS.contains(&case.project));
                        let seen = editor.ready(Duration::from_secs(90))?;
                        if !seen.troubles.is_empty() {
                            let whole = [0, 0, SIZE[0].into(), SIZE[1].into()];
                            let path = options.out.join(format!("{}-trouble.png", case.project));
                            editor.screen.shot()?.keep(&path, whole);
                        }
                        for (id, trouble) in &seen.troubles {
                            println!("{}: {id} has trouble: {trouble}", case.project);
                        }
                        rest(&editor)?;
                        editor
                    }
                };
                let outcome = play(
                    (&side.build, options.kind),
                    &open,
                    case,
                    entry.as_ref(),
                    keep,
                )
                .map_err(|error| {
                    let _ = open.screen.shot().map(|shot| {
                        let [wide, tall] = SIZE.map(usize::from);
                        shot.keep(
                            &options.out.join(format!("{}-failed.png", case.name)),
                            [0, 0, wide, tall],
                        );
                    });
                    format!("{error}\n{}", open.log())
                })?;
                editor = Some(open);
                Ok(outcome)
            })();
            let done: Does<Outcome> = done;
            let mut outcome = done.unwrap_or_else(|error| Outcome {
                row: Row {
                    name: case.name.into(),
                    soon: case.soon,
                    bare: no_card(),
                    wrong: vec![format!("could not be done: {error}")],
                    right: Some(false),
                    ..Row::default()
                },
                still: None,
            });
            outcome.row.before = side.before;
            outcome.row.head.clone_from(&side.head);
            outcome.row.took = begun.elapsed().as_secs_f64();
            println!("{}", outcome.row.line());
            book.write(&outcome.row);
            all.push(outcome);
        }
    }
    all
}

fn judge(build: &Build, outcome: &mut Outcome, options: &Options) -> Does<()> {
    let out = &options.out;
    let Some(still) = outcome.still.take() else {
        return Ok(());
    };
    if options.hurries(JUDGES) {
        return Ok(());
    }
    let fresh = Editor::open(build, &still.project, options.kind)?;
    fresh.ticks.set(still.ticks);
    fresh.ready(Duration::from_secs(90))?;
    let late = Instant::now() + Duration::from_secs(if no_card() { 90 } else { 5 });
    let hand = &fresh.screen;
    let (shots, off) = loop {
        hand.jump(still.ended)?;
        let (before, ..) = rest(&fresh)?;
        hand.jump(still.mouse)?;
        hand.click(1)?;
        sleep(Duration::from_millis(300));
        let (after, ..) = rest(&fresh)?;
        let seen = fresh.seen("")?;
        let quiet = still
            .cards
            .iter()
            .filter(|(id, _)| !still.alive.contains(id) && **id != REMEMBERS);
        let off = quiet.filter_map(|(id, room)| {
            let there = *seen.cards.get(id).unwrap_or(&[-99.; 4]);
            let by = [0, 1].map(|i| (there[i] - room[i]).round() as isize);
            let same = by.iter().all(|by| by.abs() <= 3)
                && (2..4).all(|i| (there[i] - room[i]).abs() <= 3.);
            let own = inside(*room)?;
            let differs = |own_shot: &Shot, shot: &Shot| match same {
                true => own_shot.differs(shot, own, by),
                false => 1.,
            };
            Some((
                id,
                [
                    differs(&still.last, &after),
                    differs(&still.first, &before).min(differs(&still.first, &after)),
                ],
            ))
        });
        let off: Vec<_> = off.collect();
        let good = |(_, [last, first]): &(_, [f64; 2])| {
            *last <= WRONG && (!still.settled || *first <= WRONG)
        };
        if off.iter().all(good) || Instant::now() > late {
            break ([before, after], off);
        }
        if options.hurries(ENDS) {
            return Ok(());
        }
        sleep(Duration::from_millis(500));
    };
    for (id, [last, first]) in off {
        if last > WRONG {
            outcome.row.wrong.push(format!(
                "{id} is not what the project gives ({:.0} %)",
                last * 100.
            ));
        } else if still.settled && first > WRONG {
            outcome.row.wrong.push(format!(
                "{id} is right only after the next move ({:.0} %)",
                first * 100.
            ));
        }
    }
    let whole = [0, 0, SIZE[0].into(), SIZE[1].into()];
    let name = &outcome.row.name;
    still.last.keep(&out.join(format!("{name}.png")), whole);
    if !outcome.row.wrong.is_empty() {
        let [before, after] = &shots;
        for (what, shot) in [
            ("first", &still.first),
            ("fresh-first", before),
            ("fresh", after),
        ] {
            shot.keep(&out.join(format!("{name}-{what}.png")), whole);
        }
    }
    outcome.row.right = Some(outcome.row.wrong.is_empty());
    Ok(())
}

struct Side {
    build: Build,
    head: String,
    before: bool,
}

fn side(given: &[String; 2], before: bool, options: &Options) -> Does<Side> {
    let build = Build::of(given)?;
    let [wide, tall] = SIZE;
    let head = format!(
        "{}. {}. {wide}x{tall} at 60 Hz on {}. {} cores.",
        build.said,
        card(),
        options.kind.said(),
        cores()
    );
    Ok(Side {
        build,
        head,
        before,
    })
}

fn run(options: &Options) -> Does<bool> {
    if options.join {
        return table::join(&options.out);
    }
    let own = side(&options.gemma, options.before, options)?;
    if options.install {
        println!("{}", own.head);
        return Ok(true);
    }
    let other = options.against.as_ref();
    let other = other.map(|other| side(other, true, options)).transpose()?;
    let wanted = |case: &&'static Case| {
        let named = options.names.iter().any(|name| {
            let whole = CASES.iter().any(|case| case.name == name);
            case.name == name || !whole && case.name.contains(&**name)
        });
        (options.names.is_empty() || named)
            && options.part.is_none_or(|part| part == case.part)
            && (!options.short || SHORT.contains(&case.name))
    };
    let mut cases: Vec<_> = CASES.iter().filter(wanted).collect();
    if let Some(name) = &options.slow {
        let name: &'static str = name.clone().leak();
        cases = vec![Box::leak(Box::new(Case {
            name,
            project: name,
            does: repeat,
            soon: STEADY,
            guest: false,
            part: 0,
        }))];
    }
    if cases.is_empty() {
        return Err("There is no such case. See --list.".into());
    }
    fs::create_dir_all(&options.out).map_err(|e| e.to_string())?;
    let keep = tempfile::Builder::new()
        .prefix("gemma-feel-kept-")
        .tempdir_in("/var/tmp");
    let keep = keep.map_err(|e| e.to_string())?;
    let mut name = match (options.part, options.names.as_slice()) {
        (Some(part), _) => format!("part-{part}"),
        (None, []) => "all".into(),
        (None, names) => names.join("-"),
    };
    if options.before {
        name += "-before";
    }
    let mut book = Book::open(&options.out.join(format!("{name}.rows")))?;
    for side in [Some(&own), other.as_ref()].into_iter().flatten() {
        println!("{}", side.head);
    }
    println!("{}", Row::titles());
    let (mut all, mut before) = (vec![], vec![]);
    for round in 0..options.rounds {
        let folder = keep.path().join(round.to_string());
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        all.extend(measure(&own, &cases, options, &folder, &mut book));
        if let Some(other) = &other {
            let folder = folder.join("other");
            before.extend(measure(other, &cases, options, &folder, &mut book));
        }
    }
    let book = Mutex::new(book);
    let judges = options.judge.as_ref().map(Build::of).transpose()?;
    let judges = judges.as_ref().unwrap_or(&own.build);
    let judged = if options.before { 0 } else { all.len() };
    for some in all[..judged].chunks_mut(if no_card() { 5 } else { 2 }) {
        thread::scope(|scope| {
            for outcome in some {
                scope.spawn(|| {
                    if let Err(error) = judge(judges, outcome, options)
                        && !options.hurries(ENDS)
                    {
                        let wrong = format!("could not be compared: {error}");
                        outcome.row.wrong.push(wrong);
                        outcome.row.right = Some(false);
                    }
                    outcome.row.tell();
                    book.lock().unwrap().write(&outcome.row);
                });
            }
        });
    }
    for Row {
        name,
        times,
        raw,
        outside,
        ..
    } in all.iter().map(|own| &own.row).filter(|_| options.raw)
    {
        let each = |times: &[f64]| {
            let all = times.iter().map(|ms| format!("{ms:.0}"));
            all.collect::<Vec<_>>().join(" ")
        };
        if raw.is_empty() && !outside.is_empty() {
            println!("{name}: colour on screen {}", each(outside));
            continue;
        }
        let [first, last] = [0, 1].map(|i| raw.iter().map(|own| own[i]).collect::<Vec<_>>());
        println!("{name}: hand {}", each(&times.hand));
        println!("{name}: first frame outside {}", each(&first));
        println!("{name}: picture {}", each(&times.picture));
        println!("{name}: last frame outside {}", each(&last));
    }
    let all = all.into_iter().chain(before).map(|own| own.row);
    Ok(table::whole(&all.collect::<Vec<_>>()))
}

pub fn command(words: impl Iterator<Item = String>) -> i32 {
    match options(words).and_then(|options| options.map_or(Ok(true), |options| run(&options))) {
        Ok(good) => i32::from(!good),
        Err(error) => {
            eprintln!("feel: {error}");
            2
        }
    }
}
