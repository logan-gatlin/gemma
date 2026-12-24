use super::buffer::Buffer;
use super::clipboard::Transfer;
use super::display::{AlphaBindings, Control, Language, single_line};
use super::document::LONGEST_NAME;
use super::history::Way;
use super::typing::Typist;
use super::*;
use gemma::Values;
use gpui::{ClipboardItem, KeyDownEvent, Size};
use serde_json::{Value, json};
use std::{borrow::Cow, cell::Cell, f64::consts::TAU, ops::Range, rc::Rc, sync::Arc};

#[derive(Clone, Copy, Debug, Default)]
pub struct Hsv {
    pub hue: f64,
    pub saturation: f64,
    pub value: f64,
}

impl Hsv {
    pub fn from_rgb([r, g, b]: [f64; 3]) -> Self {
        let value = r.max(g).max(b);
        let range = value - r.min(g).min(b);
        if range == 0. {
            return Self {
                value,
                ..Self::default()
            };
        }
        let sector = if value == r {
            (g - b) / range
        } else if value == g {
            2. + (b - r) / range
        } else {
            4. + (r - g) / range
        };
        Self {
            hue: sector.rem_euclid(6.) / 6.,
            saturation: range / value,
            value,
        }
    }

    pub fn rgb(self) -> [f64; 3] {
        [5., 3., 1.].map(|offset| {
            let k = (self.hue * 6. + offset).rem_euclid(6.);
            self.value * (1. - self.saturation * k.min(4. - k).clamp(0., 1.))
        })
    }

    pub fn at(x: f64, y: f64, value: f64) -> Self {
        Self {
            hue: (-y).atan2(x).rem_euclid(TAU) / TAU,
            saturation: x.hypot(y).min(1.),
            value,
        }
    }

    pub fn marker(self) -> (f32, f32) {
        let (s, c) = (self.hue * TAU).sin_cos();
        ((c * self.saturation) as f32, (-s * self.saturation) as f32)
    }
}

fn color_byte(value: f64) -> u32 {
    (value.clamp(0., 1.) * 255.).round() as u32
}

pub fn packed(rgb: [f64; 3]) -> u32 {
    let [r, g, b] = rgb.map(color_byte);
    r << 16 | g << 8 | b
}

pub fn hex_color(color: u32, opacity: Option<f64>) -> String {
    match opacity {
        Some(a) => format!("#{color:06X}{:02X}", color_byte(a)),
        None => format!("#{color:06X}"),
    }
}

fn parse_hex(text: &str) -> Option<([f64; 3], Option<f64>)> {
    let text = text.trim();
    let hex = text.strip_prefix('#').unwrap_or(text);
    if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut bits = u32::from_str_radix(hex, 16).ok()?;
    let (width, mask) = match hex.len() {
        3 | 4 => (4, 15u32),
        6 | 8 => (8, 255),
        _ => return None,
    };
    let channel = |n: u32| (n & mask) as f64 / mask as f64;
    let opacity = matches!(hex.len(), 4 | 8).then(|| channel(bits));
    if opacity.is_some() {
        bits >>= width;
    }
    Some(([2, 1, 0].map(|i| channel(bits >> (i * width))), opacity))
}

