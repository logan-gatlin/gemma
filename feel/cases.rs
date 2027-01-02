use super::{
    editor::{Build, Editor, Grip, Seen},
    projects,
    screen::{Does, Kind, Spot, no_card, why},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    f32::consts::TAU,
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread::{self, sleep},
    time::{Duration, Instant},
};

pub const STEADY: f64 = 50.;
pub const SOON: f64 = 100.;

pub struct Case {
    pub name: &'static str,
    pub project: &'static str,
    pub does: fn(&mut Stage) -> Does<()>,
    pub soon: f64,
    pub guest: bool,
    pub part: u8,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Entry {
    pub gesture: String,
    pub verb: String,
    pub node: String,
    pub control: String,
}

pub struct Stage<'a> {
    pub entry: Option<&'a Entry>,
    pub editor: &'a Editor,
    pub build: &'a Build,
    pub kind: Kind,
    pub begun: Instant,
    pub ended: Instant,
    pub moving: Vec<[Instant; 2]>,
    pub single: Vec<Instant>,
    pub shown: Vec<Duration>,
    pub answers: bool,
}

fn wait(ms: u64) {
    sleep(Duration::from_millis(ms));
}

fn patience() -> Duration {
    Duration::from_secs(if no_card() { 120 } else { 60 })
}

fn grip(seen: &Seen, key: &str) -> Does<Spot> {
    let free = |own: &&Grip| own.drags && !own.spots.is_empty();
    let wide = |own: &Grip| own.room[2] * own.room[3];
    let all = || seen.handles.iter().filter(free);
    let own = all().filter(|own| key.is_empty() || own.keys.iter().any(|own| own == key));
    let own = own.max_by(|a, b| wide(a).total_cmp(&wide(b)));
    let own = own.ok_or_else(|| {
        let keys: Vec<_> = all().map(|own| own.keys.join("+")).collect();
        format!("There is no handle for {key}, only {}", keys.join(", "))
    })?;
    let clear = |spot: &Spot| {
        let others = seen.handles.iter().filter(|other| wide(other) < wide(own));
        let far = others.map(|Grip { room, .. }| {
            let way = |at: f32, from: f32, long: f32| (from - at).max(at - from - long).max(0.);
            way(spot[0], room[0], room[2]).hypot(way(spot[1], room[1], room[3]))
        });
        far.fold(12f32, f32::min)
    };
    let best = own.spots.iter().rev();
    let best = best.max_by(|a, b| clear(a).total_cmp(&clear(b)));
    Ok(*best.unwrap_or(&own.spots[0]))
}

