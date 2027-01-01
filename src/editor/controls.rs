use super::buffer::{Buffer, Selection};
use super::digits::{self, Digits};
use super::document::LONGEST_NAME;
use super::history::Way;
use super::pull::{Draw, Grip, Scrub, Slide};
use super::surface;
use super::typing::Typist;
use super::view::Leaf;
use super::worker::EDIT_ACTION;
use super::*;
use super::{
    display::{Display, Language, Paper, Source},
    surface::Primitive,
};
use gpui::{ClipboardItem, KeyDownEvent};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};

impl Paper {
    pub fn holds(self, text: &str, cx: &gpui::App) -> bool {
        let font = gpui::font(crate::fonts::TEXT);
        let mut wrapper = cx.text_system().line_wrapper(font, gpui::px(self.size));
        let mut rows = 0;
        for line in text.split('\n').take(self.rows + 1) {
            let line = line.replace('\t', "  ");
            let line = [gpui::LineFragment::text(&line)];
            let room = gpui::px(self.width);
            rows += 1 + wrapper
                .wrap_line(&line, room, gpui::IndentAdjustment::SameIndent)
                .take(self.rows)
                .count();
        }
        rows <= self.rows
    }
}

#[derive(
    Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct Target {
    pub node: String,
    pub key: String,
}