fn hex_edit(key: &str, alpha: Option<&AlphaBindings>, text: &str) -> Option<Values> {
    let (rgb, opacity) = parse_hex(text)?;
    let mut patch = Values::from([(key.to_owned(), json!(rgb))]);
    if let Some(value) = opacity {
        let bindings = alpha?;
        patch.insert(bindings.enabled.clone(), json!(true));
        patch.insert(bindings.opacity.clone(), json!(value));
    }
    Some(patch)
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

pub fn rgb_values(value: &Value) -> Option<[f64; 3]> {
    let [r, g, b] = value.as_array()?.first_chunk::<3>()?;
    Some([r.as_f64()?, g.as_f64()?, b.as_f64()?].map(|v| v.clamp(0., 1.)))
}

pub fn direction_angle(value: &Value) -> Option<f64> {
    let [x, y] = value.as_array()?.as_slice() else {
        return None;
    };
    let (x, y) = (x.as_f64()?, y.as_f64()?);
    (x != 0. || y != 0.).then(|| y.atan2(x))
}

pub(super) fn calibrated_scrub(initial: f64, pixels: f64, rate: f64) -> f64 {
    let unit = 10_f64.powi((32. / rate).log10().ceil().max(0.) as i32);
    let ticks = (pixels * rate * unit).round();
    if !unit.is_finite() || !ticks.is_finite() {
        return initial + pixels * rate;
    }
    let start = (initial * unit).round();
    if start / unit == initial {
        (start + ticks) / unit
    } else {
        initial + ticks / unit
    }
}

fn unit_direction(radians: f64) -> Value {
    let (y, x) = radians.sin_cos();
    json!([x, y])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldPart {
    Scalar,
    Component(usize),
    Angle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub target: Target,
    pub path: String,
    pub part: FieldPart,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub integer: bool,
    pub precise: bool,
    pub inline_entry: bool,
    pub profile: Option<String>,
    pub increment: Option<f64>,
}

impl Field {
    pub fn new(node: &str, control: &Control, integer: bool, part: FieldPart) -> Self {
        Self {
            target: Target::new(node, &control.binding),
            path: control.path.clone(),
            part,
            min: control.min,
            max: control.max,
            integer,
            precise: control.precise,
            inline_entry: control.inline_entry && control.face.is_some() && control.standalone,
            profile: control.profile.clone(),
            increment: control.step,
        }
    }

    pub fn range(&self) -> Option<(f64, f64)> {
        let (min, max) = (self.min?, self.max?);
        (max > min).then_some((min, max))
    }

    pub fn value(&self, values: &Values) -> Option<f64> {
        let raw = values.get(&self.target.key)?.pointer(&self.path)?;
        match self.part {
            FieldPart::Scalar => raw.as_f64(),
            FieldPart::Component(i) => raw[i].as_f64(),
            FieldPart::Angle => {
                direction_angle(raw).map(|angle| angle.to_degrees().rem_euclid(360.))
            }
        }
    }

    pub fn step(&self) -> f64 {
        if let Some(step) = self.increment {
            step
        } else if self.integer || self.part == FieldPart::Angle {
            1.
        } else {
            self.range().map_or(0.1, |(min, max)| (max - min) / 100.)
        }
    }

    fn scrub_value(&self, initial: f64, pixels: f64, fine: bool) -> f64 {
        let default = self.step() / if self.integer { 8. } else { 4. };
        let mut per_pixel = default;
        if self.increment.is_none() && self.range().is_none() && self.part != FieldPart::Angle {
            let target = initial.abs() / 200.;
            if target > default {
                let decade = 10_f64.powi(target.log10().floor() as i32);
                let scaled = target / decade;
                let factor = if scaled < 1.5 {
                    1.
                } else if scaled < 3.5 {
                    2.
                } else if scaled < 7.5 {
                    5.
                } else {
                    10.
                };
                per_pixel = default.max(decade * factor);
            }
        }
        let rate = per_pixel / if fine { 10. } else { 1. };
        if per_pixel > default {
            initial + pixels.round() * rate
        } else {
            calibrated_scrub(initial, pixels, rate)
        }
    }

    fn checked(&self, n: f64) -> Value {
        let n = n.clamp(self.min.unwrap_or(f64::MIN), self.max.unwrap_or(f64::MAX));
        if self.part == FieldPart::Angle {
            unit_direction(n.rem_euclid(360.).to_radians())
        } else if self.integer && self.precise {
            json!(n.round())
        } else if self.integer {
            json!(n.round().clamp(-9007199254740991., 9007199254740991.) as i64)
        } else {
            json!(n)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Number(Field),
    Hex(Target, Option<AlphaBindings>),
    Item(Target, String, bool),
    Weight(Target, String),
    Name(Target),
}

impl Input {
    pub fn target(&self) -> &Target {
        match self {
            Self::Number(field) => &field.target,
            Self::Hex(target, ..)
            | Self::Item(target, ..)
            | Self::Weight(target, ..)
            | Self::Name(target) => target,
        }
    }

    fn room(&self) -> usize {
        match self {
            Self::Name(_) => LONGEST_NAME,
            _ => 256,
        }
    }
}

const NO_NUMBER: &str = "Enter a number, for example 12.5.";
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

fn parse_number(text: &str) -> Option<f64> {
    let n = decimal_point(text.trim()).parse::<f64>().ok()?;
    n.is_finite().then_some(n)
}

fn parse_item(text: &str, old: &Value, nullable: bool) -> Result<Value, &'static str> {
    Ok(match serde_json::from_str(text) {
        Ok(Value::Null) if nullable => Value::Null,
        Ok(value @ (Value::Bool(_) | Value::Number(_) | Value::String(_))) => value,
        _ if old.is_number() && text.trim().is_empty() => return Err(NO_NUMBER),
        _ => match parse_number(text).filter(|_| old.is_number()) {
            Some(n) => json!(n),
            None => text.into(),
        },
    })
}

#[derive(Clone, PartialEq)]
pub(super) struct NumberDraft {
    pub entry: gemma::NumberEntry,
    pub selection: [usize; 2],
}

pub struct Entry {
    pub target: Input,
    pub initial_number: Option<f64>,
    pub buffer: Buffer,
    pub(super) press: Option<Pixels>,
    pub(super) caret: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Entry {
    pub fn new(target: Input, initial_number: Option<f64>, text: String) -> Self {
        let mut buffer = Buffer::new(&text, Language::Text);
        buffer.select(0..text.len());
        Self {
            target,
            initial_number,
            buffer,
            press: None,
            caret: Rc::default(),
        }
    }

    pub(super) fn select_to(&mut self, x: Pixels, place: impl Fn(Pixels) -> Option<usize>) {
        let text = &self.buffer.text;
        let place = |x| place(x).filter(|&i| i <= text.len() && text.is_char_boundary(i));
        if self.press.is_some_and(|press| (x - press).abs() < px(3.)) {
            return;
        }
        let from = self.press.and_then(place);
        if let Some(to) = place(x) {
            self.press = None;
            if let Some(from) = from {
                self.buffer.move_to(from, false);
            }
            self.buffer.move_to(to, true);
        }
    }

    pub fn selected(&self) -> bool {
        !self.buffer.selection.empty()
            && self.buffer.selection.range() == (0..self.buffer.text.len())
    }

    fn insert(
        &mut self,
        text: &str,
        put: impl FnOnce(&mut Buffer, &str),
    ) -> Result<(), &'static str> {
        let text = text.trim_matches(['\r', '\n']).replace("\r\n", " ");
        let text = text.replace(char::is_control, " ");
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

    fn travel(&mut self, way: Way) -> bool {
        if self.buffer.revision == 0 {
            return false;
        }
        self.buffer.undo(way == Way::Redo);
        true
    }

    pub fn number_face(&self) -> Option<NumberDraft> {
        let Input::Number(field) = &self.target else {
            return None;
        };
        let selection = self.buffer.selection;
        field.inline_entry.then(|| NumberDraft {
            entry: gemma::NumberEntry {
                node: field.target.node.clone(),
                key: field.target.key.clone(),
                path: field.path.clone(),
                text: single_line(&self.buffer.text.to_string()).into_owned(),
                selected: self.selected(),
            },
            selection: [selection.anchor, selection.head]
                .map(|i| self.buffer.text.byte_to_utf16_idx(i)),
        })
    }

    pub fn commit(self, worker: &mut Worker) -> Option<Result<(), &'static str>> {
        if !self.buffer.dirty() {
            return None;
        }
        let text = self.buffer.text.to_string();
        let setting = |worker: &Worker, target: &Target| {
            let spec = worker.snapshot.interfaces.get(&target.node)?;
            spec.config.get(&target.key).cloned()
        };
        match self.target {
            Input::Weight(target, name) => {
                let Some(n) = parse_number(&text).filter(|n| *n >= 0.) else {
                    return Some(Err("Enter a number that is not negative."));
                };
                let mut weights = setting(worker, &target)?;
                weights.as_object_mut()?.insert(name, json!(n));
                worker.set_field(&target.node, &target.key, weights);
            }
            Input::Item(target, index, nullable) => {
                let mut list = setting(worker, &target)?;
                let item = list.pointer_mut(&index)?;
                match parse_item(&text, item, nullable) {
                    Ok(value) => *item = value,
                    Err(error) => return Some(Err(error)),
                }
                worker.set_field(&target.node, &target.key, list);
            }
            Input::Name(Target { node, key: port }) => {
                let name = text.trim().to_owned();
                if name.is_empty() {
                    return Some(Err("Enter a name."));
                }
                worker.queue(if port.is_empty() {
                    Edit::RenameGroup(node, name)
                } else {
                    Edit::RenamePort(Endpoint { node, port }, name)
                });
            }
            Input::Hex(target, alpha) => {
                let Some(patch) = hex_edit(&target.key, alpha.as_ref(), &text) else {
                    return Some(Err(if alpha.is_some() {
                        "Enter #RGB, #RGBA, #RRGGBB or #RRGGBBAA."
                    } else {
                        "Enter a 3- or 6-digit hex color."
                    }));
                };
                worker.set(&target.node, patch);
            }
            Input::Number(field) if field.profile.is_some() => worker.edit_number(
                &field,
                json!({"kind":"parse", "text":decimal_point(&text), "initial":self.initial_number}),
            ),
            Input::Number(field) => {
                let Some(n) = parse_number(&text) else {
                    return Some(Err(NO_NUMBER));
                };
                worker.set_number(&field, n, None);
            }
        }
        Some(Ok(()))
    }
}

const PAUSE: std::time::Duration = std::time::Duration::from_secs(1);

#[derive(Default)]
pub struct Controls {
    pub pressed: Option<Target>,
    pub(super) claims_press: bool,
    pub(super) sliding: Option<(Target, std::time::Instant)>,
    pub entry: Option<Entry>,
    pub(super) typed: Option<std::time::Instant>,
    pub(super) dark: HashMap<Target, Hsv>,
    pub expanded: HashSet<Target>,
    pub(super) closed: Vec<Socket>,
    pub(super) pull: Option<pull::Pull>,
    pub(super) choosing: Option<gpui::Task<()>>,
}

impl Controls {
    pub(super) fn busy(&self) -> bool {
        let typing = self.typed.is_some_and(|at| at.elapsed() < PAUSE);
        self.pressed.is_some() || self.sliding.is_some() || self.entry.is_some() && typing
    }
}

pub struct Weights {
    keys: Option<Vec<String>>,
    values: Vec<f64>,
    active: Vec<usize>,
    total: f64,
}

impl Weights {
    pub fn new(values: &Value, inputs: &[String], available: &HashSet<String>) -> Self {
        let values = values
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| v.as_f64().unwrap_or(1.))
            .collect();
        Self::from_values(values, inputs, available)
    }

    fn from_values(mut values: Vec<f64>, inputs: &[String], available: &HashSet<String>) -> Self {
        if values.len() < inputs.len() {
            values.resize(inputs.len(), 1.);
        }
        let active: Vec<_> = inputs
            .iter()
            .enumerate()
            .filter_map(|(i, name)| available.contains(name).then_some(i))
            .collect();
        let mut total: f64 = active.iter().map(|&i| values[i]).sum();
        if total == 0. {
            for &i in &active {
                values[i] = 1.;
            }
            total = active.len() as f64;
        }
        Self {
            keys: None,
            values,
            active,
            total,
        }
    }

    pub fn variadic(values: &Value, inputs: &[String], available: &HashSet<String>) -> Self {
        let ordered = inputs
            .iter()
            .map(|name| values.get(name).and_then(Value::as_f64).unwrap_or(1.))
            .collect();
        let mut weights = Self::from_values(ordered, inputs, available);
        weights.keys = Some(inputs.to_vec());
        weights
    }

    fn setting(&self, index: usize, fraction: f64) -> Value {
        let next = self.adjusted(index, fraction);
        if let Some(keys) = &self.keys {
            Value::Object(
                keys.iter()
                    .cloned()
                    .zip(next.into_iter().map(Value::from))
                    .collect(),
            )
        } else {
            json!(next)
        }
    }

    pub fn share(&self, index: usize) -> Option<f64> {
        self.active
            .contains(&index)
            .then(|| self.values[index] / self.total)
    }

    pub fn editable(&self) -> bool {
        self.active.len() > 1
    }

    fn adjusted(&self, index: usize, fraction: f64) -> Vec<f64> {
        let mut next = self.values.clone();
        let others = self.active.iter().copied().filter(|&i| i != index);
        let other_total: f64 = others.clone().map(|i| self.values[i]).sum();
        let share = fraction.clamp(0., 1.);
        next[index] = share * self.total;
        for i in others {
            let ratio = if other_total > 0. {
                self.values[i] / other_total
            } else {
                1. / (self.active.len() - 1) as f64
            };
            next[i] = (1. - share) * self.total * ratio;
        }
        next
    }
}

#[derive(Clone, Copy, Default)]
pub struct Flick {
    pub start: Pixels,
    latched: Option<bool>,
}

impl Flick {
    fn move_to(&mut self, y: Pixels, height: Pixels) -> Option<bool> {
        let travel = y - self.start;
        if travel.abs() < (height * 0.12).clamp(px(3.), px(12.)) {
            return None;
        }
        let on = travel < px(0.);
        (self.latched.replace(on) != Some(on)).then_some(on)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Grip {
    press: Option<Pos>,
    moved: bool,
}

impl Grip {
    fn travel(&mut self, pointer: Pos, part: Size<Pixels>) -> (f64, f64) {
        let way = pointer - *self.press.get_or_insert(pointer);
        self.moved |= way.magnitude() >= 3.;
        if !self.moved {
            return (0., 0.);
        }
        (
            f64::from(way.x / part.width),
            f64::from(way.y / part.height),
        )
    }
}

#[derive(Clone)]
pub enum Gesture {
    Flick {
        target: Target,
        state: Flick,
    },
    Weight(Target, usize, Arc<Weights>),
    Wheel(Target, f64),
    Brightness(Target, Hsv),
    Direction(Target),
    Slider(Field),
    Axis {
        field: Field,
        vertical: bool,
        reverse: bool,
    },
    Action {
        target: Target,
        data: Value,
        press: Option<MouseButton>,
        grip: Grip,
    },
    Scrub {
        field: Field,
        initial: f64,
        start: Pixels,
        click: Option<String>,
    },
    Rotary {
        field: Field,
        start: Pos,
        initial: f64,
    },
}

#[derive(Clone)]
pub struct ControlDrag {
    pub(super) travel: wrap::Travel,
    pub press: std::time::Instant,
    pub gesture: Gesture,
    pub bounds: Bounds<Pixels>,
}

impl ControlDrag {
    pub(super) fn relative(&self) -> bool {
        matches!(self.gesture, Gesture::Scrub { .. } | Gesture::Rotary { .. })
    }
}

impl Gesture {
    pub(super) fn shows_ahead(&self) -> bool {
        matches!(
            self,
            Self::Slider(_) | Self::Weight(..) | Self::Scrub { .. } | Self::Flick { .. }
        )
    }

    pub fn target(&self) -> &Target {
        match self {
            Self::Weight(t, ..)
            | Self::Wheel(t, _)
            | Self::Brightness(t, _)
            | Self::Direction(t) => t,
            Self::Slider(field)
            | Self::Axis { field, .. }
            | Self::Scrub { field, .. }
            | Self::Rotary { field, .. } => &field.target,
            Self::Action { target, .. } | Self::Flick { target, .. } => target,
        }
    }
}

impl Worker {
    pub(super) fn set_number(&mut self, field: &Field, n: f64, press: Option<std::time::Instant>) {
        let Target { node: id, key } = &field.target;
        let Some(spec) = self.snapshot.interfaces.get(id) else {
            return;
        };
        if !n.is_finite() {
            return;
        }
        let mut value = field.checked(n);
        if let FieldPart::Component(index) = field.part {
            let Some(mut vec) = spec.config.get(key).cloned() else {
                return;
            };
            let Some(item) = vec.get_mut(index) else {
                return;
            };
            *item = value;
            value = vec;
        } else if !field.path.is_empty() {
            let Some(mut all) = spec.config.get(key).cloned() else {
                return;
            };
            let Some(item) = all.pointer_mut(&field.path) else {
                return;
            };
            *item = value;
            value = all;
        }
        match press {
            Some(press) => self.scrub_field(id, key, value, press),
            None => self.set_field(id, key, value),
        }
    }
}

impl Editor {
    pub(super) fn release_button(&mut self, cx: &mut Context<Self>) {
        self.controls.sliding = None;
        if let Some(target) = self.controls.pressed.take() {
            self.worker.release_button(&target.node, &target.key);
            cx.notify();
        }
    }

    pub(super) fn turning(&self) -> bool {
        matches!(self.drag, Some(Drag::Control(_))) || self.controls.sliding.is_some()
    }

    fn drag_color(&mut self, target: &Target, color: Hsv, press: std::time::Instant) {
        if color.value == 0. {
            self.controls.dark.insert(target.clone(), color);
        } else {
            self.controls.dark.remove(target);
        }
        self.drag_field(target, json!(color.rgb()), press);
    }

    fn drag_field(&mut self, target: &Target, value: Value, press: std::time::Instant) {
        self.worker
            .scrub_field(&target.node, &target.key, value, press);
    }

    fn drag_axis(&mut self, field: &Field, position: f64, press: std::time::Instant) {
        if let Some((min, max)) = field.range() {
            let offset = (max - min) * position.clamp(0., 1.);
            let delta = field
                .increment
                .map_or(offset, |step| (offset / step).round() * step);
            self.worker.set_number(field, min + delta, Some(press));
        }
    }

    pub(super) fn finish_control(&mut self, mut drag: ControlDrag, pointer: Pos) {
        if let Gesture::Scrub {
            field,
            initial,
            click: Some(text),
            ..
        } = drag.gesture
        {
            let initial = field.profile.as_ref().map(|_| initial);
            self.controls.entry = Some(Entry::new(Input::Number(field), initial, text));
            return;
        }
        if let Gesture::Flick { target, state } = &mut drag.gesture {
            let value = state
                .move_to(pointer.y, drag.bounds.size.height)
                .or_else(|| {
                    if state.latched.is_some() {
                        return None;
                    }
                    let spec = self.worker.snapshot.interfaces.get(&target.node)?;
                    Some(!spec.config.get(&target.key)?.as_bool()?)
                });
            if let Some(value) = value {
                self.worker
                    .set_field(&target.node, &target.key, value.into());
            }
        }
    }

    pub fn update_control(&mut self, drag: &mut ControlDrag, pointer: Pos, fine: bool) {
        if drag.bounds.size.width <= px(0.) || drag.bounds.size.height <= px(0.) {
            return;
        }
        let relative = pointer - drag.bounds.origin;
        let x = f64::from(relative.x / drag.bounds.size.width);
        let y = f64::from(relative.y / drag.bounds.size.height);
        let press = drag.press;
        match &mut drag.gesture {
            Gesture::Flick { target, state } => {
                if let Some(value) = state.move_to(pointer.y, drag.bounds.size.height) {
                    self.worker
                        .set_field(&target.node, &target.key, value.into());
                }
            }
            Gesture::Weight(target, index, initial) => {
                let share = (x * 100.).round() / 100.;
                self.drag_field(target, initial.setting(*index, share), press);
            }
            Gesture::Wheel(target, value) => {
                self.drag_color(
                    target,
                    Hsv::at(
                        2. * x - 1.,
                        2. * y - 1.,
                        if *value == 0. { 1. } else { *value },
                    ),
                    press,
                );
            }
            Gesture::Brightness(target, hsv) => {
                self.drag_color(
                    target,
                    Hsv {
                        value: (1. - y).clamp(0., 1.),
                        ..*hsv
                    },
                    press,
                );
            }
            Gesture::Direction(target) => {
                let offset = pointer - drag.bounds.center();
                if offset == Pos::default() {
                    return;
                }
                let angle = f64::from(-f32::from(offset.y)).atan2(f64::from(f32::from(offset.x)));
                self.drag_field(target, unit_direction(angle), press);
            }
            Gesture::Action {
                target,
                data,
                press,
                grip,
            } => {
                let begin = grip.press.is_none();
                let (dx, dy) = grip.travel(pointer, drag.bounds.size);
                self.worker.action(
                    &target.node,
                    &target.key,
                    json!({
                        "x":x.clamp(0.,1.),"y":y.clamp(0.,1.),"shift":fine,
                        "dx":dx,"dy":dy,"begin":begin,
                        "gesture":if press.is_some() {"press"} else {"drag"},
                        "data":data,
                    }),
                );
            }
            Gesture::Slider(field) => self.drag_axis(field, x, press),
            Gesture::Axis {
                field,
                vertical,
                reverse,
            } => {
                let n = if *vertical { y } else { x };
                self.drag_axis(field, if *reverse { 1. - n } else { n }, press);
            }
            Gesture::Rotary {
                field,
                start,
                initial,
            } => {
                let offset = pointer - *start;
                let distance = drag.travel.distance(offset.x - offset.y);
                let rate = field.step() / if fine { 10. } else { 1. };
                let n = calibrated_scrub(*initial, distance, rate);
                self.worker.set_number(field, n, Some(press));
            }
            Gesture::Scrub {
                field,
                initial,
                start,
                click,
            } => {
                let way = pointer.x - *start;
                if way.abs() < px(3.) && (click.is_some() || self.controls.entry.is_some()) {
                    return;
                }
                *click = None;
                self.controls.entry = None;
                let distance = drag.travel.distance(way);
                if field.profile.is_some() {
                    self.worker.edit_number(
                        field,
                        json!({"kind":"scrub","initial":initial,"pixels":distance,"fine":fine}),
                    );
                } else {
                    let n = field.scrub_value(*initial, distance, fine);
                    self.worker.set_number(field, n, Some(press));
                }
            }
        }
    }

    pub fn commit_entry(&mut self) {
        let Some(entry) = self.controls.entry.take() else {
            return;
        };
        let target = entry.target.target().clone();
        self.begin_step();
        let result = entry.commit(&mut self.worker);
        self.begin_step();
        match result {
            Some(Ok(())) => {
                self.controls.dark.remove(&target);
            }
            Some(Err(error)) => {
                self.files.refuse(error);
                self.refuse(error);
            }
            None => {}
        }
    }

    pub fn edit_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(entry) = &mut self.controls.entry else {
            return false;
        };
        self.controls.typed = Some(std::time::Instant::now());
        let stroke = &event.keystroke;
        let command = stroke.modifiers.control || stroke.modifiers.platform;
        let key = stroke.key.as_str();
        if let Some(way) = Way::of(stroke) {
            if entry.travel(way) {
                return true;
            }
            self.controls.entry = None;
            return false;
        }
        let extend = stroke.modifiers.shift;
        let word = stroke.modifiers.alt || stroke.modifiers.control;
        let buffer = &mut entry.buffer;
        let selected = !buffer.selection.empty();
        match Transfer::of(stroke).filter(|_| selected || key != "delete") {
            None => {}
            Some(Transfer::Paste) => {
                if let Some(text) = cx.read_from_clipboard().and_then(|s| s.text())
                    && let Err(error) = entry.paste(&text)
                {
                    self.refuse(error);
                }
                return true;
            }
            Some(Transfer::Cut) if !selected => return true,
            Some(transfer) => {
                let text = if selected {
                    buffer.selected()
                } else {
                    buffer.text.to_string()
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                if transfer == Transfer::Cut {
                    buffer.delete(false, false);
                }
                return true;
            }
        }
        match key {
            "enter" | "return" => self.commit_entry(),
            "escape" => self.controls.entry = None,
            "home" => buffer.move_to(0, extend),
            "end" => buffer.move_to(buffer.text.len(), extend),
            "left" | "right" if stroke.modifiers.platform => {
                buffer.move_to(if key == "left" { 0 } else { buffer.text.len() }, extend);
            }
            "left" | "right" => buffer.horizontal(key == "right", extend, word),
            "backspace" | "delete" => buffer.delete(key == "delete", word),
            "a" if command => buffer.select(0..buffer.text.len()),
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
        if let Err(error) = entry.insert(text, put) {
            self.refuse(error);
        }
        cx.notify();
    }

    fn caret(&mut self, _: Range<usize>) -> Option<Bounds<Pixels>> {
        self.controls.entry.as_ref()?.caret.get()
    }

    fn index(&mut self, _: Pos) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::display::Widget;

    fn write(entry: &mut Entry, text: &str) -> Result<(), &'static str> {
        entry.insert(text, |page, text| page.write(None, text))
    }

    #[test]
    fn nullable_rows_distinguish_an_empty_contact_from_text() {
        let item = |text, nullable| parse_item(text, &json!("old"), nullable).unwrap();
        assert!(item("null", true).is_null());
        assert_eq!(item(r#""null""#, true), "null");
        assert_eq!(item("null", false), "null");
        for text in ["1,5", ".5", ""] {
            assert_eq!(item(text, false), text);
        }
    }

    #[test]
    fn every_number_field_reads_a_number_as_people_type_it() {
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
            assert_eq!(parse_number(text), Some(n), "{text}");
            assert_eq!(parse_item(text, &json!(0), false), Ok(json!(n)), "{text}");
        }
        for text in [
            "1,000", "-12,345", "1,2,3", "1.234,5", "1,", ",", "", "4e", "inf", "nan", "1e999",
        ] {
            assert_eq!(parse_number(text), None, "{text}");
        }
        assert_eq!(decimal_point("1,5 s"), "1.5 s");
        assert_eq!(parse_item("7", &json!(0), false), Ok(json!(7)));
        assert_eq!(parse_item(" ", &json!(0), false), Err(NO_NUMBER));
        assert_eq!(parse_item("red", &json!(0), false), Ok(json!("red")));
    }

    #[test]
    fn a_copied_line_fits_into_a_field() {
        let field = |target| Entry::new(target, None, "Old".into());
        let name = Input::Name(Target::new("group-1", ""));
        let weight = Input::Weight(Target::new("mix-1", "weights"), "in0".into());
        for (target, copied, text) in [
            (&name, "Größe (m²)\r\n", "Größe (m²)"),
            (&name, "\nTwo\r\nlines\tand a tab", "Two lines and a tab"),
            (&weight, "12.5\n", "12.5"),
        ] {
            let mut entry = field(target.clone());
            entry.paste(copied).unwrap();
            assert_eq!(entry.buffer.text, text);
        }
        let mut entry = field(name);
        entry.paste(&"a".repeat(LONGEST_NAME)).unwrap();
        assert_eq!(write(&mut entry, "b"), Err(NO_ROOM));
        assert_eq!(entry.buffer.text.len(), LONGEST_NAME);
    }

    #[test]
    fn a_trembling_press_leaves_the_whole_value_selected() {
        let weight = Input::Weight(Target::new("mix-1", "weights"), "in0".into());
        let mut entry = Entry::new(weight, None, "12.5".into());
        entry.press = Some(px(10.));
        let place = |x: Pixels| Some((f32::from(x) / 10.) as usize);
        for x in [11., 8., 12.] {
            entry.select_to(px(x), place);
            assert!(entry.selected());
        }
        entry.select_to(px(30.), place);
        assert_eq!(entry.buffer.selected(), "2.");
        entry.select_to(px(11.), place);
        assert!(entry.buffer.selection.empty());
    }

    #[test]
    fn typing_has_a_history_of_its_own() {
        let name = Input::Name(Target::new("group-1", ""));
        let mut entry = Entry::new(name, None, "Group".into());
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
        let mut entry = Entry::new(target, None, "Ice e\u{301} sea".into());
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
    fn line_breaks_in_imported_fields_are_only_hidden_while_drawing() {
        let original = "雪\r\nFog\nroom 🚲";
        let name = Input::Name(Target::new("group-1", ""));
        let mut entry = Entry::new(name, None, original.into());
        let line = single_line(original);
        assert_eq!(line, "雪  Fog room 🚲");
        assert_eq!(entry.buffer.selected(), original);
        assert!(!entry.buffer.dirty());
        let start = original.find("room").unwrap();
        entry.buffer.select(start..start + 4);
        assert_eq!(&line[entry.buffer.selection.range()], "room");
        entry.paste("bank").unwrap();
        assert_eq!(entry.buffer.text, "雪\r\nFog\nbank 🚲");
        assert!(entry.travel(Way::Undo));
        assert!(!entry.buffer.dirty());
    }

    #[test]
    fn an_oversized_paste_does_not_turn_into_a_different_number() {
        let target = Input::Weight(Target::new("mix-1", "weights"), "in0".into());
        let mut entry = Entry::new(target, None, "2.5".into());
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

    #[test]
    fn an_item_can_lie_in_a_list_of_lists() {
        let place = |index: Value| {
            let widget = json!({"type":"item","binding":"points","index":index});
            let Ok(Widget::Item { index, .. }) = serde_json::from_value(widget) else {
                panic!("expected an item");
            };
            index
        };
        let mut points = json!([[1, 2], [3, 4]]);
        let item = points.pointer_mut(&place(json!([1, 0]))).unwrap();
        *item = parse_item("7.5", item, false).unwrap();
        *points.pointer_mut(&place(json!(0))).unwrap() = json!([9, 9]);
        assert_eq!(points, json!([[9, 9], [7.5, 4]]));
        assert!(points.pointer(&place(json!([5, 0]))).is_none());
    }

    #[test]
    fn a_flick_latches_once_per_direction_at_every_zoom() {
        for scale in [0.25, 1., 4.] {
            let height = px(60. * scale);
            let mut lever = Flick {
                start: px(50.),
                ..Default::default()
            };
            assert_eq!(lever.move_to(px(51.), height), None);
            assert_eq!(lever.move_to(px(50. - 20. * scale), height), Some(true));
            assert_eq!(lever.move_to(px(50. - 22. * scale), height), None);
            assert_eq!(lever.move_to(px(50.), height), None);
            assert_eq!(lever.latched, Some(true));
            assert_eq!(lever.move_to(px(50. + 20. * scale), height), Some(false));
        }
    }

    #[test]
    fn a_held_part_ignores_a_trembling_press_and_then_follows_every_pixel() {
        let (mut grip, part) = (Grip::default(), size(px(64.), px(128.)));
        let mut to = |x, y| grip.travel(point(px(x), px(y)), part);
        for (x, y) in [(70., 30.), (72., 31.), (70., 27.5)] {
            assert_eq!(to(x, y), (0., 0.));
        }
        assert_eq!(to(86., -2.), (0.25, -0.25));
        assert_eq!(to(71., 30.), (1. / 64., 0.));
        assert_eq!(to(70., 30.), (0., 0.));
    }

    #[test]
    fn variadic_weight_edits_use_stable_keys_and_preserve_null_sources() {
        let inputs = ["in0", "in2", "in5"].map(str::to_owned);
        let active = HashSet::from(["in0".into(), "in2".into()]);
        let values = json!({"in0":1, "in2":3, "in5":7});
        let weights = Weights::variadic(&values, &inputs, &active);
        assert_eq!(weights.share(1), Some(0.75));
        assert_eq!(weights.share(2), None);
        assert_eq!(
            weights.setting(0, 0.5),
            json!({"in0":2., "in2":2., "in5":7.})
        );
    }

    #[test]
    fn dragging_a_weight_preserves_ratios_and_dormant_channels() {
        let inputs = ["a", "b", "c", "d"].map(str::to_owned);
        let active = ["a", "c", "d"].map(str::to_owned).into_iter().collect();
        let weights = Weights::new(&json!([1, 9, 3, 4, 5]), &inputs, &active);
        assert_eq!(weights.share(1), None);
        assert_eq!(weights.share(3), Some(0.5));
        assert_eq!(weights.adjusted(3, 1.), vec![0., 9., 0., 8., 5.]);
        assert_eq!(weights.adjusted(3, 0.75), vec![0.5, 9., 1.5, 6., 5.]);
        let solo = Weights::new(&json!([0, 9, 0, 8]), &inputs, &active);
        assert_eq!(solo.adjusted(3, 0.5), vec![2., 9., 2., 4.]);
        let silent = Weights::new(&json!([0, 9, 0, 0]), &inputs, &active);
        assert_eq!(silent.share(0), Some(1. / 3.));
        let single = Weights::new(&json!([]), &inputs, &HashSet::from(["c".into()]));
        assert!(!single.editable());
        assert_eq!(single.share(2), Some(1.));
    }

    #[test]
    fn wheel_matches_the_color_and_marker() {
        for (x, y, expected) in [
            (1., 0., 0xff0000),
            (0., 0., 0xffffff),
            (-1., 0., 0x00ffff),
            (-0.5, -3_f64.sqrt() / 2., 0x00ff00),
            (-0.5, 3_f64.sqrt() / 2., 0x0000ff),
            (1.5, 0., 0xff0000),
        ] {
            assert_eq!(packed(Hsv::at(x, y, 1.).rgb()), expected);
        }
        for color in [0xff5940, 0x3399ff, 0xff00aa, 0x808080, 0x000000, 0x049222] {
            let (rgb, _) = parse_hex(&format!("#{color:06x}")).unwrap();
            let hsv = Hsv::from_rgb(rgb);
            let (x, y) = hsv.marker();
            assert_eq!(packed(Hsv::at(x.into(), y.into(), hsv.value).rgb()), color);
        }
        assert_eq!(packed(parse_hex("aBc").unwrap().0), 0xaabbcc);
        for bad in ["blue", "##abc", "12345", "#12g"] {
            assert!(parse_hex(bad).is_none());
        }
    }

    #[test]
    fn hex_edits_set_alpha_only_when_supplied_and_supported() {
        let bindings = AlphaBindings {
            enabled: "alpha".into(),
            opacity: "opacity".into(),
        };
        let edit = |s| hex_edit("color", Some(&bindings), s).unwrap();
        let rgb = edit("#FF0088");
        assert_eq!(rgb.len(), 1);
        assert_eq!(rgb, edit("f08"));
        let rgba = edit("F089");
        assert_eq!(rgba, edit("#ff008899"));
        assert_eq!(rgba["color"], rgb["color"]);
        assert_eq!(rgba["alpha"], true);
        assert_eq!(rgba["opacity"], 0.6);
        assert_eq!(edit("#FFF0")["opacity"], 0.);
        assert_eq!(edit("000000ff")["opacity"], 1.);
        assert!(hex_edit("color", None, "#abcd").is_none());
        assert!(hex_edit("color", None, "#01234567").is_none());
        assert_eq!(hex_color(0x0280ff, None), "#0280FF");
        assert_eq!(hex_color(0x0280ff, Some(0.5)), "#0280FF80");
        for byte in 0..=255 {
            let text = format!("#ABCDEF{byte:02X}");
            let (rgb, alpha) = parse_hex(&text).unwrap();
            assert_eq!(hex_color(packed(rgb), alpha), text);
        }
    }

    #[test]
    fn angle_edits_wrap_and_preserve_unit_vectors() {
        let field = Field::new(
            "node",
            &Control {
                binding: "direction".into(),
                ..Default::default()
            },
            false,
            FieldPart::Angle,
        );
        let mut config = Values::new();
        for (input, degrees, [x, y]) in [
            (360., 0., [1., 0.]),
            (450., 90., [0., 1.]),
            (180., 180., [-1., 0.]),
            (-90., 270., [0., -1.]),
            (22.5, 22.5, [0.9238795325112867, 0.3826834323650898]),
        ] {
            let vector = field.checked(input);
            assert!((vector[0].as_f64().unwrap() - x).abs() < 1e-12);
            assert!((vector[1].as_f64().unwrap() - y).abs() < 1e-12);
            config.insert("direction".into(), vector);
            assert!((field.value(&config).unwrap() - degrees).abs() < 1e-12);
        }
        config.insert("direction".into(), json!([0, 0]));
        assert_eq!(field.value(&config), None);
    }

    #[test]
    fn horizontal_scrubbing_scales_with_the_starting_value() {
        let mut field = Field::new("n", &Control::default(), false, FieldPart::Scalar);
        for (start, delta) in [
            (0., 0.5),
            (10., 1.),
            (100., 10.),
            (980., 100.),
            (1000., 100.),
            (-1000., 100.),
            (42000., 4000.),
        ] {
            assert_eq!(field.scrub_value(start, 20., false), start + delta);
            assert_eq!(field.scrub_value(start, -20., false), start - delta);
            assert_eq!(field.scrub_value(start, 0., false), start);
            assert_eq!(field.scrub_value(start, 20., true), start + delta / 10.);
        }
        assert_eq!(field.scrub_value(1000., 20.0003, false), 1100.);
        assert!(field.scrub_value(1e250, 20., false).is_finite());
        field.min = Some(0.001);
        assert_eq!(
            field.checked(field.scrub_value(1000., -250., false)),
            json!(0.001)
        );
        assert_eq!(field.step(), 0.1);
        field.increment = Some(2.);
        assert_eq!(field.scrub_value(1000., 20., false), 1010.);
        field.increment = None;
        field.min = Some(0.);
        field.max = Some(2000.);
        assert_eq!(field.scrub_value(1500., 20., false), 1600.);
        field.max = None;
        field.integer = true;
        assert_eq!(field.scrub_value(8., 8., false), 9.);
        assert_eq!(field.scrub_value(1000., 20., false), 1100.);
        field.part = FieldPart::Angle;
        field.integer = false;
        assert_eq!(field.scrub_value(300., 20., false), 305.);
    }

    #[test]
    fn calibrated_scrubs_drop_pointer_noise_and_keep_fractions() {
        for (initial, pixels, rate, expected) in [
            (3., 40.0006, 0.025, 4.),
            (3., -40.0006, 0.025, 2.),
            (3., 40.0006, 0.0025, 3.1),
            (0., 30.0001, 1.25, 37.5),
            (0.7, 4., 0.025, 0.8),
            (3., 40.5, 0.025, 4.0125),
            (3., 0.25, 0.025, 3.0063),
            (1. / 3., 40.0006, 0.025, 1. / 3. + 1.),
            (1. / 3., 0.0006, 0.025, 1. / 3.),
        ] {
            assert_eq!(calibrated_scrub(initial, pixels, rate), expected);
        }
        assert_eq!(calibrated_scrub(0., 2., 1e-320), 2e-320);
        assert_eq!(calibrated_scrub(0., 2., 1e300), 2e300);
    }

    #[test]
    fn whole_number_signals_round_without_clamping_large_magnitudes() {
        let field = Field::new(
            "n",
            &Control {
                binding: "modulus".into(),
                min: Some(1.),
                precise: true,
                ..Default::default()
            },
            true,
            FieldPart::Scalar,
        );
        assert_eq!(field.checked(182.25), json!(182.));
        assert_eq!(field.checked(2.75), json!(3.));
        assert_eq!(field.checked(0.), json!(1.));
        assert_eq!(field.checked(2e200), json!(2e200));
    }

    #[test]
    fn numeric_inputs_round_integers_and_enforce_limits() {
        let channels = Field::new(
            "node",
            &Control {
                binding: "channels".into(),
                min: Some(1.),
                max: Some(32.),
                ..Default::default()
            },
            true,
            FieldPart::Scalar,
        );
        assert_eq!(channels.checked(5.7), 6);
        assert_eq!(channels.checked(-1.), 1);
        assert_eq!(channels.checked(55.), 32);
        let component = Field::new(
            "node",
            &Control {
                binding: "v".into(),
                min: Some(-1.),
                max: Some(1.),
                ..Default::default()
            },
            false,
            FieldPart::Component(0),
        );
        assert_eq!(component.checked(-0.33), -0.33);
        assert_eq!(component.checked(4.), 1.);
    }
}