impl Stage<'_> {
    fn seen(&self, card: &str) -> Does<Seen> {
        self.editor.seen(card)
    }

    fn find<T>(&self, card: &str, secs: u64, what: impl Fn(&Seen) -> Does<T>) -> Does<T> {
        let late = Instant::now() + Duration::from_secs(secs);
        loop {
            let found = what(&self.seen(card)?);
            if found.is_ok() || Instant::now() > late {
                self.seen("")?;
                return found;
            }
            wait(100);
        }
    }

    fn grip(&self, card: &str, key: &str) -> Does<Spot> {
        self.find(card, 8, |seen| grip(seen, key))
    }

    fn field(&self, card: &str, key: &str) -> Does<Spot> {
        self.find(card, 8, |seen| {
            let mut own = seen.handles.iter();
            let own = own.find(|own| own.types && own.keys.iter().any(|own| own == key));
            let own = own.ok_or_else(|| format!("{card} has no field {key}"))?;
            let [x, y, wide, tall] = own.room;
            let last = own.spots.iter().max_by(|a, b| a[0].total_cmp(&b[0]));
            Ok(last.copied().unwrap_or([x + 0.7 * wide, y + tall / 2.]))
        })
    }

    fn workspace(&self) -> Does<Value> {
        let text = fs::read_to_string(self.editor.root.join("workspace.json")).map_err(why)?;
        serde_json::from_str(&text).map_err(why)
    }

    fn awaits(&self, before: &Value, card: &str, most: Duration) -> Does<()> {
        let of = |whole: &Value| {
            let mut nodes = whole["nodes"].clone();
            if let Some(nodes) = nodes.as_object_mut() {
                nodes.retain(|id, _| match card {
                    "" => id != "transform-3d-1",
                    card => id == card,
                });
            }
            nodes
        };
        let (before, late) = (of(before), Instant::now() + most);
        while Instant::now() < late {
            if of(&self.workspace()?) != before {
                return Ok(());
            }
            wait(20);
        }
        Err("The AI does nothing".into())
    }

    fn paper(&self) -> Does<Spot> {
        let seen = self.seen("")?;
        let far = |spot: &&Spot| (spot[0] - 800.).hypot(spot[1] - 420.);
        let near = seen.paper.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        near.copied().ok_or("No bare paper is in sight".into())
    }

    fn begins(&mut self) {
        wait(250);
        self.begun = Instant::now();
    }

    fn isolate(&mut self) {
        self.single.clear();
        self.answers = true;
        wait(1100);
        self.begun = Instant::now();
        wait(100);
    }

    fn turns(&mut self, radius: f32, ms: u64) -> Does<()> {
        let hand = &self.editor.screen;
        let [x, y] = hand.at();
        let from = Instant::now();
        hand.trace(ms, |t| {
            let (sin, cos) = (t * TAU * 0.85).sin_cos();
            [x + radius * sin, y + 0.8 * radius * (1. - cos)]
        })?;
        self.moving.push([from, Instant::now()]);
        Ok(())
    }

    fn drag(&mut self, spot: Spot, radius: f32, ms: u64) -> Does<()> {
        self.pull(1, spot, radius, ms)
    }

    fn pull(&mut self, button: u8, spot: Spot, radius: f32, ms: u64) -> Does<()> {
        let hand = &self.editor.screen;
        hand.glide(spot, 220)?;
        self.begins();
        self.editor.screen.button(button, true)?;
        wait(70);
        self.turns(radius, ms)?;
        wait(90);
        self.editor.screen.button(button, false)?;
        self.ended = Instant::now();
        Ok(())
    }

    fn strikes(&mut self, chord: &str, times: usize, every: u64) -> Does<()> {
        for _ in 0..times {
            self.single.push(Instant::now());
            self.editor.screen.key(chord)?;
            self.ended = Instant::now();
            wait(every);
        }
        Ok(())
    }

    fn undoes(&mut self, spot: Spot) -> Does<()> {
        let hand = &self.editor.screen;
        hand.glide(spot, 200)?;
        for turn in 0..10 {
            hand.button(1, true)?;
            wait(40);
            let [x, y] = spot;
            let way = turn as f32 * 0.7;
            hand.glide([x + 70. * way.cos(), y + 60. * way.sin()], 130)?;
            hand.button(1, false)?;
            wait(60);
            hand.glide(spot, 80)?;
        }
        self.editor.screen.still(
            Duration::from_millis(400),
            Duration::from_secs(if no_card() { 60 } else { 12 }),
        )?;
        self.answers = true;
        self.begins();
        self.strikes("ctrl+z", 10, 85)?;
        self.strikes("ctrl+shift+z", 10, 85)?;
        self.strikes("ctrl+z", 5, 85)
    }
}

fn turn_cube(stage: &mut Stage) -> Does<()> {
    let spot = stage.grip("transform-3d-1", "rotation")?;
    stage.drag(spot, 60., 1500)
}

fn turn_cube_long(stage: &mut Stage) -> Does<()> {
    let [x, y] = stage.grip("transform-3d-1", "rotation")?;
    stage.editor.screen.glide([x, y], 220)?;
    stage.begins();
    let hand = &stage.editor.screen;
    hand.button(1, true)?;
    let from = Instant::now();
    hand.follow(6000, 20, |t| {
        let (sin, cos) = (t * TAU * 3.4).sin_cos();
        [x + 60. * sin, y + 48. * (1. - cos)]
    })?;
    stage.moving.push([from, Instant::now()]);
    hand.button(1, false)?;
    stage.ended = Instant::now();
    Ok(())
}

fn write_message(stage: &mut Stage) -> Does<()> {
    let _guest = stage.editor.guest()?;
    let [x, y, wide, tall] = stage.find("", 8, |seen| {
        let shown = seen.chat[2] > 0.;
        shown
            .then_some(seen.chat)
            .ok_or("The guest has no mark".into())
    })?;
    let mark = [x + wide / 2., y + tall / 2.];
    stage.editor.screen.glide(mark, 250)?;
    stage.editor.screen.click(1)?;
    wait(700);
    stage.begins();
    for word in ["turn", "the", "cube", "blue"] {
        for letter in word.chars() {
            stage.strikes(&letter.to_string(), 1, 110)?;
        }
        stage.strikes("space", 1, 110)?;
    }
    stage.strikes("enter", 1, 600)?;
    let [x, y, wide, tall] = stage.seen("")?.chat;
    let hand = &stage.editor.screen;
    hand.glide([x + wide / 2., y + tall / 2.], 250)?;
    hand.click(1)?;
    wait(700);
    let said = written(&stage.editor.root, 4) + &written(&stage.editor.memory(), 4);
    match said.contains("turn the cube blue") {
        true => Ok(()),
        false => Err("The message is not in the chat".into()),
    }
}

