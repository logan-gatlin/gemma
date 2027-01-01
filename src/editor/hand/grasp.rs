use super::{
    super::{BAR, Editor, Pos, placement, pos},
    names::{Side, alike, parts, shown},
    step::{Fact, Spot, told, whole},
};
use crate::editor::{
    controls::Field,
    display::{Display, Language},
    surface::{Area, Drag, Press, Primitive, Resize},
};
use gemma::Aimed;
use gpui::{Bounds, MouseButton, Pixels, Window, px};
use serde_json::{Value, json};
use std::sync::mpsc::Receiver;

const BEYOND: f32 = 36.;
const FINE: usize = 9;

#[derive(Clone, Debug, PartialEq)]
pub enum Grasp {
    Field {
        key: String,
        path: String,
        numeric: bool,
        rules: Value,
    },
    Page(String, Language),
    Choice(String, Value),
    File {
        key: String,
        folder: bool,
        endings: Vec<String>,
    },
    Open(String),
    Button {
        place: String,
        label: String,
        right: bool,
        resize: Option<Resize>,
        sets: Vec<String>,
    },
    Knob {
        place: String,
        button: Option<String>,
        sets: Vec<String>,
    },
    Slide {
        key: String,
        path: String,
        rules: Value,
    },
    Scrub {
        key: String,
        rules: Value,
    },
    Turn {
        key: String,
        action: String,
        data: Value,
    },
}

#[derive(Clone)]
pub struct Handle {
    pub grasp: Grasp,
    pub bounds: Bounds<Pixels>,
    pub area: Option<Area>,
}

pub struct Hold {
    pub grasp: Grasp,
    pub size: f32,
    pub exact: bool,
    pub press: Pos,
    pub way: Pos,
    pub fine: Pos,
}

pub struct Aim {
    handles: Vec<(Handle, Bounds<Pixels>)>,
    scale: f32,
    pub answer: Receiver<Result<Aimed, String>>,
}

impl Handle {
    fn part(&self, scale: f32) -> Bounds<Pixels> {
        match &self.area {
            Some(area) => {
                let [x, y] = area.at().map(|n| n * scale);
                let [wide, tall] = area.size.map(|n| px(n * scale));
                Bounds::new(self.bounds.origin - pos(x, y), gpui::size(wide, tall))
            }
            None => self.bounds,
        }
    }

    pub(super) fn holds(&self, at: Pos, scale: f32) -> bool {
        let there = self.bounds.contains(&at);
        there
            && self.area.as_ref().is_none_or(|area| {
                let at = (at - self.part(scale).origin) / scale;
                !area.is_shape() || area.distance(at.x.into(), at.y.into()) <= 0.
            })
    }

    pub(super) fn spots(&self) -> Vec<Pos> {
        let share = |at: usize| (at as f32 + 0.5) / FINE as f32;
        let across = (0..FINE).flat_map(|x| (0..FINE).map(move |y| (share(x), share(y))));
        let mut shares: Vec<_> = across.collect();
        let far = |(x, y): &(f32, f32)| (x - 0.5).hypot(y - 0.5);
        shares.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let room = self.bounds;
        let on = |(x, y)| room.origin + gpui::point(room.size.width * x, room.size.height * y);
        shares.into_iter().map(on).collect()
    }
}

impl Aim {
    pub fn hold(&self, pull: &gemma::Pull, exact: bool) -> Option<Hold> {
        let (handle, part) = self.handles.get(pull.at)?;
        let way = |[x, y]: [f64; 2]| pos(x as f32 * self.scale, y as f32 * self.scale);
        let size = handle.bounds.size;
        Some(Hold {
            grasp: handle.grasp.clone(),
            exact,
            size: size.width.min(size.height).into(),
            press: part.origin + way(pull.press),
            way: way(pull.way),
            fine: way(pull.fine),
        })
    }
}

pub fn pushed(card: &str, button: &str) -> String {
    match button {
        "" => card.to_owned(),
        button => format!("{card} {button}"),
    }
}

pub fn texts(part: &Primitive) -> impl Iterator<Item = String> + '_ {
    let drawn = part.canvas.iter().flat_map(|canvas| canvas.texts());
    part.text.iter().cloned().chain(drawn)
}

fn exact_numbers(value: &Value) -> Result<(), String> {
    match value {
        Value::Array(items) => items.iter().try_for_each(exact_numbers),
        Value::Object(items) => items.values().try_for_each(exact_numbers),
        Value::Number(n) => {
            if let Some(integer) = n
                .as_i64()
                .map(i128::from)
                .or_else(|| n.as_u64().map(i128::from))
                && let Some(real) = n.as_f64()
                && integer != real as i128
            {
                return Err(format!("{integer} would be rounded to {}.", real as i128));
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|own| same(v, own)))
        }
        _ => a == b,
    }
}