impl Target {
    pub fn new(node: &str, key: &str) -> Self {
        Self {
            node: node.into(),
            key: key.into(),
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Near {
    below: Option<String>,
    next: Option<String>,
    previous: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub target: Target,
    pub path: String,
    pub rules: Option<Value>,
    pub(super) paper: Option<Paper>,
    pub(super) exact: Option<Box<Value>>,
    unit: Option<String>,
    near: Box<Near>,
    action: Option<String>,
    source: Source,
}

impl PartialEq for Field {
    fn eq(&self, other: &Self) -> bool {
        (&self.target, &self.path) == (&other.target, &other.path)
    }
}

fn after(path: &str, below: &str) -> Option<String> {
    let parts = path.split('/').zip(below.split('/')).map(|(from, to)| {
        let rows = from.parse::<i64>().ok().zip(to.parse::<i64>().ok());
        match rows.filter(|(from, to)| from != to) {
            Some((from, to)) => (2 * to >= from).then(|| (2 * to - from).to_string()),
            None => Some(to.into()),
        }
    });
    Some(parts.collect::<Option<Vec<_>>>()?.join("/"))
}

impl Field {
    pub fn new(target: Target, path: String, rules: Option<Value>) -> Self {
        Self {
            target,
            path,
            rules,
            paper: None,
            exact: None,
            unit: None,
            near: Box::default(),
            action: None,
            source: None,
        }
    }

    pub(super) fn written(target: Target, paper: Paper) -> Self {
        Self {
            paper: Some(paper),
            ..Self::new(target, String::new(), None)
        }
    }

    fn numeric(&self) -> bool {
        let rules = self.rules.as_ref();
        rules.is_some_and(|rules| rules["words"] != true)
    }

    pub(super) fn draggable(rules: &Value) -> bool {
        !rules.is_null() && rules["address"].is_null() && rules["json"] != true
    }

    pub(super) fn dial_rules(&self) -> Option<&Value> {
        self.rules.as_ref().filter(|rules| Self::draggable(rules))
    }

    pub fn placed(node: &str, edit: &surface::Edit, source: &Source) -> Self {
        let target = Target::new(node, &edit.binding);
        let near = Near {
            below: edit.below.clone(),
            next: edit.next.clone(),
            previous: edit.previous.clone(),
        };
        Self {
            unit: edit.unit.clone(),
            near: near.into(),
            action: edit.action.clone(),
            source: source.clone(),
            ..Self::new(target, edit.path.clone(), edit.rules.clone())
        }
    }

    fn at(&self, path: String, below: Option<String>) -> Self {
        let near = Near {
            below,
            ..Near::default()
        };
        Self {
            path,
            near: near.into(),
            ..self.clone()
        }
    }

    fn onward(&self) -> Option<Self> {
        let path = self.near.below.clone()?;
        let below = after(&self.path, &path);
        Some(self.at(path, below))
    }

    fn back(&self) -> Option<Self> {
        let path = after(self.near.below.as_ref()?, &self.path)?;
        Some(self.at(path, Some(self.path.clone())))
    }

    fn beside(&self, fields: &[(Self, String)], to: Move) -> Option<Self> {
        let at = fields.iter().position(|(other, _)| other == self);
        let (named, at) = match to {
            Move::Previous => (&self.near.previous, at.and_then(|at| at.checked_sub(1))),
            _ => (&self.near.next, at.map(|at| at + 1)),
        };
        if let Some(path) = named.clone() {
            return Some(self.at(path, None));
        }
        fields.get(at?).map(|(field, _)| field.clone())
    }

    fn cell(&self) -> bool {
        self.action
            .as_deref()
            .is_some_and(|name| name.starts_with("$gemma.hand cell "))
    }

    fn reveal_with(&mut self, fields: &[(Self, String)]) -> bool {
        if !self.cell() {
            return self
                .action
                .as_deref()
                .is_some_and(|name| !name.starts_with("$gemma.hand "));
        }
        let same = |(other, _): &&(Self, String)| other.target == self.target && other.cell();
        let Some((shown, _)) = fields.iter().find(same) else {
            return false;
        };
        self.action.clone_from(&shown.action);
        self.source.clone_from(&shown.source);
        true
    }

    fn row(&self) -> Option<(usize, &str)> {
        let below = self.near.below.as_ref()?;
        let steps = self.path.split('/').zip(below.split('/'));
        let mut steps = steps.enumerate().filter(|(_, (from, to))| from != to);
        steps.next().map(|(at, (from, _))| (at, from))
    }

    fn follow_cell(&mut self, before: &Value, after: &Value) -> Option<()> {
        let mut steps: Vec<_> = self.path.split('/').collect();
        let level = match steps.as_slice() {
            ["", "names", _] => 2,
            _ => self.row()?.0,
        };
        let parent = steps[..level].join("/");
        let Some(rows) = before.pointer(&parent).and_then(Value::as_array) else {
            return Some(());
        };
        let next = after.pointer(&parent)?.as_array()?;
        let index = steps[level].parse::<usize>().ok()?;
        let mut columns = Vec::new();
        let moved;
        if let ["", "rows", _, col] = steps.as_slice()
            && before["names"] != after["names"]
        {
            let col = col.parse::<usize>().ok()?;
            let names = before["names"].as_array()?;
            let now = after["names"].as_array()?;
            let old = named_columns(names);
            let new = named_columns(now);
            let name = names.get(col)?.as_str()?;
            if old.get(name)? != &Some(col) {
                return None;
            }
            moved = new.get(name)?.as_ref()?.to_string();
            steps[3] = &moved;
            for (name, from) in old {
                if let (Some(from), Some(&Some(to))) = (from, new.get(name)) {
                    columns.push((from, to));
                }
            }
        }
        let at = if index == rows.len() {
            next.len()
        } else if columns.is_empty() && rows == next {
            index
        } else {
            let row = rows.get(index)?;
            let same = |other: &Value, shifted: bool| {
                if let Some(id) = row.get("id").filter(|id| id.is_number() || id.is_string()) {
                    return other.get("id") == Some(id);
                }
                if columns.is_empty() {
                    return row == other;
                }
                columns
                    .iter()
                    .all(|&(i, j)| row.get(i) == other.get(if shifted { j } else { i }))
            };
            unique(rows, |other| same(other, false))?;
            unique(next, |other| same(other, true))?
        };
        let number = at.to_string();
        steps[level] = &number;
        self.path = steps.join("/");
        Some(())
    }
}

fn named_columns(names: &[Value]) -> HashMap<&str, Option<usize>> {
    let mut columns = HashMap::new();
    for (index, name) in names.iter().enumerate() {
        if let Some(name) = name.as_str() {
            columns
                .entry(name)
                .and_modify(|at| *at = None)
                .or_insert(Some(index));
        }
    }
    columns
}

fn unique(rows: &[Value], matches: impl Fn(&Value) -> bool) -> Option<usize> {
    let mut found = rows.iter().enumerate().filter(|(_, row)| matches(row));
    let (index, _) = found.next()?;
    found.next().is_none().then_some(index)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Field(Field),
    Name(Target),
}

impl Input {
    pub fn target(&self) -> &Target {
        match self {
            Self::Field(field) => &field.target,
            Self::Name(target) => target,
        }
    }

    pub fn numeric(&self) -> bool {
        matches!(self, Self::Field(field) if field.numeric())
    }

    fn room(&self) -> usize {
        match self {
            Self::Field(field) if !field.numeric() => LONGEST_TEXT,
            Self::Field(_) => 256,
            _ => LONGEST_NAME,
        }
    }
}

pub const GO: &str = "go";
const LONGEST_TEXT: usize = 4096;
const NO_ROOM: &str = "This text is too long for the field.";

fn decimal_point(text: &str) -> Cow<'_, str> {
    let Some((whole, rest)) = text.split_once(',') else {
        return text.into();
    };
    let whole = whole.trim_start().trim_start_matches(['+', '-']);
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let thousands = digits == 3 && matches!(whole.len(), 1..=3) && !whole.starts_with('0');
    if thousands || digits == 0 || rest.contains([',', '.']) {
        return text.into();
    }
    text.replacen(',', ".", 1).into()
}

pub struct Entry {
    pub target: Input,
    pub(super) begun: bool,
    pub(super) start: Option<Field>,
    pub ahead: bool,
    pub(super) seeks: bool,
    pub buffer: Buffer,
    pub(super) sweep: Option<Sweep>,
    pub(super) caret: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(super) laid: Rc<RefCell<Option<Laid>>>,
    pub(super) leaf: Option<Rc<RefCell<Leaf>>>,
    pub(super) turns: Turns,
}

#[derive(Default)]
pub(super) struct Turns {
    wheel: f32,
    pointed: Option<(Pixels, i32)>,
    before: Option<(String, u64)>,
}

pub(super) struct Sweep {
    pub from: Option<Selection>,
    pub start: Pos,
    pub clicks: usize,
    pub beyond: Option<gpui::Task<()>>,
}

impl Sweep {
    pub fn new(from: Option<Selection>, start: Pos, clicks: usize) -> Self {
        Self {
            from,
            start,
            clicks,
            beyond: None,
        }
    }
}

pub(super) struct Laid {
    pub field: Bounds<Pixels>,
    pub left: Pixels,
    pub shift: Pixels,
    pub ends: Vec<(usize, Pixels)>,
}

pub(super) struct Dial {
    whole: bool,
    pointed: Option<(Pixels, i32)>,
}

impl Dial {
    pub fn place(&self, laid: &Laid, text: &str, x: Pixels) -> Option<i32> {
        let digits = Digits::of(text)?;
        let (least, most) = digits.range();
        let least = if self.whole { 0 } else { least };
        let held = self.pointed.filter(|(at, _)| (*at - x).abs() < px(4.));
        let near = |place: &i32| {
            let (from, to) = laid.seat(&digits, *place);
            (x - from).max(to - x).max(px(0.)) - (to - from)
        };
        let nearest = || {
            let mut places = (least..=most).map(|place| (place, near(&place)));
            let first = places.next()?;
            let (place, off) = places.fold(
                first,
                |best, next| if next.1 < best.1 { next } else { best },
            );
            (off < laid.digit()).then_some(place)
        };
        held.map(|(_, place)| place)
            .filter(|place| (least..=most).contains(place))
            .or_else(nearest)
    }
}

impl Laid {
    fn digit(&self) -> Pixels {
        let ways = self.ends.windows(2).map(|ends| ends[1].1 - ends[0].1);
        ways.fold(px(1.), Pixels::max)
    }

    fn spot(&self, at: usize) -> Pixels {
        let end = self.ends.iter().find(|(end, _)| *end >= at);
        self.left + end.or(self.ends.last()).map_or(px(0.), |(_, x)| *x)
    }

    pub fn seat(&self, digits: &Digits, place: i32) -> (Pixels, Pixels) {
        if let Some(seat) = digits.seat(place) {
            return (self.spot(seat.start), self.spot(seat.end));
        }
        let digit = self.digit();
        if place < 0 {
            let end = self.spot(usize::MAX);
            (end, end + digit)
        } else {
            let start = self.spot(digits.start());
            (start - digit, start)
        }
    }

    fn place(&self, x: Pixels) -> usize {
        let x = x - self.left;
        let near = |(_, at): &&(usize, Pixels)| (*at - x).abs();
        let near = self
            .ends
            .iter()
            .min_by(|a, b| f32::from(near(a)).total_cmp(&f32::from(near(b))));
        near.map_or(0, |(place, _)| *place)
    }
}

impl Entry {
    pub fn new(target: Input, text: String) -> Self {
        let mut buffer = Buffer::new(&text, Language::Text);
        buffer.select(0..text.len());
        let paper = matches!(&target, Input::Field(field) if field.paper.is_some());
        let leaf = paper.then(Leaf::on_card);
        Self {
            leaf: leaf.map(|leaf| Rc::new(RefCell::new(leaf))),
            target,
            begun: false,
            start: None,
            ahead: false,
            seeks: false,
            buffer,
            sweep: None,
            caret: Rc::default(),
            laid: Rc::default(),
            turns: Turns::default(),
        }
    }

    pub(super) fn dial(&self) -> Option<Dial> {
        let Input::Field(field) = &self.target else {
            return None;
        };
        let rules = field.dial_rules()?;
        Some(Dial {
            whole: rules["words"] == true && rules["step"].as_f64() == Some(1.),
            pointed: self.turns.pointed,
        })
    }

    fn turn(&mut self, x: Pixels, by: f32) -> Option<String> {
        let text = self.buffer.text.to_string();
        let digits = Digits::of(&text)?;
        let place = self.dial()?.place(self.laid.borrow().as_ref()?, &text, x)?;
        if self.turns.pointed.is_none_or(|(_, held)| held != place) {
            self.turns.wheel = 0.;
            self.turns.pointed = Some((x, place));
        }
        self.turns.wheel += by;
        let steps = self.turns.wheel.trunc();
        self.turns.wheel -= steps;
        if steps == 0. {
            return None;
        }
        let next = digits.turned(place, steps as i64);
        self.buffer.select(0..text.len());
        self.buffer.replace(0..text.len(), &next);
        let seat = Digits::of(&next).and_then(|digits| digits.seat(place));
        self.buffer
            .select(Selection::at(seat.map_or(next.len(), |seat| seat.end)));
        Some(text)
    }

    fn stated(&self, text: &str) -> String {
        match &self.target {
            Input::Field(Field {
                unit: Some(unit), ..
            }) => format!("{text}{unit}"),
            _ => text.to_owned(),
        }
    }

    fn settle(&mut self, field: Field, text: &str) {
        let units = match &mut self.target {
            Input::Field(held) => [&held.unit, &field.unit].map(|unit| unit.clone()),
            _ => return,
        };
        let shift = match units.each_ref().map(Option::as_deref) {
            [Some("ms"), Some("s")] => -3,
            [Some("s"), Some("ms")] => 3,
            _ => 0,
        };
        let moves = units[0] != units[1];
        if let Some((_, place)) = &mut self.turns.pointed {
            *place += shift;
        }
        if moves && shift == 0 {
            self.turns.pointed = self.turns.pointed.filter(|(_, place)| *place < 2);
        }
        self.target = Input::Field(field);
        self.seeks = false;
        self.begun = true;
        if !self.buffer.dirty() && (moves || !digits::same(&self.buffer.text.to_string(), text)) {
            self.buffer.load(text);
        }
    }

    pub(super) fn place(&self, at: Pos, word: bool) -> Option<usize> {
        let place = match &self.leaf {
            Some(leaf) => leaf.borrow_mut().hit(&self.buffer, at, word),
            None => self.laid.borrow().as_ref()?.place(at.x),
        };
        let text = &self.buffer.text;
        (place <= text.len() && text.is_char_boundary(place)).then_some(place)
    }

    pub(super) fn press(&mut self, at: Pos, clicks: usize, extend: bool) {
        self.sweep = None;
        let place = self.place(at, clicks == 2);
        let lines = self.leaf.is_some();
        let whole = !lines && (clicks > 2 || clicks == 2 && self.target.numeric());
        let Some(place) = place.filter(|_| !whole) else {
            return self.buffer.select(0..self.buffer.text.len());
        };
        let mut unit = self.buffer.unit(place, clicks);
        if extend {
            unit.anchor = self.buffer.selection.anchor;
        }
        self.buffer.select(unit);
        self.sweep = Some(Sweep::new(Some(unit), at, clicks));
    }

    pub(super) fn sweep(&mut self, at: Pos) -> bool {
        let Some(sweep) = &self.sweep else {
            return false;
        };
        let from = match sweep.from {
            None if (at.x - sweep.start.x).abs() < px(3.) => return false,
            None => self.place(sweep.start, false).map(Selection::at),
            from => from,
        };
        let (Some(from), Some(to), clicks) =
            (from, self.place(at, sweep.clicks == 2), sweep.clicks)
        else {
            return false;
        };
        if let Some(sweep) = &mut self.sweep {
            sweep.from = Some(from);
        }
        self.buffer.drag(from, to, clicks)
    }

    pub fn states_unit(&self) -> bool {
        let text = &self.buffer.text;
        let last = text.chars().last();
        let stated = last.is_some_and(|c| c.is_alphabetic() || "%°".contains(c));
        self.target.numeric() && (stated || text.chars().any(|c| c == ':'))
    }

    #[cfg(test)]
    pub fn selected(&self) -> bool {
        !self.buffer.selection.empty()
            && self.buffer.selection.range() == (0..self.buffer.text.len())
    }

    fn insert(
        &mut self,
        text: &str,
        put: impl FnOnce(&mut Buffer, &str),
    ) -> Result<(), &'static str> {
        let signs: &[char] = match &self.target {
            Input::Field(field) if !field.numeric() => &['\n', '\t'],
            _ => &[],
        };
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text = match self.leaf {
            Some(_) => &text,
            None => text.trim_matches('\n'),
        };
        let text = text.replace(|c: char| c.is_control() && !signs.contains(&c), " ");
        let marked = self.buffer.marked.clone();
        if text.is_empty() && marked.is_none() {
            return Ok(());
        }
        let range = marked.unwrap_or_else(|| self.buffer.selection.range());
        let kept = self.buffer.text.slice(..range.start).chars().count()
            + self.buffer.text.slice(range.end..).chars().count();
        if kept + text.chars().count() > self.target.room() {
            return Err(NO_ROOM);
        }
        put(&mut self.buffer, &text);
        Ok(())
    }

    fn paste(&mut self, text: &str) -> Result<(), &'static str> {
        self.insert(text, |page, text| page.paste(text, false))
    }