fn written(folder: &Path, deep: usize) -> String {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    let all = all.map(|own| own.path());
    all.filter_map(|own| match own.is_dir() {
        true => deep.checked_sub(1).map(|deep| written(&own, deep)),
        false => own
            .ends_with("messages.jsonl")
            .then(|| fs::read_to_string(&own).unwrap_or_default()),
    })
    .collect()
}

fn undo_cube(stage: &mut Stage) -> Does<()> {
    let spot = stage.grip("transform-3d-1", "rotation")?;
    stage.undoes(spot)
}

fn zoom_level(stage: &mut Stage) -> Does<()> {
    let spot = stage.find("preview", 8, |seen| {
        let mut own = seen.handles.iter();
        let own = own.rfind(|own| own.keys == ["zoom"] && !own.spots.is_empty());
        Ok(own.ok_or("The loupe has no zoom levels")?.spots[0])
    })?;
    stage.editor.screen.glide(spot, 300)?;
    stage.begins();
    stage.single.push(Instant::now());
    stage.editor.screen.click(1)?;
    stage.ended = Instant::now();
    Ok(())
}

fn drag_sphere(stage: &mut Stage) -> Does<()> {
    let spot = stage.grip("sphere-viewer-25", "")?;
    stage.drag(spot, 70., 1500)
}

fn drag_stars(stage: &mut Stage) -> Does<()> {
    let spot = stage.grip("star-field-29", "")?;
    stage.drag(spot, 80., 1500)
}

fn load_stars(stage: &mut Stage) -> Does<()> {
    let file = stage.editor.root.join("nodes/star-field.ts");
    let code = fs::read_to_string(&file).map_err(why)?;
    let next = code.replace("vec4f(col, 1.)", "vec4f(col.zxy + vec3f(.1, 0., .04), 1.)");
    if next == code {
        return Err("The code of the star field is another one".into());
    }
    stage.begins();
    stage.single.push(Instant::now());
    fs::write(&file, next).map_err(why)?;
    let late = Instant::now() + Duration::from_secs(10);
    while Instant::now() < late {
        wait(20);
        let frames = stage.editor.screen.frames(stage.begun, Instant::now());
        if !frames.is_empty() {
            break;
        }
    }
    stage.ended = Instant::now();
    wait(300);
    Ok(())
}

fn save_stars(stage: &mut Stage, imported: bool) -> Does<()> {
    let root = &stage.editor.root;
    let node = root.join("nodes/star-field.ts");
    let code = fs::read_to_string(&node).map_err(why)?;
    let seen = stage.seen("")?;
    let [x, y, width, height] = *seen.cards.get("sky").ok_or("The star field is missing")?;
    let spot = [x + width / 2., y + height / 3.];
    let file = if imported {
        root.join("modules/tint.ts")
    } else {
        node.clone()
    };
    let colours = ["vec3f(1., 0., 0.)", projects::BLUE].map(|colour| {
        if imported {
            format!("export const tint = '{colour}'")
        } else {
            code.replace(projects::BLUE, colour)
        }
    });
    let shown = |colour: usize| {
        let late = Instant::now() + Duration::from_secs(10);
        loop {
            let [r, _, b] = stage.editor.screen.pixel(spot)?;
            if [r, b][colour] > 200 && [b, r][colour] < 60 {
                return Ok(());
            }
            if Instant::now() >= late {
                return Err(format!("The colour from {} never appeared", file.display()));
            }
            wait(4);
        }
    };
    shown(1)?;
    if imported {
        fs::create_dir_all(root.join("modules")).map_err(why)?;
        fs::write(&file, &colours[0]).map_err(why)?;
        let next = code.replace(projects::BLUE, "${tint}");
        fs::write(
            node,
            format!("import {{ tint }} from '../modules/tint'\n{next}"),
        )
        .map_err(why)?;
        shown(0)?;
    }
    stage.begins();
    for turn in 0..6 {
        let colour = (turn + usize::from(imported)) % 2;
        let from = Instant::now();
        fs::write(&file, &colours[colour]).map_err(why)?;
        shown(colour)?;
        stage.shown.push(from.elapsed());
        stage.ended = Instant::now();
        wait(250);
    }
    Ok(())
}

fn turn_knob(stage: &mut Stage) -> Does<()> {
    let spot = stage.grip("dial", "value")?;
    stage.drag(spot, 55., 1500)
}