fn level(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| level(a, b))
        }
        (Value::Object(a), Value::Object(b)) => a
            .iter()
            .all(|(key, part)| b.get(key).is_none_or(|own| level(part, own))),
        _ => true,
    }
}

pub(super) fn rgba(to: &Value) -> Option<Value> {
    if let Some(values) = to.as_array() {
        return (values.len() == 4
            && values
                .iter()
                .all(|p| p.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n))))
        .then(|| to.clone());
    }
    let text = to.as_str()?.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    let width = match digits.len() {
        3 | 4 => 1,
        6 | 8 => 2,
        _ => return None,
    };
    let mut channels = vec![];
    for bytes in digits.as_bytes().chunks(width) {
        let part = u8::from_str_radix(std::str::from_utf8(bytes).ok()?, 16).ok()?;
        channels.push(part as f64 / if width == 1 { 15. } else { 255. });
    }
    if channels.len() == 3 {
        channels.push(1.);
    }
    Some(json!(channels))
}

fn label(part: &Primitive, sets: &[String], area: Option<&Area>) -> String {
    let mut words = vec![];
    part.visit(&mut |part| words.extend(texts(part)));
    let text = words.join(" ");
    if !text.trim().is_empty() {
        return text.trim().into();
    }
    if let Some(name) = part.anchors.iter().find_map(|anchor| anchor.label.as_ref()) {
        return name.clone();
    }
    let key = part
        .anchors
        .iter()
        .find_map(|anchor| anchor.input.as_ref().or(anchor.output.as_ref()))
        .or_else(|| part.port.as_ref().map(|port| &port.name))
        .or_else(|| sets.first());
    if let Some(key) = key {
        return super::names::spelled(key);
    }
    let Some(area) = area else {
        return "Button".into();
    };
    let [x, y] = area.at();
    let [wide, tall] = area.size;
    let (x, y) = (x / wide, y / tall);
    match (x, y) {
        (x, _) if x < 0.33 => "Left button",
        (x, _) if x > 0.66 => "Right button",
        (_, y) if y < 0.33 => "Top button",
        (_, y) if y > 0.66 => "Bottom button",
        _ => "Middle button",
    }
    .into()
}

fn place(name: &str) -> String {
    let own = name.strip_prefix("$gemma.hand ");
    let own = own.and_then(|own| own.rsplit_once(' '));
    own.map_or(name, |(place, _)| place).to_owned()
}

impl Grasp {
    pub fn mouse(&self) -> MouseButton {
        if matches!(self, Self::Button { right: true, .. }) {
            MouseButton::Right
        } else {
            MouseButton::Left
        }
    }