    fn block(&self, text: &str) -> Option<String> {
        let Input::Field(Field {
            action: Some(_), ..
        }) = &self.target
        else {
            return None;
        };
        let text = text.replace("\r\n", "\n");
        let text = text.trim_end_matches('\n');
        (!self.ahead && text.contains(['\n', '\t'])).then(|| text.to_owned())
    }

    pub(super) fn meet(&mut self, field: Field, text: String) {
        let start = self.start.take();
        let start = start.filter(|start| start.row() == field.row());
        if let Input::Field(held) = &mut self.target
            && held.action.is_some()
            && self.begun
        {
            held.near = field.near;
            self.start = start;
            return;
        }
        let target = Input::Field(field);
        if self.buffer.revision == 0 && self.buffer.text != text.as_str() {
            *self = Self::new(target, text);
        } else {
            self.buffer.start_from(&text);
            self.target = target;
            self.ahead = false;
            self.seeks = false;
        }
        self.start = start;
    }

    fn travel(&mut self, way: Way) -> bool {
        if self.buffer.revision == 0 {
            return false;
        }
        self.buffer.undo(way == Way::Redo);
        true
    }

    pub fn commit(&self, worker: &mut Worker) -> Option<Result<(), &'static str>> {
        if self.ahead || !self.buffer.dirty() && !worker.setting() {
            return None;
        }
        let text = self.buffer.text.to_string();
        match &self.target {
            Input::Name(Target { node, key: port }) => {
                let (node, port) = (node.clone(), port.clone());
                let name = text.trim().to_owned();
                let must = !port.is_empty() || worker.snapshot.graph.group(&node).is_some();
                if must && name.is_empty() {
                    return Some(Err("Enter a name."));
                }
                worker.queue(if port.is_empty() {
                    Edit::Rename(node, name)
                } else {
                    Edit::RenamePort(Endpoint { node, port }, name)
                });
            }
            Input::Field(field) => {
                let text = match field.numeric() {
                    true => decimal_point(&text),
                    false => text.into(),
                };
                worker.hand_over(field, "type", &text);
            }
        }
        Some(Ok(()))
    }

    fn answered(&self, worker: &Worker) -> bool {
        match &self.target {
            Input::Field(field) => worker.confirmed(&field.target.node),
            _ => worker.shows_every_edit(),
        }
    }
}