fn undo_knob(stage: &mut Stage) -> Does<()> {
    let spot = stage.grip("dial", "value")?;
    stage.undoes(spot)
}

fn move_card(stage: &mut Stage) -> Does<()> {
    let seen = stage.seen("")?;
    let spot = seen.grips.get("loose").ok_or("The card has no free spot")?;
    stage.drag(*spot, 60., 1500)
}

fn move_canvas(stage: &mut Stage) -> Does<()> {
    let spot = stage.paper()?;
    let before = stage.seen("")?.cards;
    stage.pull(2, spot, 160., 1500)?;
    wait(300);
    match stage.seen("")?.cards == before {
        true => Err("The canvas did not move".into()),
        false => Ok(()),
    }
}

fn frame_cards(stage: &mut Stage) -> Does<()> {
    let spot = stage.paper()?;
    stage.drag(spot, 160., 1500)
}

fn zoom_canvas(stage: &mut Stage) -> Does<()> {
    let spot = stage.paper()?;
    stage.editor.screen.glide(spot, 200)?;
    stage.begins();
    for steps in [-9, 9, 5, -5] {
        let from = Instant::now();
        stage.editor.screen.wheel(steps)?;
        stage.moving.push([from, Instant::now()]);
        stage.ended = Instant::now();
        wait(350);
    }
    Ok(())
}

fn single_steps(stage: &mut Stage) -> Does<()> {
    let spot = stage.paper()?;
    stage.editor.screen.glide(spot, 200)?;
    stage.begins();
    for turn in 0..10 {
        stage.single.push(Instant::now());
        stage
            .editor
            .screen
            .wheel(if turn % 2 == 0 { 1 } else { -1 })?;
        stage.ended = Instant::now();
        wait(900);
    }
    Ok(())
}

fn single_undo(stage: &mut Stage) -> Does<()> {
    let spot = stage.grip("dial", "value")?;
    stage.drag(spot, 60., 200)?;
    wait(1500);
    stage.moving.clear();
    stage.answers = true;
    stage.begins();
    for _ in 0..3 {
        stage.strikes("ctrl+z", 1, 1600)?;
        stage.strikes("ctrl+shift+z", 1, 1600)?;
    }
    Ok(())
}

fn cable(stage: &mut Stage, release: bool) -> Does<()> {
    let socket = |own: Option<&Spot>| own.copied().ok_or("The socket is not in sight".into());
    let from = stage.find("loose", 8, |seen| socket(seen.outputs.get("value")))?;
    let to = stage.find("shape", 8, |seen| socket(seen.inputs.get("height")))?;
    let hand = &stage.editor.screen;
    hand.glide(from, 220)?;
    stage.begins();
    let hand = &stage.editor.screen;
    hand.button(1, true)?;
    wait(60);
    let begun = Instant::now();
    hand.glide([to[0] - 90., to[1] + 130.], 500)?;
    hand.glide(to, 400)?;
    let done = Instant::now();
    if release {
        stage.isolate();
        stage.single.push(Instant::now());
    } else {
        wait(80);
        stage.moving.push([
            begun + Duration::from_millis(120),
            done - Duration::from_millis(120),
        ]);
    }
    hand.button(1, false)?;
    stage.ended = Instant::now();
    for _ in 0..50 {
        wait(100);
        if stage.workspace()?["nodes"]["shape"]["inputs"]["height"] == "loose.value" {
            let spot = stage.paper()?;
            return stage.editor.screen.glide(spot, 200);
        }
    }
    Err("The cable is not in the project".into())
}

fn open_menu(stage: &mut Stage) -> Does<()> {
    let spot = stage.paper()?;
    stage.editor.screen.glide(spot, 200)?;
    stage.begins();
    for _ in 0..3 {
        stage.single.push(Instant::now());
        stage.editor.screen.click(3)?;
        wait(450);
        stage.single.push(Instant::now());
        stage.editor.screen.key("escape")?;
        stage.ended = Instant::now();
        wait(450);
    }
    Ok(())
}

fn choose_node(stage: &mut Stage) -> Does<()> {
    let spot = stage.paper()?;
    stage.editor.screen.glide(spot, 200)?;
    stage.begins();
    stage.single.push(Instant::now());
    stage.editor.screen.key("tab")?;
    wait(500);
    for letter in ["l", "e", "v", "e", "l", "s"] {
        stage.strikes(letter, 1, 110)?;
    }
    wait(400);
    Ok(())
}

fn place_node(stage: &mut Stage) -> Does<()> {
    choose_node(stage)?;
    stage.strikes("enter", 1, 0)
}

