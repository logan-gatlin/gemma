use super::{
    parts::{Parts, SIZE},
    scene::Showcase,
};
use crate::{
    editor,
    saving::{Failure, Maker},
};
use gemma::{Endpoint, Graph, Interrupt, MediaBuffer, Project};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs, mem,
    path::Path,
    process::Command,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

const USAGE: &str = "\
Render the picture or short film that shows what a node does.

  gemma demos [NODE]... [--jobs N]

Each comes from demos/NODE.json in the node's package, or from demo.json in the
folder of a variant, and is kept beside it with the ending .webp. If it moves,
that is its first picture and the file with the ending .webm is the film.
Without any NODE, all of them are rendered.";
const FPS: u32 = 30;
const FILM: &str = "-vf scale=out_color_matrix=bt709:out_range=tv,format=yuv420p \
    -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
    -c:v libvpx-vp9 -crf 28 -b:v 0 -cpu-used 2 -row-mt 1";
const STILL: &str =
    "-pix_fmt yuv420p -c:v libwebp -preset drawing -quality 90 -compression_level 6";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Demo {
    show: Value,
    #[serde(default)]
    parts: BTreeMap<String, Value>,
    #[serde(default)]
    from: f64,
    #[serde(default)]
    seconds: f64,
    #[serde(default)]
    opens: f64,
}

pub fn command(args: impl Iterator<Item = String>) -> i32 {
    match run(args) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(error) => {
            eprintln!("gemma demos: {error}");
            2
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> Result<bool, Failure> {
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let (mut names, mut jobs) = (vec![], (cores / 3).clamp(1, 6));
    while let Some(arg) = args.next() {
        match &*arg {
            "--jobs" => jobs = args.next().ok_or(USAGE)?.parse::<usize>()?.max(1),
            _ if arg.starts_with('-') => return Err(USAGE.into()),
            _ => names.push(arg),
        }
    }
    let root = editor::project_root();
    let showcase = Showcase::open(&root)?;
    let mut files = if names.is_empty() {
        showcase.demos()
    } else {
        vec![]
    };
    for name in &names {
        files.push(match showcase.variants.get(name) {
            Some(folder) => folder.join("demo.json"),
            None => showcase.demo(name)?,
        });
    }
    let next = Mutex::new(files.into_iter());
    let whole = Mutex::new(true);
    thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| {
                loop {
                    let Some(file) = next.lock().unwrap().next() else {
                        return;
                    };
                    let start = Instant::now();
                    let name = file.strip_prefix(&root).unwrap_or(&file).display();
                    match render(&root, &showcase, &file) {
                        Ok((frames, size, said)) => {
                            let (took, size) = (start.elapsed().as_secs_f64(), size.div_ceil(1024));
                            println!("{name}  {frames} frames  {size} KB  {took:.1} s");
                            for line in said {
                                println!("  {line}");
                            }
                        }
                        Err(error) => {
                            println!("{name}  {error}");
                            *whole.lock().unwrap() = false;
                        }
                    }
                }
            });
        }
    });
    Ok(whole.into_inner().unwrap())
}

fn maker(look: &str, file: &Path) -> Result<Maker, Failure> {
    let raw = format!(
        "-v error -y -f rawvideo -pix_fmt rgba -s {}x{} -r {FPS} -i -",
        SIZE.0, SIZE.1
    );
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args(raw.split(' ')).args(look.split_whitespace());
    Maker::start(ffmpeg.arg(file), &Interrupt::default())
}

pub(super) fn read(
    root: &Path,
    showcase: &Showcase,
    file: &Path,
) -> Result<(Demo, Graph, Endpoint), Failure> {
    let mut demo: Demo = serde_json::from_slice(&fs::read(file)?)?;
    let (folder, own) = (file.with_file_name(""), mem::take(&mut demo.parts));
    Parts::new(root, &folder, own, &showcase.variants).fill(&mut demo.show)?;
    let (graph, from) = showcase.graph(&serde_json::from_value(demo.show.take())?)?;
    Ok((demo, graph, from))
}

fn render(
    root: &Path,
    showcase: &Showcase,
    file: &Path,
) -> Result<(u32, u64, Vec<String>), Failure> {
    let (demo, graph, from) = read(root, showcase, file)?;
    let project = Project::open(root)?;
    let mut engine = project.engine(&graph)?;
    let mut plan = engine.compile(&graph)?;
    plan.export_only(&from, false, &BTreeMap::new())?;
    let [count, first, opens] =
        [demo.seconds, demo.from, demo.opens].map(|time| (time * f64::from(FPS)).round() as u32);
    let count = count.max(1);
    let mut rest = vec![];
    let made = ["webp", "webm"].map(|kind| file.with_extension(kind));
    let mut still = maker(STILL, &made[0])?;
    let mut film = if count > 1 {
        Some(maker(FILM, &made[1])?)
    } else {
        None
    };
    for frame in 0..first + count {
        let time = u64::from(frame) * 1_000_000_000 / u64::from(FPS) + 1000;
        let values = plan.run_at(Duration::from_nanos(time))?;
        if frame < first {
            continue;
        }
        let size = values
            .get(&from.node)
            .and_then(|given| given.get(&from.port));
        let size =
            size.map(|given| ["width", "height"].map(|side| given["texture"][side].as_u64()));
        if size != Some([SIZE.0, SIZE.1].map(|side| Some(side.into()))) {
            return Err(format!("The picture has to be {} × {}.", SIZE.0, SIZE.1).into());
        }
        let MediaBuffer::Bytes(pixels) = plan.read_buffer(&from.node, &from.port, None)? else {
            return Err("This is no picture.".into());
        };
        if frame < first + opens {
            rest.push(pixels);
            continue;
        }
        if frame == first + opens {
            still.feed(&pixels)?;
        }
        if let Some(film) = &mut film {
            film.feed(&pixels)?;
        }
    }
    if let Some(film) = &mut film {
        rest.iter().try_for_each(|pixels| film.feed(pixels))?;
    }
    let said = plan
        .warned()
        .into_iter()
        .map(|(id, said)| format!("{id}: {said}"));
    let said = said.collect();
    still.finish()?;
    let mut size = fs::metadata(&made[0])?.len();
    if let Some(film) = film {
        film.finish()?;
        size += fs::metadata(&made[1])?.len();
    } else if made[1].exists() {
        fs::remove_file(&made[1])?;
    }
    Ok((count, size, said))
}