const PAUSE: std::time::Duration = std::time::Duration::from_secs(1);
const FEEL: std::time::Duration = std::time::Duration::from_millis(8);

#[derive(Default)]
struct Series(Option<(Target, std::time::Instant, u64)>);

impl Series {
    fn join(&mut self, target: &Target, joins: f64, step: u64) -> u64 {
        let now = std::time::Instant::now();
        let step = match &self.0 {
            Some((last, at, first)) if last == target && (now - *at).as_secs_f64() <= joins => {
                *first
            }
            _ => step,
        };
        self.0 = Some((target.clone(), now, step));
        step
    }
}

#[derive(Default)]
pub struct Controls {
    tapped: Option<(Field, String, Value, u64)>,
    pub(super) sliding: Option<(Target, std::time::Instant)>,
    series: Series,
    pub entry: Option<Entry>,
    handed: Vec<Entry>,
    pub(super) typed: Option<std::time::Instant>,
    pub(super) plugs: Vec<Socket>,
    pub(super) choosing: Option<gpui::Task<()>>,
    pub(super) pathing: HashMap<Target, gpui::Task<()>>,
    pub(super) wanting: Option<Target>,
    pub(super) placing: Option<&'static str>,
    pub(super) aside: Option<view::Popup>,
    pub(super) learning: Option<Target>,
}

impl Controls {
    pub(super) fn written(&self, target: &Input) -> Option<(&Entry, bool)> {
        let at = |entry: &&Entry| entry.target == *target;
        let live = self.entry.as_ref().filter(|entry| !entry.ahead).filter(at);
        live.map(|entry| (entry, true))
            .or_else(|| self.handed.iter().find(at).map(|entry| (entry, false)))
    }

    pub(super) fn busy(&self) -> bool {
        let typing = self.typed.is_some_and(|at| at.elapsed() < PAUSE);
        self.sliding.is_some() || self.entry.is_some() && typing
    }
}

pub type Frame = Rc<Cell<Bounds<Pixels>>>;

#[derive(Clone)]
pub enum Gesture {
    Slide {
        field: Field,
        slide: Slide,
    },
    Action {
        target: Target,
        data: Value,
        press: Option<MouseButton>,
        joins: f64,
        grip: Grip,
        frame: Option<Frame>,
    },
    Hand {
        target: Target,
        source: Source,
        press: Option<MouseButton>,
        grip: Grip,
    },
    Scrub {
        field: Field,
        scrub: Scrub,
    },
    Draw {
        field: Field,
        draw: Draw,
        text: String,
    },
}

fn hastened(mut event: Value) -> Value {
    if let Some(pixels) = event["pixels"].as_f64() {
        event["pixels"] = json!(pixels * settings::number_drag_speed());
    }
    event
}

#[derive(Clone)]
pub struct ControlDrag {
    pub(super) travel: wrap::Travel,
    pub(super) last: (Pos, bool),
    pub(super) shown: std::sync::Weak<Display>,
    pub gesture: Gesture,
    pub bounds: Bounds<Pixels>,
}

impl ControlDrag {
    pub(super) fn relative(&self) -> bool {
        self.travel.steers || matches!(self.gesture, Gesture::Scrub { .. } | Gesture::Draw { .. })
    }
}

impl Gesture {
    pub(super) fn button(&self) -> Option<MouseButton> {
        match self {
            Self::Action { press, .. } | Self::Hand { press, .. } => *press,
            _ => None,
        }
    }