fn add_running(stage: &mut Stage) -> Does<()> {
    let before = stage.workspace()?;
    choose_node(stage)?;
    stage.isolate();
    stage.strikes("enter", 1, 0)?;
    for _ in 0..50 {
        wait(100);
        let after = stage.workspace()?;
        if after["nodes"]
            .as_object()
            .is_some_and(|nodes| nodes.keys().any(|id| before["nodes"][id].is_null()))
        {
            return Ok(());
        }
    }
    Err("The new node is not in the project".into())
}

fn type_number(stage: &mut Stage) -> Does<()> {
    let spot = stage.field("dial", "value")?;
    stage.editor.screen.glide(spot, 200)?;
    stage.begins();
    stage.editor.screen.click(1)?;
    wait(200);
    stage.strikes("ctrl+a", 1, 80)?;
    for letter in ["1", "4", "5", ".", "5"] {
        stage.strikes(letter, 1, 110)?;
    }
    stage.strikes("enter", 1, 0)
}

fn type_code(stage: &mut Stage) -> Does<()> {
    let spot = stage.field("rings", "source")?;
    stage.editor.screen.glide(spot, 200)?;
    stage.begins();
    stage.editor.screen.click(1)?;
    wait(500);
    stage.strikes("ctrl+end", 1, 150)?;
    for name in ["backspace", "backspace", "backspace", "backspace"] {
        stage.strikes(name, 1, 90)?;
    }
    for letter in "0.25;".chars() {
        stage.strikes(&letter.to_string(), 1, 90)?;
    }
    wait(300);
    stage.strikes("ctrl+s", 1, 900)?;
    stage.editor.screen.key("escape")
}

const CLOSE: Spot = [399., 22.];

fn close(stage: &Stage) -> Does<Spot> {
    let hand = &stage.editor.screen;
    hand.glide(CLOSE, 300)?;
    hand.click(1)?;
    closed(stage)
}

fn closed(stage: &Stage) -> Does<Spot> {
    let late = Instant::now() + Duration::from_secs(if no_card() { 90 } else { 15 });
    while Instant::now() < late {
        if let Some(spot) = stage.seen("")?.projects.first() {
            return Ok(*spot);
        }
        wait(20);
    }
    Err("The start page shows no project".into())
}

fn close_turned(stage: &mut Stage) -> Does<()> {
    turn_cube(stage)?;
    stage.editor.screen.glide(CLOSE, 100)?;
    stage.begun = Instant::now();
    stage.single.push(stage.begun);
    stage.editor.screen.click(1)?;
    let spot = closed(stage)?;
    let took = stage.begun.elapsed().as_millis();
    stage.editor.screen.glide(spot, 300)?;
    stage.editor.screen.click(1)?;
    stage.editor.ready(Duration::from_secs(60))?;
    stage.ended = Instant::now();
    match took {
        0..1000 => Ok(()),
        _ => Err(format!("The project closed only after {took} ms")),
    }
}

fn close_twice(stage: &mut Stage) -> Does<()> {
    let folder = tempfile::tempdir_in("/var/tmp").map_err(why)?;
    projects::busy(folder.path())?;
    let mut editor = Editor::open(stage.build, folder.path(), stage.kind)?;
    let late = Instant::now() + Duration::from_secs(60);
    let spot = loop {
        let seen = editor.seen("").ok();
        if let Some(spot) = seen.and_then(|seen| seen.grips.get("goes").copied()) {
            break spot;
        }
        if Instant::now() > late {
            return Err(format!("The busy project does not open: {}", editor.log()));
        }
        wait(100);
    };
    wait(500);
    editor.screen.glide(spot, 250)?;
    editor.screen.click(1)?;
    wait(300);
    editor.screen.key("delete")?;
    wait(100);
    for _ in 0..60 {
        editor.screen.key("ctrl+w")?;
        wait(300);
        if editor.over() {
            break;
        }
    }
    if !editor.over() {
        return Err("Gemma stays open".into());
    }
    let left = fs::read_to_string(editor.root.join("workspace.json")).map_err(why)?;
    let left: Value = serde_json::from_str(&left).map_err(why)?;
    stage.begun = Instant::now();
    stage.ended = stage.begun;
    let nodes = &left["nodes"];
    match nodes["stays"].is_object() && nodes["goes"].is_null() {
        true => Ok(()),
        false => Err("The last change before Gemma closed is lost".into()),
    }
}

fn open_project(stage: &mut Stage) -> Does<()> {
    let spot = close(stage)?;
    stage.editor.screen.glide(spot, 300)?;
    wait(1500);
    stage.begins();
    stage.single.push(Instant::now());
    stage.editor.screen.click(1)?;
    stage.ended = Instant::now();
    stage.editor.ready(Duration::from_secs(60)).map(|_| ())
}