    pub fn hand<'a>(&self, part: &'a Primitive) -> Option<(&'a str, Option<&'a Area>)> {
        match self {
            Self::Button { right, .. } => {
                let press = if *right {
                    &part.right_press
                } else {
                    &part.press
                };
                match press {
                    Some(Press::Hand { name, area, .. }) => Some((name, area.as_ref())),
                    _ => None,
                }
            }
            Self::Knob { .. } => match &part.drag {
                Some(Drag::Hand { name, area, .. }) => Some((name, area.as_ref())),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn on(display: &Display) -> Vec<Self> {
        let mut grasps = vec![];
        display.visit(&mut |part| grasps.extend(Self::of(part)));
        grasps
    }

    pub fn sets(&self, key: &str) -> bool {
        match self {
            Self::Field { key: own, .. }
            | Self::Page(own, _)
            | Self::Choice(own, _)
            | Self::File { key: own, .. }
            | Self::Open(own)
            | Self::Slide { key: own, .. }
            | Self::Scrub { key: own, .. }
            | Self::Turn { key: own, .. } => own == key,
            Self::Knob { sets, .. } => sets.iter().any(|own| own == key),
            Self::Button { .. } => false,
        }
    }

    pub fn turns(&self, key: &str) -> bool {
        match self {
            Self::Button { sets, .. } => sets.iter().any(|own| own == key),
            Self::Field { .. }
            | Self::Page(..)
            | Self::Choice(..)
            | Self::File { .. }
            | Self::Open(_) => false,
            _ => self.sets(key),
        }
    }

    pub(super) fn types(&self) -> bool {
        matches!(self, Self::Field { .. } | Self::Page(..))
    }

    pub(super) fn keys(&self) -> Vec<String> {
        match self {
            Self::Field { key, .. }
            | Self::Page(key, _)
            | Self::Choice(key, _)
            | Self::File { key, .. }
            | Self::Open(key)
            | Self::Slide { key, .. }
            | Self::Scrub { key, .. }
            | Self::Turn { key, .. } => vec![key.clone()],
            Self::Knob { sets, .. } => sets.clone(),
            Self::Button { label, sets, .. } => {
                let label = std::iter::once(label.clone()).filter(|label| !label.is_empty());
                label.chain(sets.iter().cloned()).collect()
            }
        }
    }

    pub fn drags(&self) -> bool {
        match self {
            Self::Field { rules, .. } => Field::draggable(rules),
            Self::Knob { .. } | Self::Slide { .. } | Self::Scrub { .. } | Self::Turn { .. } => true,
            _ => false,
        }
    }

    pub fn drags_part(&self, what: &Spot) -> bool {
        self.drags() && (what.part.is_none() || self.sets(what.key()))
    }

    pub fn choice(&self) -> Option<&Value> {
        match self {
            Self::Choice(_, value) => Some(value),
            _ => None,
        }
    }

    fn rules(&self) -> Option<&Value> {
        match self {
            Self::Slide { path, rules, .. } | Self::Field { path, rules, .. }
                if path.is_empty() =>
            {
                Some(rules)
            }
            Self::Scrub { rules, .. } => Some(rules),
            _ => None,
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Self::File { folder: true, .. } => "folder",
            Self::File { .. } => "file",
            Self::Open(_) => "picker",
            Self::Page(_, language) => language.name(),
            Self::Scrub { .. } => "knob",
            Self::Slide { .. } => "slider",
            Self::Turn { .. } | Self::Knob { .. } => "drag",
            _ => "",
        }
    }

    fn prefix(&self) -> Option<&str> {
        let prefix = self.rules()?["address"].as_str()?;
        prefix.ends_with(':').then_some(prefix)
    }

    pub fn typed(&self, to: &Value) -> String {
        if matches!(self, Self::Field { rules, .. } if rules["json"] == true) {
            return to.to_string();
        }
        let profile = match self {
            Self::Field { rules, .. } => rules["profile"].as_str().unwrap_or_default(),
            _ => "",
        };
        match (to, profile, to.as_f64()) {
            (Value::String(text), ..) => self
                .prefix()
                .and_then(|prefix| text.strip_prefix(prefix))
                .map_or_else(
                    || text.clone(),
                    |name| gemma::address::unescape(name).into_owned(),
                ),
            (Value::Null, ..) => String::new(),
            (Value::Array(parts), ..) if parts.len() == 4 => {
                let n = if parts[3].as_f64() == Some(1.) { 3 } else { 4 };
                let digits = parts[..n]
                    .iter()
                    .map(|p| {
                        format!(
                            "{:02X}",
                            (p.as_f64().unwrap_or_default() * 255.).round() as u8
                        )
                    })
                    .collect::<String>();
                format!("#{digits}")
            }
            (_, "percentage", Some(n)) => {
                let scaled = n * 100.;
                if scaled.is_finite() && format!("{scaled}e-2").parse() == Ok(n) {
                    scaled.to_string()
                } else {
                    format!("{n}e2")
                }
            }
            (_, "duration", Some(_)) => format!("{}s", whole(to)),
            _ => whole(to),
        }
    }

    pub fn of(part: &Primitive) -> impl Iterator<Item = Self> {
        let page = part
            .words
            .as_ref()
            .map(|words| Self::Page(words.binding.clone(), words.language));
        let field = part.edit.as_ref().map(|edit| {
            let rules = edit.rules.as_ref();
            Self::Field {
                key: edit.binding.clone(),
                path: edit.path.clone(),
                numeric: rules.is_some_and(|rules| rules["words"] != true),
                rules: rules.cloned().unwrap_or_default(),
            }
        });
        let button = |place: String, sets: &[String], right| {
            let press = if right {
                &part.right_press
            } else {
                &part.press
            };
            let area = match press {
                Some(Press::Hand { area, .. }) => area.as_ref(),
                _ => None,
            };
            let mut label = label(part, sets, area);
            if right {
                label = format!("Right click {label}").trim().into();
            }
            Self::Button {
                place,
                label,
                right,
                resize: match &part.press {
                    Some(Press::Hand { resize, .. }) if !right => resize.clone(),
                    _ => None,
                },
                sets: sets.to_vec(),
            }
        };
        let press = match &part.press {
            Some(Press::File { binding, filters }) => Some(Self::File {
                key: binding.clone(),
                folder: false,
                endings: filters
                    .iter()
                    .flat_map(|(_, list)| list.iter().cloned())
                    .collect(),
            }),
            Some(Press::Target { binding, endings }) => Some(Self::File {
                key: binding.clone(),
                folder: false,
                endings: endings.clone(),
            }),
            Some(Press::Folder { binding }) => Some(Self::File {
                key: binding.clone(),
                folder: true,
                endings: vec![],
            }),
            Some(Press::Open { name }) => Some(Self::Open(name.clone())),
            Some(Press::Set { binding, value }) => {
                Some(Self::Choice(binding.clone(), value.clone()))
            }
            Some(Press::Hand { name, sets, .. }) if part.edit.is_none() => {
                Some(button(place(name), sets, false))
            }
            Some(Press::Action { name, data, .. }) => {
                Some(button(format!("{name} {data}"), &[], false))
            }
            Some(
                Press::Learn { binding, .. }
                | Press::Device { binding, .. }
                | Press::Window { binding, .. }
                | Press::Channel { binding },
            ) => Some(button(
                binding.clone(),
                std::slice::from_ref(binding),
                false,
            )),
            _ => None,
        };
        let drag = part.drag.as_ref().map(|drag| match drag {
            Drag::Hand { name, sets, area } => Self::Knob {
                place: place(name),
                button: (part.press.is_none()
                    && part.edit.is_none()
                    && part.style.mouse_cursor == Some(gpui::CursorStyle::PointingHand))
                .then(|| label(part, sets, area.as_ref())),
                sets: sets.clone(),
            },
            Drag::Slide {
                binding,
                path,
                rules,
            } => Self::Slide {
                key: binding.clone(),
                path: path.clone(),
                rules: rules.clone(),
            },
            Drag::Scrub { binding, rules } => Self::Scrub {
                key: binding.clone(),
                rules: rules.clone(),
            },
            Drag::Action { name, data, .. } => Self::Turn {
                key: data["binding"].as_str().unwrap_or_default().into(),
                action: name.clone(),
                data: data.clone(),
            },
        });
        let right = match &part.right_press {
            Some(Press::Hand { name, sets, .. }) => Some(button(place(name), sets, true)),
            Some(Press::Action { name, data, .. }) => {
                Some(button(format!("{name} {data}"), &[], true))
            }
            _ => None,
        };
        page.into_iter()
            .chain(field)
            .chain(press)
            .chain(drag)
            .chain(right)
    }
}

fn range(grips: &[&Grasp], limits: Option<&Value>) -> (f64, f64) {
    let bounds = |rules: &Value| {
        (
            rules["min"].as_f64().unwrap_or(f64::NEG_INFINITY),
            rules["max"].as_f64().unwrap_or(f64::INFINITY),
        )
    };
    let hard = bounds(limits.unwrap_or(&Value::Null));
    let mut spans = grips.iter().filter_map(|g| g.rules()).map(bounds);
    let Some(first) = spans.next() else {
        return hard;
    };
    let (lo, hi) = spans.fold(first, |(a, b), (c, d)| (a.min(c), b.max(d)));
    (lo.max(hard.0), hi.min(hard.1))
}

fn check_number(grips: &[&Grasp], rules: Option<&Value>, to: &Value) -> Result<(), String> {
    let Some(n) = to.as_f64() else { return Ok(()) };
    let (lo, hi) = range(grips, rules);
    if !(lo..=hi).contains(&n) {
        return Err(format!(
            "{} is outside the limits{}.",
            told(to),
            limits(grips, rules)
        ));
    }
    Ok(())
}

pub fn limits(grips: &[&Grasp], limits: Option<&Value>) -> String {
    let mut notes = vec![];
    let control = grips.iter().find_map(|grip| grip.rules());
    let rules = |key: &str| {
        control
            .and_then(|v| v.get(key))
            .or_else(|| limits?.get(key))
    };
    let kind = grips
        .iter()
        .map(|g| g.description())
        .find(|name| !name.is_empty());
    notes.extend(kind.map(str::to_owned));
    if rules("color").and_then(Value::as_bool) == Some(true) {
        notes.push("RGBA or hex".into());
    }
    let (lo, hi) = range(grips, limits);
    match (lo.is_finite(), hi.is_finite()) {
        (true, true) => notes.push(format!("{lo}–{hi}")),
        (true, _) => notes.push(format!("min {lo}")),
        (_, true) => notes.push(format!("max {hi}")),
        _ => {}
    }
    if let Some(step) = rules("step") {
        notes.push(format!("step {}", whole(step)));
    }
    let unit = match rules("profile").and_then(Value::as_str) {
        Some("percentage") => Some("%"),
        Some("duration") => Some("s"),
        _ => rules("unit").and_then(Value::as_str),
    };
    if let Some(unit) = unit {
        notes.push(if unit == "%" {
            "1 = 100%".into()
        } else {
            unit.into()
        });
    }
    if let Some(Grasp::File { endings, .. }) =
        grips.iter().find(|g| matches!(g, Grasp::File { .. }))
        && let Some(list) = gemma::words::list(endings.iter().cloned(), 6)
    {
        notes.push(list);
    }
    if notes.is_empty() {
        String::new()
    } else {
        format!(" ({})", notes.join(", "))
    }
}

impl Editor {
    pub(super) fn grasps(&self, card: &str) -> Option<Vec<Grasp>> {
        let display = self.worker.previews.displays.get(card)?;
        Some(Grasp::on(display))
    }

    pub(super) fn aim_hand(
        &self,
        card: &str,
        key: &str,
        to: &Value,
        window: &Window,
    ) -> Option<Aim> {
        let display = self.worker.previews.displays.get(card)?;
        let mut there: Vec<(Grasp, Option<String>)> = vec![];
        let popup = display
            .popup
            .as_ref()
            .and_then(|popup| popup.surface.as_ref());
        let mut add = |part: &Primitive| {
            there.extend(Grasp::of(part).map(|grasp| {
                let name = grasp.hand(part).map(|(name, _)| name.to_owned());
                (grasp, name)
            }));
        };
        match popup {
            Some(popup) => popup.root.visit(&mut add),
            None => display.visit(&mut add),
        }
        let name = |grasp: &Grasp| there.iter().find(|(own, _)| own == grasp);
        let mut seats = self.aimed.handles(card);
        seats.retain(|seat| name(&seat.grasp).is_some());
        let scale = if popup.is_some() {
            1.
        } else {
            self.camera.scale() * self.card_scale(card)
        };
        let mut view = placement::window(self.canvas_size(window));
        let under = (px(BAR) - view.top()).max(px(0.));
        view.origin.y += under;
        view.size.height -= under;
        let within = |inner: &Handle, outer: &Handle| {
            inner.bounds != outer.bounds && inner.bounds.intersect(&outer.bounds) == inner.bounds
        };
        let (mut handles, mut told) = (vec![], vec![]);
        for (at, seat) in seats.iter().enumerate().rev() {
            if !seat.grasp.turns(key) {
                continue;
            }
            let part = seat.part(scale);
            let unit = |at: Pos| {
                let at = (at - part.origin) / scale;
                [f64::from(f32::from(at.x)), f64::from(f32::from(at.y))]
            };
            let free = |spot: &Pos| {
                let under = || self.target_at(*spot, Some(seat.grasp.mouse()));
                view.contains(spot)
                    && seat.holds(*spot, scale)
                    && !seats.iter().enumerate().any(|(i, other)| {
                        other.grasp.mouse() == seat.grasp.mouse()
                            && other.holds(*spot, scale)
                            && match (within(seat, other), within(other, seat)) {
                                (true, _) => false,
                                (_, true) => true,
                                _ => i > at,
                            }
                    })
                    && (popup.is_some()
                        || under().is_some_and(|(id, socket)| id == card && socket.is_none()))
            };
            let small = seat.bounds.size.width.max(seat.bounds.size.height) < px(40.) * scale;
            let count = if small { 5 } else { FINE * FINE };
            let spots: Vec<_> = seat
                .spots()
                .into_iter()
                .filter(free)
                .take(count)
                .map(unit)
                .collect();
            if spots.is_empty() {
                continue;
            }
            let around = match seat.grasp {
                Grasp::Scrub { .. } => view,
                Grasp::Slide { .. } => {
                    let mut room = part.dilate(px(BEYOND)).intersect(&view);
                    (room.origin.x, room.size.width) = (view.origin.x, view.size.width);
                    room
                }
                _ => part.dilate(px(BEYOND)).intersect(&view),
            };
            let size = part.size / scale;
            let mut handle = json!({
                "spots": spots,
                "drags": seat.grasp.drags(),
                "low": unit(around.origin),
                "high": unit(around.bottom_right()),
                "size": [f32::from(size.width), f32::from(size.height)],
            });
            match &seat.grasp {
                Grasp::Slide { path, rules, .. } => {
                    (handle["path"], handle["rules"]) = (path.as_str().into(), rules.clone());
                }
                Grasp::Scrub { rules, .. } => {
                    (handle["scrubs"], handle["rules"]) = (true.into(), rules.clone());
                }
                Grasp::Turn { action, data, .. } => {
                    (handle["action"], handle["data"]) = (action.as_str().into(), data.clone());
                }
                grasp => handle["name"] = name(grasp)?.1.as_deref()?.into(),
            }
            handles.push((seat.clone(), part));
            told.push(handle);
        }
        if handles.is_empty() {
            return None;
        }
        let hand = told.iter().find_map(|handle| handle["name"].as_str());
        let hand = hand.map(str::to_owned);
        let aim = json!({"to": to, "handles": told, "zoom": scale, "beyond": BEYOND / scale});
        let (card, key) = (card.to_owned(), key.to_owned());
        let answer = self.worker.ask(move |live| {
            let aimed = live.aim(&card, &key, &aim, hand.as_deref());
            aimed.map_err(|error| error.to_string())
        });
        Some(Aim {
            handles,
            scale,
            answer,
        })
    }

    pub(super) fn grows(&self, card: &str, key: &str, to: &Value) -> bool {
        self.value_of(card, key)
            .is_some_and(|held| !level(held, to))
            && self
                .grasps(card)
                .is_some_and(|grasps| grasps.iter().any(|grasp| grasp.turns(key)))
    }

    pub(super) fn cell(&self, card: &str, key: &str, to: &Value) -> Option<(Grasp, Value)> {
        let held = self.value_of(card, key)?;
        let grasps = self.grasps(card)?;
        let buttons = grasps.iter().rev().filter_map(|grasp| {
            let Grasp::Button {
                resize: Some(resize),
                ..
            } = grasp
            else {
                return None;
            };
            if resize.key != key {
                return None;
            }
            let before = held.pointer(&resize.path)?.as_array()?;
            let after = to.pointer(&resize.path)?.as_array()?;
            let priority = match resize.remove {
                None if before.len() < after.len() => 1,
                Some(i) if before.len() > after.len() => {
                    let row = before.get(i)?;
                    if let Some(id) = row.get("id")
                        && after.iter().any(|item| item.get("id") == Some(id))
                    {
                        return None;
                    }
                    if after.contains(row) { 2 } else { 0 }
                }
                _ => return None,
            };
            Some((priority, grasp))
        });
        if let Some((_, button)) = buttons.min_by_key(|(priority, _)| *priority) {
            return Some((button.clone(), Value::Null));
        }
        grasps.into_iter().find_map(|grasp| {
            let Grasp::Field {
                key: own,
                path,
                rules,
                ..
            } = &grasp
            else {
                return None;
            };
            let goal = to.pointer(path)?;
            if own != key
                || path.is_empty()
                || !(goal.is_number() || goal.is_string() || rules["json"] == true)
                || check_number(&[], Some(rules), goal).is_err()
            {
                return None;
            }
            match held.pointer(path) {
                Some(now) if same(now, goal) => None,
                _ => Some((grasp, goal.clone())),
            }
        })
    }

    pub(super) fn value_of<'a>(&'a self, card: &str, key: &str) -> Option<&'a Value> {
        let spec = self.worker.snapshot.interfaces.get(card)?;
        let display = self.worker.previews.displays.get(card);
        let limits = display.and_then(|display| display.limits.as_ref()?.get(key));
        limits
            .and_then(|data| data.get("current"))
            .or_else(|| display.and_then(|display| display.driven.get(key)))
            .or_else(|| spec.written(key))
            .or_else(|| spec.locals.get(key))
            .or_else(|| {
                spec.signature
                    .fields
                    .contains_key(key)
                    .then_some(&Value::Null)
            })
    }

    pub(super) fn fed_by(&self, card: &str, key: &str, port: &str) -> bool {
        let display = self.worker.previews.displays.get(card);
        let channels = display
            .and_then(|d| d.limits.as_ref()?.get(key))
            .and_then(|r| r["channels"].as_array());
        key == port || channels.is_some_and(|list| list.iter().any(|input| input == port))
    }

    fn colored(&self, card: &str, key: &str) -> bool {
        let display = self.worker.previews.displays.get(card);
        let rules = display.and_then(|display| display.limits.as_ref()?.get(key));
        rules.map_or_else(
            || {
                let spec = self.worker.snapshot.interfaces.get(card);
                let shape = spec.and_then(|spec| spec.inputs.get(key));
                shape.is_some_and(gemma::Shape::is_color)
            },
            |rules| rules["color"] == true,
        )
    }

    pub(super) fn goal(&self, card: &str, key: &str, to: &Value) -> Result<Value, String> {
        exact_numbers(to)?;
        let limits = self
            .worker
            .previews
            .displays
            .get(card)
            .and_then(|display| display.limits.as_ref()?.get(key));
        if self
            .worker
            .snapshot
            .graph
            .connections
            .iter()
            .any(|wire| wire.to.node == card && self.fed_by(card, key, &wire.to.port))
        {
            return Err("A cable sets it. Take the cable off first.".into());
        }
        if to.is_null() && limits.is_some_and(|rules| rules["optional"] == true) {
            return Ok(Value::Null);
        }
        if self.colored(card, key) {
            return rgba(to)
                .ok_or_else(|| "Use a hex color or four RGBA numbers from 0 to 1.".into());
        }
        if let Some(rules) = limits {
            let fits = match rules["type"].as_str() {
                Some("number") => to.is_number(),
                Some("boolean") => to.is_boolean(),
                Some("string" | "address") => to.is_string(),
                Some("struct") => to.is_object(),
                Some("array" | "points" | "vector") => to.as_array().is_some_and(|values| {
                    rules["length"]
                        .as_u64()
                        .is_none_or(|n| n == values.len() as u64)
                }),
                _ => true,
            };
            if !fits {
                return Err(format!(
                    "{} does not fit this {} setting.",
                    told(to),
                    rules["type"].as_str().unwrap_or_default()
                ));
            }
        }
        if let Some(name) = to.as_str().filter(|name| !name.is_empty())
            && let Some(grasps) = self.grasps(card)
            && let Some(prefix) = grasps
                .iter()
                .filter(|g| g.sets(key))
                .find_map(Grasp::prefix)
            && !name.starts_with(prefix)
            && !name.contains("://")
        {
            return Ok(gemma::address::of(prefix, name.trim()).into());
        }
        Ok(to.clone())
    }

    pub(super) fn way_to_set(
        &self,
        card: &str,
        key: &str,
        to: &Value,
    ) -> Result<Option<Grasp>, String> {
        let there = self.worker.previews.displays.get(card);
        if there.is_some_and(|display| display.driven.contains_key(key)) {
            return Err("A cable sets it. Take the cable off first.".into());
        }
        let grasps = self.grasps(card).ok_or("The card is not drawn yet.")?;
        let own = || grasps.iter().filter(|grasp| grasp.sets(key));
        let limits = there.and_then(|display| display.limits.as_ref()?.get(key));
        check_number(&own().collect::<Vec<_>>(), limits, to)?;
        if to == "sound:"
            && own().any(|grasp| grasp.prefix() == Some("sound:"))
            && let Some(button) = grasps
                .iter()
                .find(|grasp| matches!(grasp, Grasp::Button { place, .. } if place == key))
        {
            return Ok(Some(button.clone()));
        }
        if to != ""
            && let Some(file) = own().find(|g| matches!(g, Grasp::File { .. }))
        {
            if to
                .as_str()
                .and_then(super::super::workspace::local)
                .is_none()
            {
                return Err("Choose a local file or folder.".into());
            }
            return Ok(Some(file.clone()));
        }
        if let Some(page) = own().find(|g| matches!(g, Grasp::Page(..))) {
            return to
                .is_string()
                .then(|| Some(page.clone()))
                .ok_or_else(|| "The page takes text.".into());
        }
        let choices = || own().filter_map(Grasp::choice);
        if let Some(choice) = choices().find(|choice| same(choice, to)) {
            return Ok(Some(Grasp::Choice(key.into(), choice.clone())));
        }
        let cells = |grasp: &&Grasp| matches!(grasp, Grasp::Field { path, .. } if !path.is_empty());
        let plain = |grasp: &&Grasp| matches!(grasp, Grasp::Field { path, .. } if path.is_empty());
        let color = self.colored(card, key);
        let fits = |field: &&Grasp| {
            color
                || !(to.is_boolean() || to.is_array() || to.is_object())
                || matches!(field, Grasp::Field { rules, .. } if rules["json"] == true)
        };
        let turns = grasps.iter().any(|grasp| grasp.turns(key)) || own().any(|own| cells(&own));
        match own().find(plain).filter(fits) {
            Some(Grasp::Field { numeric: true, .. }) if to.is_string() && !turns => {
                Err(format!("It takes a number, not {}.", told(to)))
            }
            Some(Grasp::Field { numeric: true, .. }) if to.is_string() => Ok(None),
            Some(field) => Ok(Some(field.clone())),
            None if color && own().any(|g| matches!(g, Grasp::Open(_))) => {
                Ok(Some(Grasp::Open(key.into())))
            }
            None if turns => Ok(None),
            None => Err(match gemma::words::list(choices().map(told), 12) {
                Some(choices) => format!("It can be {choices}."),
                None => match self.button_names(card) {
                    Some(names) => {
                        format!("The card has no field for it. It can `press`: {names}.")
                    }
                    None => "The card has no field for it, it can't be set by hand.".into(),
                },
            }),
        }
    }

    pub(super) fn settings(&self, card: &str) -> Vec<(String, Fact)> {
        let Some(spec) = self.worker.snapshot.interfaces.get(card) else {
            return vec![];
        };
        let keys = parts(spec, Side::Setting).into_iter();
        keys.filter_map(|key| {
            Some((
                shown(spec, Side::Setting, key),
                self.value_of(card, key)?.into(),
            ))
        })
        .collect()
    }

    pub(super) fn buttons(&self, card: &str) -> Option<Vec<(String, Grasp)>> {
        let mut knobs = vec![];
        let mut buttons: Vec<(String, Grasp)> = vec![];
        for grasp in self.grasps(card)? {
            match &grasp {
                Grasp::Button { label, .. }
                | Grasp::Knob {
                    button: Some(label),
                    ..
                } => {
                    let names = (1..).map(|count| match count {
                        1 => label.to_owned(),
                        count => format!("{label} {count}"),
                    });
                    let mut free = names.filter(|name| buttons.iter().all(|(own, _)| own != name));
                    let name = free.next()?;
                    buttons.push((name, grasp));
                }
                Grasp::Knob { .. } => knobs.push((String::new(), grasp)),
                _ => {}
            }
        }
        let spec = self.worker.snapshot.interfaces.get(card)?;
        let switch = spec.config.keys().any(|key| {
            let value = spec.written(key);
            value.is_some_and(Value::is_boolean)
        });
        if buttons.is_empty() && knobs.len() == 1 && switch {
            return Some(knobs);
        }
        Some(buttons)
    }

    pub(super) fn drag_names(&self, card: &str) -> Option<String> {
        let spec = self.worker.snapshot.interfaces.get(card)?;
        let grasps = self.grasps(card)?;
        let drags = grasps.iter().filter(|g| g.drags());
        let keys = parts(spec, Side::Setting);
        let unnamed = drags.clone().any(|g| !keys.iter().any(|key| g.sets(key)));
        let names = keys
            .into_iter()
            .filter(|key| drags.clone().any(|g| g.sets(key)))
            .map(|key| shown(spec, Side::Setting, key));
        gemma::words::list(names.chain(unnamed.then(|| "the face".into())), 24)
    }

    pub(super) fn missed_drag(&self, card: &str, what: &Spot) -> String {
        let name = &what.card.name;
        match self.drag_names(card) {
            Some(names) => format!(
                "No drag starts there on {}. On {name} you can drag {names}.",
                what.name()
            ),
            None => format!("Nothing on {name} can be dragged."),
        }
    }

    pub(super) fn check_drag(&self, card: &str, what: &Spot) -> Result<(), String> {
        let grasps = self.grasps(card).ok_or("The card is not drawn yet.")?;
        grasps
            .iter()
            .any(|g| g.drags_part(what))
            .then_some(())
            .ok_or_else(|| self.missed_drag(card, what))
    }

    pub(super) fn button_names(&self, card: &str) -> Option<String> {
        let names = self.buttons(card)?.into_iter().map(|(name, _)| name);
        gemma::words::list(names.filter(|name| !name.is_empty()), 24)
    }

    pub(super) fn button(
        &self,
        card: &str,
        name: &str,
        wanted: &str,
    ) -> Result<(String, Grasp), String> {
        let buttons = self.buttons(card).ok_or("The card is not drawn yet.")?;
        if let ("", [only]) = (wanted, &buttons[..]) {
            return Ok(only.clone());
        }
        let exact = buttons.iter().find(|(own, _)| own == wanted);
        let near = || buttons.iter().find(|(own, _)| alike(own, wanted));
        if let Some(found) = exact.or_else(near).filter(|_| !wanted.is_empty()) {
            return Ok(found.clone());
        }
        Err(match self.button_names(card) {
            Some(names) if wanted.is_empty() => format!("Say which button of {name}: {names}."),
            Some(names) => format!("{name} has no button called {wanted}. There are: {names}."),
            None => format!("{name} has no buttons."),
        })
    }
}

#[test]
fn a_held_button_on_the_face_takes_the_name_of_its_socket() {
    let face: Primitive = serde_json::from_value(json!({
        "style": {"mouse_cursor":"PointingHand"},
        "anchors": [{"input":"start"}],
        "drag": {"type":"hand","name":"$gemma.hand drag 0 1"}
    }))
    .unwrap();
    let grasp = Grasp::of(&face).next().unwrap();
    assert!(matches!(&grasp, Grasp::Knob {button: Some(label), ..} if label == "Start"));
    assert_eq!(grasp.mouse(), MouseButton::Left);
    assert!(grasp.drags());
}