    pub fn target(&self) -> &Target {
        match self {
            Self::Slide { field, .. } | Self::Scrub { field, .. } | Self::Draw { field, .. } => {
                &field.target
            }
            Self::Action { target, .. } | Self::Hand { target, .. } => target,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Move {
    Below,
    Above,
    Next,
    Previous,
}

impl Worker {
    pub(super) fn edit_value(&mut self, field: &Field, mut gesture: Value) -> bool {
        gesture["binding"] = json!(field.target.key);
        gesture["path"] = json!(field.path);
        gesture["rules"] = json!(field.rules);
        if let Some(exact) = &field.exact {
            gesture["exact"] = exact.as_ref().clone();
        }
        let action = field.action.as_deref().unwrap_or(EDIT_ACTION);
        self.act(&field.target.node, action, gesture, &field.source)
    }

    pub(super) fn hand_over(&mut self, field: &Field, gesture: &str, text: &str) {
        let event = json!({"gesture": gesture, "begin": true, "text": text});
        self.edit_value(field, event);
    }
}

impl Editor {
    pub(super) fn follow_entry(&mut self, next: &Snapshot) {
        let Some(entry) = &mut self.controls.entry else {
            return;
        };
        let Input::Field(field) = &mut entry.target else {
            return;
        };
        if !entry.begun || field.row().is_none() {
            return;
        }
        if let Some((_, step)) = entry.turns.before
            && self
                .worker
                .step_made()
                .is_some_and(|(made, _)| made == step)
        {
            return;
        }
        let Target { node, key } = &field.target;
        let [before, after] = [&*self.worker.snapshot, next]
            .map(|snapshot| snapshot.interfaces.get(node)?.written(key));
        let (Some(before), Some(after)) = (before, after) else {
            return;
        };
        if before == after {
            return;
        }
        if field.follow_cell(before, after).is_some() {
            entry.begun = false;
            entry.seeks = true;
            entry.start = None;
        } else {
            let dirty = entry.buffer.dirty() || entry.turns.before.is_some();
            self.controls.entry = None;
            if dirty {
                self.refuse("The cell changed. The edit was cancelled.");
            }
        }
    }

    pub(super) fn settle_drags(&mut self) -> bool {
        if self.worker.unfinished.is_empty() {
            return false;
        }
        let held = self.held_target().map(|target| target.node.clone());
        let changed = self.worker.end_drags(held.as_deref());
        let finished = self.worker.unfinished.is_empty() && self.history.finish_drag(&self.worker);
        if changed || finished {
            self.worker.worked();
        }
        changed || finished
    }

    pub(super) fn drop_held(&mut self, cx: &mut Context<Self>) {
        self.controls.sliding = None;
        if matches!(self.drag, Some(Drag::Control(_)))
            && let Some(Drag::Control(drag)) = self.drag.take()
        {
            self.drop_control(*drag);
            self.worker.begin_step();
        }
        if self.settle_drags() {
            self.save_as_it_is(cx);
        }
        cx.notify();
    }

    pub(super) fn drop_control(&mut self, mut drag: ControlDrag) {
        let shift = drag.last.1;
        let pointer = self.last_turn(&mut drag, None, shift);
        if matches!(drag.gesture, Gesture::Hand { .. }) {
            self.finish_control(drag, pointer, shift);
        }
    }

    pub(super) fn last_turn(
        &mut self,
        drag: &mut ControlDrag,
        cursor: Option<Pos>,
        shift: bool,
    ) -> Pos {
        if drag.travel.steers
            && let Some(at) = drag.travel.finish(cursor)
            && at != drag.last.0
        {
            self.update_control(drag, at, shift);
        }
        drag.last.0
    }

    pub(super) fn turned(&self) -> Option<f32> {
        let Some(Drag::Control(drag)) = &self.drag else {
            return None;
        };
        self.turn_of(drag.gesture.target())
    }

    pub(super) fn turn_of(&self, control: &Target) -> Option<f32> {
        let displays = &self.worker.previews.displays;
        displays.get(&control.node)?.turned(&control.key)
    }

    pub(super) fn feel(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(FEEL).await;
                let holds = this.update_in(cx, |this, window, cx| {
                    let Some(Drag::Control(drag)) = &this.drag else {
                        return false;
                    };
                    let (holds, moves) = (drag.travel.holds(), drag.travel.news());
                    if holds && window.held_button().is_none() {
                        this.drop_held(cx);
                        return false;
                    }
                    if moves {
                        let still = MouseMoveEvent {
                            position: this.pointer,
                            pressed_button: Some(MouseButton::Left),
                            modifiers: window.modifiers(),
                        };
                        this.motion(&still, window, cx);
                    }
                    holds
                });
                if !matches!(holds, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    pub(super) fn turning(&self) -> bool {
        matches!(self.drag, Some(Drag::Control(_))) || self.controls.sliding.is_some()
    }

    pub(super) fn held_target(&self) -> Option<&Target> {
        let turned = self.drag.as_ref().and_then(Drag::control);
        turned.or_else(|| self.controls.sliding.as_ref().map(|(target, _)| target))
    }

    pub(super) fn press_slide(&mut self, field: &Field, twice: bool) -> bool {
        if let Some((held, text, value, step)) = self.controls.tapped.take()
            && twice
            && held == *field
        {
            let Target { node, key } = &held.target;
            self.worker
                .within(step, |worker| worker.restore_field(node, key, value));
            self.controls.entry = Some(self.entry_of(held, text));
            return true;
        }
        let Target { node, key } = &field.target;
        if let Some((digits, text)) = self
            .fields(node)
            .unwrap_or_default()
            .into_iter()
            .find(|(other, _)| other == field)
            && let Some(value) = self
                .worker
                .snapshot
                .interfaces
                .get(node)
                .and_then(|spec| spec.written(key))
        {
            self.controls.tapped = Some((digits, text, value.clone(), self.worker.step()));
        }
        false
    }

    pub(super) fn finish_control(&mut self, mut drag: ControlDrag, pointer: Pos, shift: bool) {
        match &mut drag.gesture {
            Gesture::Slide { field, slide } => {
                slide.to(pointer, drag.bounds, shift, true, |event| {
                    self.worker.edit_value(field, event)
                });
                if slide.moved() {
                    self.controls.tapped = None;
                }
            }
            Gesture::Draw { field, draw, text } if draw.clicks() => {
                let (field, text) = (field.clone(), std::mem::take(text));
                self.controls.entry = Some(self.entry_of(field, text));
            }
            Gesture::Hand {
                target,
                source,
                grip,
                ..
            } => {
                let mut event = grip.hand(pointer, drag.bounds, shift, false);
                event["gesture"] = "drag".into();
                self.worker.act(&target.node, &target.key, event, source);
            }
            _ => {}
        }
    }

    pub fn update_control(&mut self, drag: &mut ControlDrag, pointer: Pos, shift: bool) {
        drag.last = (pointer, shift);
        let node = &drag.gesture.target().node;
        let elsewhere = |entry: &Entry| entry.target.target().node != *node;
        self.controls.handed.retain(elsewhere);
        if drag.bounds.size.width <= px(0.) || drag.bounds.size.height <= px(0.) {
            return;
        }
        let (part, stretch) = (drag.bounds, drag.travel.stretch());
        let (controls, worker) = (&mut self.controls, &mut self.worker);
        match &mut drag.gesture {
            Gesture::Action {
                target,
                data,
                press,
                joins,
                grip,
                frame,
            } => {
                let frame = frame.as_ref().map(|frame| frame.get());
                let mut event = grip.to(pointer, part, frame, shift);
                event["gesture"] = json!(if press.is_some() { "press" } else { "drag" });
                event["data"] = data.clone();
                let step = controls.series.join(target, *joins, worker.step());
                worker.within(step, |worker| {
                    worker.action(&target.node, &target.key, event);
                });
            }
            Gesture::Hand {
                target,
                source,
                press,
                grip,
            } => {
                let mut event = grip.hand(pointer, part, shift, true);
                event["gesture"] = json!(if press.is_some() { "press" } else { "drag" });
                worker.act(&target.node, &target.key, event, source);
            }
            Gesture::Slide { field, slide } => {
                slide.to(pointer, part, shift, false, |event| {
                    worker.edit_value(field, event)
                });
            }
            Gesture::Scrub { field, scrub } => {
                scrub.to(pointer, part, stretch, shift, |event| {
                    controls.entry = None;
                    worker.edit_value(field, hastened(event))
                });
            }
            Gesture::Draw { field, draw, .. } => {
                draw.to(pointer, part, stretch, shift, |event, anew| {
                    let rules = field.rules.as_mut().and_then(Value::as_object_mut);
                    if let Some(rules) = rules.filter(|_| anew) {
                        rules.remove("from");
                    }
                    worker.edit_value(field, hastened(event))
                });
            }
        }
    }

    fn paste_block(&mut self, text: &str) {
        if let Some(Entry {
            target: Input::Field(field),
            ..
        }) = self.controls.entry.take()
        {
            self.begin_step();
            self.worker.hand_over(&field, "paste", text);
            self.begin_step();
        }
    }

    pub(super) fn turn_digit(&mut self, x: Pixels, by: f32) {
        let Some(entry) = &mut self.controls.entry else {
            return;
        };
        let Some(before) = entry.turn(x, by).map(|text| entry.stated(&text)) else {
            return;
        };
        if entry.turns.before.is_none() {
            self.begin_step();
            let step = self.worker.step();
            if let Some(entry) = &mut self.controls.entry {
                entry.turns.before = Some((before, step));
            }
        }
        self.show_turned();
    }

    fn show_turned(&mut self) {
        if let Some(entry) = &mut self.controls.entry
            && let Some((_, step)) = entry.turns.before
        {
            let text = entry.buffer.text.to_string();
            entry.buffer.start_from(&text);
            let text = entry.stated(&text);
            let Input::Field(field) = &entry.target else {
                return;
            };
            self.worker
                .within(step, |worker| worker.hand_over(field, "type", &text));
        }
    }

    pub(super) fn leave_entry(&mut self) {
        if let Some(entry) = self.controls.entry.take()
            && let Input::Field(field) = &entry.target
            && let Some((before, step)) = &entry.turns.before
        {
            self.worker
                .within(*step, |worker| worker.hand_over(field, "type", before));
        }
    }

    pub fn commit_entry(&mut self) {
        self.keep_channel();
        let Some(entry) = self.controls.entry.take() else {
            return;
        };
        self.begin_step();
        let result = entry.commit(&mut self.worker);
        self.begin_step();
        match result {
            Some(Err(error)) => self.refuse(error),
            Some(Ok(())) if !entry.answered(&self.worker) => {
                let handed = &mut self.controls.handed;
                handed.retain(|before| before.target != entry.target);
                handed.push(entry);
            }
            _ => {}
        }
    }

    pub(super) fn entry_of(&self, field: Field, text: String) -> Entry {
        Entry {
            begun: self.worker.confirmed(&field.target.node),
            ..Entry::new(Input::Field(field), text)
        }
    }

    fn fields(&self, node: &str) -> Option<Vec<(Field, String)>> {
        let displays = &self.worker.previews.displays;
        let Some(display) = displays.get(node) else {
            return Some(vec![]);
        };
        let mut found = vec![];
        let mut add = |node: &str, display: &Display, part: &Primitive| {
            if let Some(edit) = &part.edit
                && !display.driven.contains_key(&edit.binding)
            {
                let field = Field::placed(node, edit, &display.source);
                found.push((field, edit.text.clone()));
            }
            if let Some(words) = &part.words
                && !display.driven.contains_key(&words.binding)
                && let Some(paper) = words.paper()
                && let Some(spec) = self.worker.snapshot.interfaces.get(node)
            {
                let text = spec.written(&words.binding).and_then(Value::as_str);
                let target = Target::new(node, &words.binding);
                found.push((
                    Field::written(target, paper),
                    text.unwrap_or_default().into(),
                ));
            }
        };
        let card = self.layouts.get(self.holder(node));
        let doors = card.map_or(&[][..], |card| &card.doors);
        if doors.is_empty() {
            display.visit(&mut |part| add(node, display, part));
        } else {
            for end in doors {
                if let Some(display) = displays.get(&end.node)
                    && let Some(line) = display.line(&end.port)
                {
                    line.root.visit(&mut |part| add(&end.node, display, part));
                }
            }
        }
        display.error.is_none().then_some(found)
    }

    pub(super) fn move_entry(&mut self, to: Move, cx: &gpui::App) {
        let Some(Entry {
            target: Input::Field(field),
            start,
            ahead,
            ..
        }) = &self.controls.entry
        else {
            return self.commit_entry();
        };
        if *ahead {
            return;
        }
        let mut fields = self.fields(&field.target.node).unwrap_or_default();
        fields.retain(|(own, text)| {
            own == field || own.paper.is_none_or(|paper| paper.holds(text, cx))
        });
        let first = start.as_ref().unwrap_or(field).clone();
        let above = |(other, _): &&(Field, String)| {
            other.target == first.target && other.near.below.as_ref() == Some(&first.path)
        };
        let next = match to {
            Move::Below => first.onward(),
            Move::Above => {
                let shown = fields.iter().find(above).map(|(field, _)| field.clone());
                shown.or_else(|| first.back())
            }
            Move::Next | Move::Previous => field.beside(&fields, to),
        };
        let start = match to {
            Move::Next => Some(first),
            Move::Previous if first != *field => Some(first),
            _ => None,
        };
        let ahead = next.is_none() && matches!(to, Move::Next);
        let next = next.or_else(|| ahead.then(|| field.clone()));
        self.commit_entry();
        self.controls.entry = next.map(|field| Entry {
            start,
            ahead,
            seeks: !ahead,
            ..Entry::new(Input::Field(field), String::new())
        });
        self.meet_entry();
    }

    pub(super) fn meet_entry(&mut self) {
        let worker = &self.worker;
        self.controls.handed.retain(|entry| !entry.answered(worker));
        let Some(Input::Field(field)) = self.controls.entry.as_ref().map(|entry| &entry.target)
        else {
            return;
        };
        let mut field = field.clone();
        let Some(mut fields) = self.fields(&field.target.node) else {
            return;
        };
        let entry = self.controls.entry.as_mut().unwrap();
        let seat = |field: &Field| fields.iter().position(|(other, _)| other == field);
        let mut at = seat(&field);
        if entry.ahead {
            let next = at.and_then(|at| fields[at].0.beside(&fields, Move::Next));
            at = next.as_ref().and_then(seat);
            if let Some(next) = next {
                entry.target = Input::Field(next.clone());
                entry.ahead = false;
                entry.seeks = true;
                field = next;
            }
        }
        if let Some(at) = at {
            let (field, text) = fields.swap_remove(at);
            if entry.turns.before.is_none() {
                let begun = self.worker.confirmed(&field.target.node);
                entry.meet(field, text);
                entry.begun |= begun;
            } else if self.worker.confirmed(&field.target.node) {
                entry.settle(field, &text);
            }
        } else if self.worker.shows_every_edit() {
            let seeks = std::mem::take(&mut entry.seeks) || entry.begun && field.cell();
            let go = json!({"gesture": GO, "begin": true});
            if seeks && field.reveal_with(&fields) && self.worker.edit_value(&field, go) {
                entry.begun = false;
                entry.target = Input::Field(field);
            } else {
                let lost = field.cell() && entry.buffer.dirty();
                self.controls.entry = None;
                if lost {
                    self.refuse("The cell is no longer available. The edit was cancelled.");
                }
            }
        }
    }

    pub fn edit_entry(
        &mut self,
        edit: keys::Edit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(entry) = &mut self.controls.entry else {
            return false;
        };
        let turns = match edit {
            keys::Edit::Undo => Some(Way::Undo),
            keys::Edit::Redo => Some(Way::Redo),
            _ => None,
        };
        if let Some(way) = turns {
            if entry.travel(way) {
                self.show_turned();
                return true;
            }
            self.controls.entry = None;
            return false;
        }
        let buffer = &mut entry.buffer;
        if let Some(leaf) = &entry.leaf {
            let mut leaf = leaf.borrow_mut();
            leaf.ensure_layout(buffer, window);
            (leaf.reveal, leaf.preferred_x) = (true, None);
        }
        let selected = !buffer.selection.empty();
        match edit {
            keys::Edit::Undo | keys::Edit::Redo | keys::Edit::Find => return false,
            keys::Edit::SelectAll => buffer.select(0..buffer.text.len()),
            keys::Edit::Cut if !selected => {}
            keys::Edit::Cut | keys::Edit::Copy => {
                let text = if selected {
                    buffer.selected()
                } else {
                    buffer.text.to_string()
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                if edit == keys::Edit::Cut {
                    buffer.delete(false, false);
                }
            }
            keys::Edit::Paste => {
                let text = cx.read_from_clipboard().and_then(|s| s.text());
                let text = text.unwrap_or_default();
                if let Some(block) = entry.block(&text) {
                    self.paste_block(&block);
                } else if let Err(error) = entry.paste(&text) {
                    self.refuse(error);
                }
            }
        }
        true
    }

    pub fn edit_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(entry) = &mut self.controls.entry else {
            return false;
        };
        self.controls.typed = Some(std::time::Instant::now());
        let stroke = &event.keystroke;
        let command = stroke.modifiers.control || stroke.modifiers.platform;
        let key = stroke.key.as_str();
        let selected = !entry.buffer.selection.empty();
        if let Some(edit) = keys::edit(stroke).filter(|_| selected || key != "delete") {
            return self.edit_entry(edit, window, cx);
        }
        let extend = stroke.modifiers.shift;
        let word = stroke.modifiers.alt || stroke.modifiers.control;
        let buffer = &mut entry.buffer;
        if let Some(leaf) = entry.leaf.clone() {
            let mut leaf = leaf.borrow_mut();
            leaf.ensure_layout(buffer, window);
            leaf.reveal = true;
            match key {
                "enter" | "return" if command => {
                    drop(leaf);
                    self.commit_entry();
                    return true;
                }
                "enter" | "return" => buffer.newline(),
                "up" | "down" | "pageup" | "pagedown" => {
                    let (down, page) = (key.ends_with("down"), key.starts_with("page"));
                    leaf.vertical(buffer, down, page, extend, window);
                    return true;
                }
                "home" | "end" if !command => leaf.line_edge(buffer, key == "end", extend),
                _ => leaf.preferred_x = None,
            }
            if matches!(key, "enter" | "return" | "home" | "end") {
                leaf.preferred_x = None;
                if !command {
                    return true;
                }
            }
        }
        match key {
            "enter" | "return" => {
                self.move_entry(if extend { Move::Above } else { Move::Below }, cx);
            }
            "escape" => self.leave_entry(),
            "home" => buffer.move_to(0, extend),
            "end" => buffer.move_to(buffer.text.len(), extend),
            "left" | "right" if stroke.modifiers.platform => {
                buffer.move_to(if key == "left" { 0 } else { buffer.text.len() }, extend);
            }
            "left" | "right" => buffer.horizontal(key == "right", extend, word),
            "backspace" | "delete" => buffer.delete(key == "delete", word),
            _ => return !command,
        }
        true
    }
}

impl Typist for Editor {
    fn page(&mut self) -> Option<&mut Buffer> {
        Some(&mut self.controls.entry.as_mut()?.buffer)
    }

    fn enter(&mut self, text: &str, put: impl FnOnce(&mut Buffer, &str), cx: &mut Context<Self>) {
        let Some(entry) = &mut self.controls.entry else {
            return;
        };
        self.controls.typed = Some(std::time::Instant::now());
        if let Some(leaf) = &entry.leaf {
            leaf.borrow_mut().reveal = true;
        }
        if let Err(error) = entry.insert(text, put) {
            self.refuse(error);
        }
        cx.notify();
    }

    fn caret(&mut self, range: Range<usize>) -> Option<Bounds<Pixels>> {
        let entry = self.controls.entry.as_ref()?;
        match &entry.leaf {
            Some(leaf) => leaf.borrow().caret_bounds(&entry.buffer, range),
            None => entry.caret.get(),
        }
    }

    fn index(&mut self, _: Pos) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::display::legible;
    use super::*;

    fn number() -> Input {
        let target = Target::new("number-1", "value");
        Input::Field(Field::new(target, String::new(), Some(json!({}))))
    }

    fn write(entry: &mut Entry, text: &str) -> Result<(), &'static str> {
        entry.insert(text, |page, text| page.write(None, text))
    }

    #[test]
    fn every_number_field_reads_a_number_as_people_type_it() {
        let number = |text: &str| {
            let n = decimal_point(text.trim()).parse::<f64>().ok();
            n.filter(|n| n.is_finite())
        };
        for (text, n) in [
            ("1,5", 1.5),
            (" -,25 ", -0.25),
            ("0,125", 0.125),
            ("1234,567", 1234.567),
            ("1,2345e3", 1234.5),
            (".5", 0.5),
            ("5.", 5.),
            ("+5", 5.),
        ] {
            assert_eq!(number(text), Some(n), "{text}");
        }
        for text in [
            "1,000", "-12,345", "1,2,3", "1.234,5", "1,", ",", "", "4e", "inf", "nan", "1e999",
        ] {
            assert_eq!(number(text), None, "{text}");
        }
        assert_eq!(decimal_point("1,5 s"), "1.5 s");
    }

    #[test]
    fn a_copied_line_fits_into_a_field() {
        let field = |target| Entry::new(target, "Old".into());
        let name = Input::Name(Target::new("group-1", ""));
        for (target, copied, text) in [
            (&name, "Größe (m²)\r\n", "Größe (m²)"),
            (&name, "\nTwo\r\nlines\tand a tab", "Two lines and a tab"),
            (&number(), "12.5\n", "12.5"),
        ] {
            let mut entry = field(target.clone());
            entry.paste(copied).unwrap();
            assert_eq!(entry.buffer.text, text);
        }
        let address = Field::new(
            Target::new("out", "device"),
            String::new(),
            Some(json!({"words": true, "address": "midi:"})),
        );
        assert!(field(Input::Field(address)).dial().is_none());
        assert!(field(number()).dial().is_some());
        let mut entry = field(name);
        entry.paste(&"a".repeat(LONGEST_NAME)).unwrap();
        assert_eq!(write(&mut entry, "b"), Err(NO_ROOM));
        assert_eq!(entry.buffer.text.len(), LONGEST_NAME);
    }

    #[test]
    fn an_open_cell_follows_its_row_and_never_guesses_between_copies() {
        let mut field = Field::new(Target::new("n", "table"), "/rows/1/0".into(), None);
        field.near.below = Some("/rows/2/0".into());
        let before = json!({"rows":[["A"], ["B"], ["C"]]});
        let insert = json!({"rows":[["X"], ["A"], ["B"], ["C"]]});
        let copies = json!({"rows":[["B"], ["A"], ["B"]]});
        assert!(field.follow_cell(&before, &copies).is_none());
        assert!(
            field
                .follow_cell(&before, &json!({"rows":[["A"], ["C"]]}))
                .is_none()
        );
        field.follow_cell(&before, &insert).unwrap();
        assert_eq!(field.path, "/rows/2/0");
        let before = json!({"names":["Name","Price"],"rows":[["Alpha","1"],["Berry","2"]]});
        let after =
            json!({"names":["Other","Price","Name"],"rows":[["x","2","Berry"],["y","1","Alpha"]]});
        let mut cell = field.at("/rows/1/0".into(), Some("/rows/2/0".into()));
        cell.follow_cell(&before, &after).unwrap();
        assert_eq!(cell.path, "/rows/0/2");
        let mut header = field.at("/names/0".into(), Some("/rows/0/0".into()));
        header.follow_cell(&before, &after).unwrap();
        assert_eq!(header.path, "/names/2");
    }

    #[test]
    fn enter_goes_down_from_the_start_of_a_row_and_a_block_goes_to_the_card() {
        let cell = |edit: Value| Field::placed("n", &serde_json::from_value(edit).unwrap(), &None);
        let mut field = cell(json!({
            "binding":"rows", "path":"/2/amount/0", "below":"/3/amount/0", "text":"", "action":"fill"
        }));
        for path in ["/3/amount/0", "/4/amount/0", "/5/amount/0"] {
            field = field.onward().unwrap();
            assert_eq!(field.path, path);
        }
        for path in [
            "/4/amount/0",
            "/3/amount/0",
            "/2/amount/0",
            "/1/amount/0",
            "/0/amount/0",
        ] {
            field = field.back().unwrap();
            assert_eq!(field.path, path);
        }
        assert!(field.back().is_none());
        let alone = cell(json!({"binding":"rows", "path":"/0", "text":""}));
        assert!(alone.onward().is_none() && alone.back().is_none());

        let [name, text, under] = [
            ["/0/name", "/1/name"],
            ["/0/text", "/3/text"],
            ["/1/name", "/2/name"],
        ]
        .map(|[path, below]| {
            cell(json!({
                "binding":"rows", "path":path, "below":below, "next":"/1/name", "text":""
            }))
        });
        let shown = [(name.clone(), String::new()), (text.clone(), String::new())];
        assert_eq!(name.beside(&shown, Move::Next), Some(under.clone()));
        assert_eq!(text.beside(&shown, Move::Previous), Some(name.clone()));
        let mut entry = Entry {
            start: Some(name.clone()),
            ..Entry::new(Input::Field(name.clone()), String::new())
        };
        entry.meet(text, String::new());
        assert_eq!(entry.start, Some(name));
        entry.meet(under, String::new());
        assert_eq!(entry.start, None);

        let mut entry = Entry::new(Input::Field(field.clone()), String::new());
        for (copied, block) in [
            ("1\t2\r\n3\t4\r\n", Some("1\t2\n3\t4")),
            ("one\ntwo", Some("one\ntwo")),
            ("one line\r\n", None),
        ] {
            assert_eq!(entry.block(copied).as_deref(), block);
        }
        assert_eq!(
            Entry::new(Input::Field(alone), String::new()).block("1\n2"),
            None
        );
        entry.meet(field.clone(), "shown".into());
        assert!(entry.selected() && !entry.buffer.dirty());
        write(&mut entry, "typed").unwrap();
        entry.meet(field, "late".into());
        assert_eq!(entry.buffer.text, "typed");
        assert!(entry.buffer.dirty());
    }

    fn along(x: f32) -> Pos {
        Pos::new(px(x), px(0.))
    }

    fn lay(entry: &Entry) {
        let ends = (0..=entry.buffer.text.len()).map(|at| (at, px(10. * at as f32)));
        entry.laid.replace(Some(Laid {
            field: Bounds::default(),
            left: px(0.),
            shift: px(0.),
            ends: ends.collect(),
        }));
    }

    #[test]
    fn a_double_click_selects_word_by_word() {
        let name = Input::Name(Target::new("group-1", ""));
        let mut entry = Entry::new(name, "one two three".into());
        lay(&entry);
        entry.press(along(50.), 2, false);
        for (x, text) in [(52., "two"), (90., "two three"), (10., "one two")] {
            entry.sweep(along(x));
            assert_eq!(entry.buffer.selected(), text);
        }
    }

    #[test]
    fn a_trembling_press_leaves_the_whole_value_selected() {
        let mut entry = Entry::new(number(), "12.5".into());
        entry.sweep = Some(Sweep::new(None, along(10.), 1));
        lay(&entry);
        for x in [11., 8., 12.] {
            entry.sweep(along(x));
            assert!(entry.selected());
        }
        entry.sweep(along(30.));
        assert_eq!(entry.buffer.selected(), "2.");
        entry.sweep(along(11.));
        assert!(entry.buffer.selection.empty());
    }

    #[test]
    fn typing_has_a_history_of_its_own() {
        let name = Input::Name(Target::new("group-1", ""));
        let mut entry = Entry::new(name, "Group".into());
        assert!(!entry.travel(Way::Undo));
        for letter in ["S", "u", "n"] {
            write(&mut entry, letter).unwrap();
        }
        entry.buffer.delete(false, false);
        write(&mut entry, "m").unwrap();
        for text in [" of", " all"] {
            entry.paste(text).unwrap();
        }
        let texts = ["Sum of all", "Sum of", "Sum", "Su", "Sun", "Group"];
        for text in texts {
            assert_eq!(entry.buffer.text, text);
            assert!(entry.travel(Way::Undo));
        }
        assert!(entry.selected());
        assert!(entry.travel(Way::Redo));
        assert_eq!(entry.buffer.text, "Sun");
        assert!(!entry.selected());
        write(&mut entry, "s").unwrap();
        assert!(entry.travel(Way::Redo));
        assert_eq!(entry.buffer.text, "Suns");
    }

    #[test]
    fn a_selection_replaces_only_its_range_and_never_discards_a_draft() {
        let target = Input::Name(Target::new("group-1", ""));
        let mut entry = Entry::new(target, "Ice e\u{301} sea".into());
        entry.buffer.move_to(4, false);
        entry.buffer.horizontal(true, true, false);
        assert_eq!(entry.buffer.selected(), "e\u{301}");
        entry.paste("and").unwrap();
        assert_eq!(entry.buffer.text, "Ice and sea");
        entry.buffer.select(0..entry.buffer.text.len());
        assert!(entry.selected() && entry.buffer.dirty());
        assert!(entry.travel(Way::Undo));
        assert!(!entry.buffer.dirty());
        assert_eq!(entry.buffer.selected(), "e\u{301}");
        assert!(entry.travel(Way::Redo));
        assert_eq!(entry.buffer.selected(), "Ice and sea");
    }

    #[test]
    fn blanks_and_breaks_are_only_drawn_as_signs() {
        let original = "  雪\r\nFog\troom 🚲 ";
        let name = Input::Name(Target::new("group-1", ""));
        let mut entry = Entry::new(name, original.into());
        let (line, places) = legible(original);
        assert_eq!(line, "␣␣雪↵Fog⇥room 🚲␣");
        assert_eq!(places[original.len()], line.len());
        assert_eq!(entry.buffer.selected(), original);
        assert!(!entry.buffer.dirty());
        let start = original.find("room").unwrap();
        entry.buffer.select(start..start + 4);
        assert_eq!(&line[places[start]..places[start + 4]], "room");
        entry.paste("bank").unwrap();
        assert_eq!(entry.buffer.text, "  雪\r\nFog\tbank 🚲 ");
        assert!(entry.travel(Way::Undo));
        assert!(!entry.buffer.dirty());
    }

    #[test]
    fn an_oversized_paste_does_not_turn_into_a_different_number() {
        let mut entry = Entry::new(number(), "2.5".into());
        assert!(entry.paste(&"1".repeat(257)).is_err());
        assert_eq!(entry.buffer.selected(), "2.5");
        assert!(!entry.travel(Way::Undo));
        entry.buffer.horizontal(false, false, false);
        write(&mut entry, "1").unwrap();
        entry.buffer.delete(true, false);
        assert_eq!(entry.buffer.text, "1.5");
        entry.buffer.delete(false, false);
        assert_eq!(entry.buffer.text, ".5");
    }
}