fn move_opening(stage: &mut Stage) -> Does<()> {
    let spot = close(stage)?;
    stage.editor.screen.glide(spot, 300)?;
    wait(1500);
    stage.editor.screen.click(1)?;
    wait(600);
    stage.begun = Instant::now();
    stage.editor.screen.button(2, true)?;
    stage.turns(160., 2000)?;
    stage.editor.screen.button(2, false)?;
    stage.ended = Instant::now();
    stage.editor.ready(Duration::from_secs(60)).map(|_| ())
}

fn open_at_once(stage: &mut Stage) -> Does<()> {
    let spot = close(stage)?;
    stage.editor.screen.glide(spot, 250)?;
    stage.begun = Instant::now();
    stage.single.push(stage.begun);
    stage.editor.screen.click(1)?;
    stage.ended = Instant::now();
    for _ in 0..30 {
        wait(100);
        if stage.seen("")?.projects.is_empty() {
            return stage.editor.ready(Duration::from_secs(60)).map(|_| ());
        }
    }
    Err("A click on a project right after the start page appears does nothing".into())
}

fn enter_group(stage: &mut Stage) -> Does<()> {
    let seen = stage.seen("")?;
    let whole = stage.workspace()?;
    let mut groups = seen.grips.iter();
    let own = groups.find(|(id, _)| whole["nodes"][id.as_str()]["nodes"].is_object());
    let (_, &spot) = own.ok_or("No group is in sight")?;
    stage.editor.screen.glide(spot, 250)?;
    stage.begins();
    for _ in 0..2 {
        stage.single.push(Instant::now());
        stage.editor.screen.click(1)?;
        wait(800);
        stage.single.push(Instant::now());
        stage.editor.screen.key("escape")?;
        stage.ended = Instant::now();
        wait(800);
    }
    Ok(())
}

fn take_back(stage: &mut Stage) -> Does<()> {
    let mut guest = stage.editor.guest()?;
    let far = |to: i32| json!({"do": "set", "what": "Dial.Value", "to": to});
    let steps: Vec<_> = (0..12).map(|turn| far(20 + 90 * (turn % 3))).collect();
    let before = stage.workspace()?;
    guest.sends("do", json!({"task": "turn the number", "steps": steps}))?;
    let spot = stage.paper()?;
    stage.editor.screen.glide(spot, 250)?;
    stage.awaits(&before, "dial", patience())?;
    stage.begins();
    let hand = &stage.editor.screen;
    stage.single.push(Instant::now());
    hand.button(2, true)?;
    stage.turns(140., 1200)?;
    stage.editor.screen.button(2, false)?;
    stage.ended = Instant::now();
    Ok(())
}

struct Crew {
    number: i32,
    ends: Arc<AtomicBool>,
    works: Option<thread::JoinHandle<Vec<String>>>,
}

impl Crew {
    fn ends(&mut self) -> Vec<String> {
        self.ends.store(true, Relaxed);
        unsafe { libc::kill(self.number, libc::SIGKILL) };
        let told = self.works.take().and_then(|works| works.join().ok());
        told.unwrap_or_default()
    }
}

impl Drop for Crew {
    fn drop(&mut self) {
        self.ends();
    }
}

fn built(whole: &Value) -> Option<bool> {
    let nodes = whole["nodes"].as_object()?;
    let of = |kind: &str| {
        nodes
            .iter()
            .filter(move |(_, node)| node["kind"].as_str().is_some_and(|own| own.ends_with(kind)))
            .map(|(id, node)| (id.clone(), node))
            .collect::<Vec<_>>()
    };
    let (speeds, sums) = (of("basics#number"), of("math#math"));
    let ([(speed, number)], [(_, sum)]) = (speeds.as_slice(), sums.as_slice()) else {
        return Some(false);
    };
    let fed = sum["inputs"].as_object()?;
    let fed = fed.values().any(|from| *from == format!("{speed}.value"));
    Some(fed && number["values"]["value"] == 30)
}

fn work_together(stage: &mut Stage) -> Does<()> {
    let mut guest = stage.editor.guest()?;
    let steps = json!([
        {"do": "place", "node": "Number", "where": "above Blend and glow", "as": "speed"},
        {"do": "set", "what": "speed.Value", "to": 12},
        {"do": "place", "node": "Math", "where": "right of speed", "as": "sum"},
        {"do": "connect", "from": "speed.Value", "to": "sum.A"},
        {"do": "set", "what": "speed.Value", "to": 75},
        {"do": "drag", "what": "speed.Value", "along": [[0.5, 0.55], [0.6, 0.45], [0.7, 0.3]]},
        {"do": "set", "what": "speed.Value", "to": 48},
        {"do": "drop", "what": "sum", "where": "right of speed"},
        {"do": "set", "what": "speed.Value", "to": 30}
    ]);
    let number = guest.number();
    let ends = Arc::new(AtomicBool::new(false));
    let over = ends.clone();
    let works = thread::spawn(move || {
        let mut told = vec![];
        let order = json!({"task": "add a speed", "steps": steps});
        let mut next = guest.tool("do", order);
        loop {
            if over.load(Relaxed) {
                told.extend(next.ok());
                return told;
            }
            told.push(next.unwrap_or_else(|error| error));
            wait(100);
            next = guest.tool("wait", json!({}));
        }
    });
    let mut crew = Crew {
        number,
        ends,
        works: Some(works),
    };
    let mut begun = None;
    for _ in 0..2 {
        let spot = stage.grip("transform-3d-1", "rotation")?;
        let before = stage.workspace()?;
        stage.editor.screen.glide(spot, 250)?;
        if let Err(error) = stage.awaits(&before, "", patience()) {
            let told = crew.ends().join("\n---\n");
            return Err(format!("{error}: {told}"));
        }
        wait(250);
        stage.drag(spot, 60., 900)?;
        begun.get_or_insert(stage.begun);
        wait(400);
    }
    let spot = stage.paper()?;
    stage.editor.screen.glide(spot, 250)?;
    let late = Instant::now() + patience();
    let mut done = false;
    while !done && Instant::now() < late {
        wait(250);
        done = built(&stage.workspace()?) == Some(true);
    }
    stage.begun = begun.unwrap_or(stage.begun);
    match done {
        true => {
            let spot = stage.paper()?;
            stage.editor.screen.glide(spot, 250)
        }
        false => Err(format!(
            "The AI was still at its steps after {} s. It was told: {}",
            patience().as_secs(),
            crew.ends().join("\n---\n")
        )),
    }
}

fn size_monitor(stage: &mut Stage) -> Does<()> {
    let spot = stage.grip("screen", "size")?;
    stage.drag(spot, 50., 1500)
}

fn turn_points(stage: &mut Stage) -> Does<()> {
    let spot = stage.grip("turn", "rotation")?;
    stage.drag(spot, 60., 1500)
}

fn groups_over(nodes: &Value, wanted: &str) -> Option<Vec<String>> {
    nodes.as_object()?.iter().find_map(|(id, node)| {
        if id == wanted {
            return Some(vec![]);
        }
        let mut way = groups_over(&node["nodes"], wanted)?;
        way.insert(0, id.clone());
        Some(way)
    })
}

pub fn repeat(stage: &mut Stage) -> Does<()> {
    let Entry {
        gesture,
        verb,
        node,
        control,
    } = stage.entry.ok_or("There is no entry to repeat")?;
    if gesture == "wheel" {
        return zoom_canvas(stage);
    }
    match verb.as_str() {
        "moved the canvas" => return move_canvas(stage),
        "selected cards" => return frame_cards(stage),
        "opened the library" | "add node" | "carried" => return place_node(stage),
        "opened a menu" => return open_menu(stage),
        "opened or left a group" => return enter_group(stage),
        _ => {}
    }
    let whole = stage.workspace()?;
    if !node.is_empty() && !stage.seen("")?.cards.contains_key(node) {
        for group in groups_over(&whole["nodes"], node).ok_or(format!("There is no {node}"))? {
            let seen = stage.seen("")?;
            let spot = seen.grips.get(&group);
            let spot = *spot.ok_or(format!("The group {group} is not in sight"))?;
            stage.editor.screen.glide(spot, 200)?;
            stage.editor.screen.click(1)?;
            wait(1200);
        }
    }
    let seen = stage.seen("")?;
    if verb == "pulled a cable" && !node.is_empty() {
        let from = stage.find(node, 8, |seen| {
            let from = seen.outputs.values().next();
            from.copied().ok_or("The card has no socket".into())
        })?;
        return stage.drag(from, 120., 1500);
    }
    if verb == "moved" {
        let spot = *seen
            .grips
            .get(node)
            .ok_or(format!("{node} is not in sight"))?;
        return stage.drag(spot, 60., 1500);
    }
    if verb.contains("undo") {
        for card in seen.cards.keys() {
            if let Ok(spot) = stage.find(card, 1, |seen| grip(seen, control)) {
                return stage.undoes(spot);
            }
        }
        return Err("Nothing in sight can be changed and undone".into());
    }
    if node.is_empty() {
        return Err(format!("This run can't repeat \"{verb}\" ({gesture})"));
    }
    let spot = stage
        .grip(node, control)
        .or_else(|_| stage.grip(node, ""))?;
    stage.drag(spot, 60., 1500)
}

const fn case(
    part: u8,
    name: &'static str,
    project: &'static str,
    does: fn(&mut Stage) -> Does<()>,
    soon: f64,
) -> Case {
    Case {
        name,
        project,
        does,
        soon,
        guest: false,
        part,
    }
}

const fn visited(
    part: u8,
    name: &'static str,
    project: &'static str,
    does: fn(&mut Stage) -> Does<()>,
) -> Case {
    Case {
        guest: true,
        ..case(part, name, project, does, STEADY)
    }
}

pub const CASES: &[Case] = &[
    case(1, "turn-cube", "cube", turn_cube, STEADY),
    case(2, "undo-cube", "cube", undo_cube, SOON),
    case(1, "zoom-level", "cube", zoom_level, SOON),
    case(1, "move-canvas-cube", "cube", move_canvas, STEADY),
    visited(15, "turn-cube-visited", "cube", turn_cube),
    case(3, "work-together", "cube", work_together, STEADY),
    case(16, "open-project", "cube", open_project, SOON),
    case(16, "close-twice", "cube", close_twice, SOON),
    case(17, "open-at-once", "cube", open_at_once, SOON),
    case(17, "move-opening", "canvas", move_opening, STEADY),
    case(17, "close-turned", "cube", close_turned, SOON),
    case(4, "turn-cube-ticking", "cube-ticking", turn_cube, STEADY),
    case(5, "undo-cube-ticking", "cube-ticking", undo_cube, SOON),
    case(4, "drag-sphere", "sphere", drag_sphere, STEADY),
    case(6, "drag-stars", "stars", drag_stars, STEADY),
    case(6, "load-stars", "stars", load_stars, SOON),
    case(
        24,
        "save-node",
        "stars-running",
        |stage| save_stars(stage, false),
        SOON,
    ),
    case(
        24,
        "save-import",
        "stars-running",
        |stage| save_stars(stage, true),
        SOON,
    ),
    case(7, "turn-knob", "canvas", turn_knob, STEADY),
    case(7, "single-steps", "canvas", single_steps, SOON),
    case(8, "single-undo", "canvas", single_undo, SOON),
    case(8, "undo-knob", "canvas", undo_knob, SOON),
    case(9, "type-number", "canvas", type_number, SOON),
    case(7, "move-card", "canvas", move_card, STEADY),
    case(
        9,
        "pull-cable",
        "canvas",
        |stage| cable(stage, false),
        STEADY,
    ),
    case(8, "move-canvas", "canvas", move_canvas, STEADY),
    case(18, "frame-cards", "canvas", frame_cards, STEADY),
    case(9, "zoom-canvas", "canvas", zoom_canvas, STEADY),
    case(10, "open-menu", "canvas", open_menu, SOON),
    case(10, "enter-group", "canvas", enter_group, SOON),
    case(10, "size-monitor", "canvas", size_monitor, STEADY),
    case(19, "type-code", "canvas", type_code, SOON),
    visited(20, "turn-knob-visited", "canvas", turn_knob),
    visited(21, "move-canvas-visited", "canvas", move_canvas),
    case(12, "take-back", "canvas", take_back, STEADY),
    case(12, "place-node", "canvas", place_node, SOON),
    case(
        24,
        "connect-running",
        "running",
        |stage| cable(stage, true),
        STEADY,
    ),
    case(24, "add-running", "running", add_running, STEADY),
    case(13, "turn-knob-films", "films", turn_knob, STEADY),
    case(13, "size-monitor-films", "films", size_monitor, STEADY),
    case(22, "move-canvas-films", "films", move_canvas, STEADY),
    case(6, "turn-points", "points", turn_points, STEADY),
    case(14, "turn-cube-long", "cube", turn_cube_long, STEADY),
    case(23, "write-message", "cube-ticking", write_message, SOON),
];

pub const SHORT: &[&str] = &[
    "turn-cube",
    "undo-cube",
    "zoom-level",
    "move-canvas-cube",
    "turn-cube-visited",
    "turn-cube-ticking",
    "drag-sphere",
    "drag-stars",
    "load-stars",
    "turn-knob",
    "undo-knob",
    "move-card",
    "move-canvas",
    "zoom-canvas",
    "open-menu",
    "size-monitor",
    "turn-knob-films",
    "turn-points",
];
