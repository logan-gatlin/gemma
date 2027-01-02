use super::{
    super::{Editor, Pos, placement, projects},
    grasp::{Grasp, limits, texts},
    names::{Names, Side, parts, shown, spelled},
    step::{Fact, Of, Sight, menu, told, whole},
};
use gemma::{Endpoint, words};
use gpui::{Bounds, Pixels, Size, px};
use serde_json::Value;
use std::collections::BTreeMap;

const MOST: usize = 40;
const PAGE: usize = 60;
const FOUND: usize = 6;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub name: String,
    pub home: Option<String>,
    pub position: Option<Pos>,
    pub slot: Option<(String, String, usize)>,
    pub kind: Option<Fact>,
    pub end: bool,
    pub parts: BTreeMap<(String, Side), Fact>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub title: Option<String>,
    pub open: Option<String>,
    pub cards: BTreeMap<String, Card>,
}

impl Facts {
    pub fn arrivals<'a>(&'a self, before: &'a Self) -> impl Iterator<Item = &'a str> {
        let own = self.cards.iter().filter(|(_, card)| card.home == self.open);
        let own = own.filter(|(id, _)| !before.cards.contains_key(*id));
        own.map(|(id, _)| id.as_str())
    }

    pub fn renamed<'a>(&'a self, before: &'a Self) -> impl Iterator<Item = &'a str> {
        let own = self.cards.iter().filter(|(id, card)| {
            let old = before.cards.get(*id);
            old.is_some_and(|old| old.name != card.name)
        });
        own.map(|(id, _)| id.as_str())
    }
}

fn way(card: Bounds<Pixels>, window: Bounds<Pixels>) -> &'static str {
    let (at, middle) = (card.center(), window.center());
    let (x, y) = (f32::from(at.x - middle.x), f32::from(at.y - middle.y));
    match (x.abs() > y.abs(), x > 0., y > 0.) {
        (true, true, _) => "right",
        (true, false, _) => "left",
        (false, _, true) => "below",
        (false, _, false) => "above",
    }
}

impl Editor {
    pub(super) fn card_seen(&self, id: &str) -> Option<Bounds<Pixels>> {
        let pose = self.screen_pose(id)?;
        pose.visible.then_some(pose.bounds(self.shown(id)?.bounds))
    }

    pub(super) fn card_picture(&self, id: &str) -> Option<Bounds<Pixels>> {
        Some(self.card_seen(id)?.dilate(px(12.)))
    }

    fn wires(&self, end: &Endpoint, input: bool, sight: &Sight<'_>) -> Vec<String> {
        let wires = self.worker.snapshot.graph.connections.iter();
        let own = wires.filter(|wire| *end == *if input { &wire.to } else { &wire.from });
        own.map(|wire| match input {
            true => sight.end(&wire.from, false),
            false => sight.end(&wire.to, true),
        })
        .collect()
    }

    fn lines(&self, id: &str, sight: &Sight<'_>, closely: bool) -> Vec<String> {
        let Some(spec) = self.worker.snapshot.interfaces.get(id) else {
            return vec![];
        };
        let end = |port: &str| Endpoint {
            node: id.into(),
            port: port.into(),
        };
        let more = |input: bool, key: &str| match closely {
            true => about(spec, input, key),
            false => String::new(),
        };
        let snapshot = &self.worker.snapshot;
        let mounted = snapshot
            .parents
            .get(id)
            .and_then(|_| snapshot.graph.mounted(id));
        let mut lines = vec![];
        let mut inputs = gemma::Clips::new();
        let mut outputs = gemma::Clips::new();
        if let Some((host, field, binding)) = mounted
            && let Some(parent) = snapshot.interfaces.get(host)
        {
            let name = sight.names.of(host).unwrap_or(host);
            let hidden = if self.pose(id).is_some_and(|pose| !pose.visible) {
                ", grip only"
            } else {
                ""
            };
            lines.push(format!("in slot {name}.{}{hidden}", spelled(field)));
            inputs = parent.slot_clips(field, binding, true);
            outputs = parent.slot_clips(field, binding, false);
        }
        for (field, slot) in &spec.slots {
            let name = sight.names.of(id).unwrap_or(id);
            let mut items = vec![];
            for item in &slot.items {
                let child = sight.names.of(&item.node).unwrap_or(&item.node);
                let mut text = child.to_owned();
                if let Some(child_spec) = snapshot.interfaces.get(&item.node) {
                    let mut clips = vec![];
                    for (side, arrow) in [(Side::Input, "→"), (Side::Output, "←")] {
                        for (clip, key) in spec.slot_clips(field, item, side == Side::Input) {
                            clips.push(format!(
                                "{} {arrow} {}",
                                spelled(&clip),
                                shown(child_spec, side, &key)
                            ));
                        }
                    }
                    if !clips.is_empty() {
                        text += &format!(" ({})", clips.join(", "));
                    }
                }
                if let Some(error) = slot.errors.get(&item.node) {
                    text += &format!(" — {error}");
                }
                items.push(text);
            }
            let fill = if items.is_empty() {
                "empty".into()
            } else {
                items.join(", ")
            };
            lines.push(format!("{}: {fill}", slot_text(spec, name, field, slot)));
        }
        let grasps = self.grasps(id);
        let pushes = self.buttons(id).is_some_and(|all| !all.is_empty());
        let display = self.worker.previews.displays.get(id);
        let node = self.worker.snapshot.node(id);
        let kind = node.and_then(|node| self.worker.library.get(&node.kind));
        for key in parts(spec, Side::Setting) {
            if inputs.values().any(|port| self.fed_by(id, key, port)) {
                continue;
            }
            let own = controls(grasps.as_deref().unwrap_or_default(), spec, key);
            let rules = display.and_then(|display| display.limits.as_ref()?.get(key));
            let details = limits(&own, rules);
            let wired = display.is_some_and(|display| display.driven.contains_key(key))
                || rules.is_some_and(|data| data["driven"] == true);
            if wired && let Some(driven) = self.value_of(id, key) {
                let name = shown(spec, Side::Setting, key);
                let value = if driven.is_null() {
                    String::new()
                } else {
                    format!(" = {}", told(driven))
                };
                lines.push(format!("{name}{value}{details}, set by cable"));
                continue;
            }
            if own.is_empty() {
                if let Some(value) = rules
                    .and_then(|data| data.get("current"))
                    .filter(|value| plain(value) && pushes)
                {
                    let name = shown(spec, Side::Setting, key);
                    lines.push(format!("now {name} = {}", told(value)));
                }
                continue;
            }
            let nothing = (!own.is_empty()).then_some(&Value::Null);
            if let Some(value) = self.value_of(id, key).or(nothing) {
                let name = shown(spec, Side::Setting, key);
                let choices = own.iter().filter_map(|grasp| grasp.choice());
                let choices = words::list(choices.map(told).filter(|_| closely), 12);
                let choices = choices.map_or(String::new(), |all| format!(", can be {all}"));
                let fields = if closely {
                    fields_in_view(&own, value)
                } else {
                    String::new()
                };
                let value = if closely {
                    super::limited(whole(value), 384)
                } else {
                    told(value)
                };
                let origin = if kind.is_some_and(|kind| kind.metadata.args.contains_key(key)) {
                    if node.is_some_and(|node| node.args.contains_key(key)) {
                        ", argument"
                    } else {
                        ", argument at Default"
                    }
                } else {
                    ""
                };
                lines.push(format!(
                    "set {name} = {value}{origin}{details}{choices}{fields}"
                ));
            }
        }
        if closely && let Some(code) = self.editable_code(id) {
            lines.push(format!(
                "set {} = “{code}” (shared by all cards of this kind)",
                super::step::CODE
            ));
        }
        if pushes {
            let names = self.button_names(id);
            lines.push(format!(
                "press {}",
                names.as_deref().unwrap_or("the card itself")
            ));
        }
        if closely && let Some(names) = self.drag_names(id) {
            lines.push(format!("drag {names}"));
        }
        for key in parts(spec, Side::Input) {
            let from = self.wires(&end(key), true, sight);
            let clip = inputs.iter().find(|(_, port)| *port == key);
            let from = match (from.first(), clip) {
                (Some(from), _) => format!(" <- {from}"),
                (_, Some((clip, _))) => format!(" <- {} clip", spelled(clip)),
                _ if spec.role(key) == gemma::Role::Required => " needs a cable".into(),
                _ => String::new(),
            };
            let name = shown(spec, Side::Input, key);
            let trouble = snapshot
                .misfit(&end(key))
                .map_or(String::new(), |why| format!(" — {why}"));
            lines.push(format!("in {name}{from}{}{trouble}", more(true, key)));
        }
        for key in parts(spec, Side::Output) {
            let mut to = self.wires(&end(key), false, sight);
            for (clip, _) in outputs.iter().filter(|(_, port)| *port == key) {
                to.push(format!("{} clip", spelled(clip)));
            }
            let to = match words::list(to, 6) {
                Some(to) => format!(" -> {to}"),
                None => String::new(),
            };
            let name = shown(spec, Side::Output, key);
            lines.push(format!("out {name}{to}{}", more(false, key)));
        }
        lines
    }

    fn wording_on(&self, id: &str) -> Option<String> {
        let display = self.worker.previews.displays.get(id)?;
        let mut words = vec![];
        display.visit(&mut |part| words.extend(texts(part)));
        words.retain(|word| word.chars().any(char::is_alphanumeric));
        words.dedup();
        let buttons = self.buttons(id).unwrap_or_default();
        words.retain(|word| buttons.iter().all(|(own, _)| own != word));
        words::list(words, 8)
    }

    pub(super) fn sight<'a>(&'a self, names: &'a Names, cx: &'a gpui::App) -> Sight<'a> {
        Sight {
            editor: self,
            names,
            given: &[],
            copied: false,
            newer: false,
            before: &[],
            coming: vec![],
            first: true,
            moves: false,
            cx,
        }
    }

    pub(super) fn card_told(&self, id: &str, name: &str) -> Card {
        let node = self.worker.snapshot.node(id);
        let kind = node.map(|node| {
            let kind = self.worker.library.get(&node.kind);
            Fact::new(&node.kind, kind.map_or("", |kind| &kind.metadata.name))
        });
        Card {
            name: name.into(),
            home: self.worker.snapshot.routes.home(id).map(str::to_owned),
            position: self.positions.get(id).copied(),
            slot: self.worker.snapshot.parents.get(id).and_then(|host| {
                let slots = &self.worker.snapshot.interfaces.get(host)?.slots;
                slots.iter().find_map(|(field, slot)| {
                    let at = slot.items.iter().position(|item| item.node == id)?;
                    Some((host.clone(), spelled(field), at + 1))
                })
            }),
            kind,
            end: self.is_end(id),
            parts: BTreeMap::new(),
        }
    }

    pub(super) fn facts(&self, names: &Names, cx: &gpui::App) -> Facts {
        let sight = self.sight(names, cx);
        let mut cards = BTreeMap::new();
        for (id, name) in names.all() {
            let card = cards
                .entry(id.to_owned())
                .or_insert_with(|| self.card_told(id, name));
            let spec = self.worker.snapshot.interfaces.get(id);
            let Some(spec) = spec.filter(|_| self.here(id)) else {
                continue;
            };
            let grasps = self.grasps(id);
            let pushes = self.buttons(id).is_some_and(|all| !all.is_empty());
            for side in [Side::Setting, Side::Input] {
                for key in parts(spec, side) {
                    let pushed = || pushes && spec.written(key).is_some_and(plain);
                    let own =
                        |all: &Vec<Grasp>| all.iter().any(|grasp| grasp.sets(key)) || pushed();
                    if side == Side::Setting && !grasps.as_ref().is_none_or(own) {
                        continue;
                    }
                    let shown = shown(spec, side, key);
                    let place = (shown.clone(), side);
                    if let Some(fact) = sight.fact(id, &(side, key.to_owned(), shown)) {
                        card.parts.insert(place, fact);
                    }
                }
            }
        }
        Facts {
            title: self.file().map(projects::title),
            open: self.open_group().map(str::to_owned),
            cards,
        }
    }

    pub(super) fn view_result(&self, of: &Of, names: &Names, view: Size<Pixels>) -> String {
        let window = placement::window(view);
        let mut away = vec![];
        let mut clipped = vec![];
        let mut tiny = vec![];
        let mut check = |id: &str, name: &str| {
            let id = self.worker.snapshot.ancestors(id).last().unwrap_or(id);
            match self.card_seen(id) {
                Some(bounds)
                    if window.contains(&bounds.origin)
                        && window.contains(&bounds.bottom_right()) =>
                {
                    if bounds.size.width < px(1.) || bounds.size.height < px(1.) {
                        tiny.push(name.to_owned());
                    }
                }
                Some(bounds) if window.intersects(&bounds) => clipped.push(name.to_owned()),
                _ => away.push(name.to_owned()),
            }
        };
        if let Of::Cards(cards) = of {
            for card in cards {
                if let Some(id) = &card.id {
                    check(id, &card.name);
                }
            }
        } else {
            for id in self.canvas_cards() {
                check(id, names.of(id).unwrap_or(id));
            }
        }
        let mut told = if away.is_empty() && clipped.is_empty() {
            format!("Fitted {} in the window.", of.name())
        } else {
            "The cards don't all fit at this zoom.".to_owned()
        };
        if let Some(names) = words::list(away, MOST) {
            told += &format!(" Out of sight: {names}.");
        }
        if let Some(names) = words::list(clipped, MOST) {
            told += &format!(" Partly in sight: {names}.");
        }
        if let Some(names) = words::list(tiny, MOST) {
            told += &format!(" Smaller than a pixel: {names}.");
        }
        told
    }

    pub(super) fn scene(&self, sight: &Sight<'_>, surface: &gpui::Window) -> String {
        let (names, cx) = (sight.names, sight.cx);
        let window = placement::window(self.canvas_size(surface));
        let cards = self
            .order
            .iter()
            .map(String::as_str)
            .filter(|id| self.here(id))
            .filter_map(|id| {
                let name = names.of(id)?;
                Some((id, name, self.card_seen(id)?))
            });
        let (seen, away): (Vec<_>, Vec<_>) =
            cards.partition(|(.., bounds)| bounds.intersects(&window));
        let (seen, covered): (Vec<_>, Vec<_>) = seen.into_iter().partition(|(.., bounds)| {
            !self.shows_cards(cx) || self.canvas_at(bounds.intersect(&window).center(), surface, cx)
        });
        let mut text = String::new();
        if seen.is_empty() && covered.is_empty() && away.is_empty() {
            text += "The canvas is empty.\n";
        }
        if !seen.is_empty() {
            text += match self.shows_cards(cx) {
                true => "In sight:\n",
                false => "Behind what is open, so out of sight now:\n",
            };
        }
        for (at, (id, name, bounds)) in seen.iter().enumerate() {
            if at == PAGE {
                text += &format!("and {} more, look closer\n", seen.len() - PAGE);
                break;
            }
            let kind = self.worker.snapshot.node(id);
            let kind = kind.and_then(|node| self.worker.library.get(&node.kind));
            let kind = kind.map(|kind| kind.metadata.name.as_str());
            let kind = match kind {
                Some(kind) if !name.starts_with(kind) => format!(" ({kind})"),
                None if self.is_end(id) => " (sockets of the group)".into(),
                None => " (group)".into(),
                _ => String::new(),
            };
            let place = |at: Pos| format!("{:.0},{:.0}", f32::from(at.x), f32::from(at.y));
            let chosen = match self.selected.contains(*id) {
                true => ", selected",
                false => "",
            };
            let painted = match self.wording_on(id) {
                Some(painted) => format!(", shows {painted}"),
                None => String::new(),
            };
            text += &format!(
                "{name}{kind} at {}{chosen}{painted}\n",
                place(bounds.center())
            );
            for line in self.lines(id, sight, false) {
                text += &format!("  {line}\n");
            }
        }
        if !covered.is_empty() {
            let covered = covered.into_iter().map(|(_, name, _)| name.to_owned());
            let covered = words::list(covered, MOST).unwrap_or_default();
            text += &format!("Covered: {covered}\n");
        }
        if !away.is_empty() {
            let away = away
                .iter()
                .map(|(_, name, bounds)| format!("{name} ({})", way(*bounds, window)));
            let away = words::list(away, MOST).unwrap_or_default();
            text += &format!("Out of sight: {away}\n");
        }
        let petals = sight.petals(&Of::Paper);
        if let Some(petals) = petals.and_then(|petals| menu(&petals)) {
            text += &format!("menu of the canvas: {petals}\n");
        }
        if let Some(remark) = &self.remark {
            text += &format!("A slip says: {}\n", remark.note.text);
        }
        text
    }

    pub(super) fn closely(&self, id: &str, name: &str, names: &Names, cx: &gpui::App) -> String {
        let sight = self.sight(names, cx);
        let node = self.worker.snapshot.node(id);
        let kind = node.and_then(|node| self.worker.library.get(&node.kind));
        let mut text = match kind {
            Some(kind) => {
                let meta = &kind.metadata;
                let whose = match name.starts_with(&meta.name) {
                    true => String::new(),
                    false => format!(" ({})", meta.name),
                };
                format!("{name}{whose}: {}\n", meta.description)
            }
            None if self.is_end(id) => format!("{name}: the sockets of the group from inside\n"),
            None => format!("{name} (group)\n"),
        };
        if let Some(group) = self.worker.snapshot.graph.group(id) {
            let members = group
                .members
                .iter()
                .filter_map(|child| names.of(child).map(str::to_owned));
            if let Some(members) = words::list(members, MOST) {
                text += &format!("Inside: {members}\n");
            }
        }
        if let Some(painted) = self.wording_on(id) {
            text += &format!("shows {painted}\n");
        }
        for line in self.lines(id, &sight, true) {
            text += &format!("  {line}\n");
        }
        for issue in self.worker.previews.displays.get(id).iter() {
            if let Some(error) = &issue.error {
                text += &format!("Trouble: {error}\n");
            }
        }
        text
    }

    pub(super) fn found(&self, query: &str) -> String {
        let library = &self.worker.library;
        if library.is_empty() {
            return "There is no library here. Open or start a project, then search again.".into();
        }
        let found = self.seek(query).into_iter().take(FOUND);
        let found: Vec<_> = found
            .filter_map(|key| {
                let node = library.get(&key)?;
                let meta = &node.metadata;
                let mut text = meta.name.clone();
                if self.node_keys(&meta.name) != [key.as_str()] {
                    text += &format!(" (`{key}`)");
                }
                text += &format!(": {}\n", meta.description);
                if node.listed && self.owns(&key) {
                    text += &format!(
                        "  set {} to edit the file for all its cards\n",
                        super::step::CODE
                    );
                }
                for (key, shape) in &meta.args {
                    let name = shown(&node.interface, Side::Setting, key);
                    let value = node.interface.written(key).filter(|v| plain(v));
                    let default = value.map_or(String::new(), |v| format!(" ({})", told(v)));
                    text += &format!(
                        "  argument {name}, {} = Default{default}\n",
                        words::a_kind(shape)
                    );
                }
                let grasps = Grasp::on(&node.display);
                for key in parts(&node.interface, Side::Setting) {
                    let own = controls(&grasps, &node.interface, key);
                    if meta.args.contains_key(key) || own.is_empty() {
                        continue;
                    }
                    let name = shown(&node.interface, Side::Setting, key);
                    let value = node
                        .interface
                        .written(key)
                        .or_else(|| node.interface.locals.get(key));
                    let value = value.map_or(String::new(), |value| format!(" = {}", told(value)));
                    let choices = own.iter().filter_map(|grasp| grasp.choice());
                    let choices = words::list(choices.map(told), 24);
                    let choices = choices.map_or(String::new(), |all| format!(", can be {all}"));
                    let held = node.interface.written(key).unwrap_or(&Value::Null);
                    let fields = fields_in_view(&own, held);
                    text += &format!("  set {name}{value}{choices}{fields}\n");
                }
                Some(text + &ports(&node.interface, &meta.name))
            })
            .collect();
        match found.is_empty() {
            true => format!("Nothing in the library fits “{query}”. Try a word for what it does."),
            false => found.join(""),
        }
    }
}

fn controls<'a>(grasps: &'a [Grasp], spec: &gemma::Interface, key: &str) -> Vec<&'a Grasp> {
    let switch = spec.written(key).is_some_and(Value::is_boolean);
    grasps
        .iter()
        .filter(|grasp| grasp.sets(key) && !(switch && matches!(grasp, Grasp::Knob { .. })))
        .collect()
}

fn fields_in_view(own: &[&Grasp], held: &Value) -> String {
    let whole = own.iter().any(|grasp| match grasp {
        Grasp::Field { path, .. } | Grasp::Slide { path, .. } => path.is_empty(),
        _ => true,
    });
    let parts = held.as_array().map_or(0, Vec::len);
    let there = |path: &str| {
        own.iter().any(|grasp| {
            matches!(grasp, Grasp::Field { path: own, .. } | Grasp::Slide { path: own, .. } if own == path)
        })
    };
    let partly = !whole && (0..parts).any(|i| !there(&format!("/{i}")));
    let paths = own.iter().filter_map(|grasp| match grasp {
        Grasp::Field { path, .. } if partly || path.matches('/').count() > 1 => Some(path.clone()),
        _ => None,
    });
    words::list(paths, 8).map_or(String::new(), |paths| {
        format!(", fields in view include {paths}")
    })
}

fn plain(value: &Value) -> bool {
    value.is_number() || value.is_string() || value.is_boolean()
}

fn about(spec: &gemma::Interface, input: bool, key: &str) -> String {
    let shapes = if input { &spec.inputs } else { &spec.outputs };
    let groups = if input {
        &spec.groups
    } else {
        &spec.output_groups
    };
    let kind = shapes
        .get(key)
        .or_else(|| groups.get(key).map(|group| &group.shape))
        .map(words::a_kind)
        .unwrap_or_default();
    let about = spec.words(input, key).unwrap_or_default();
    format!(": {kind}. {about}").trim_end().to_owned()
}

fn slot_text(spec: &gemma::Interface, name: &str, field: &str, slot: &gemma::SlotView) -> String {
    let row = if slot.rack { " (row)" } else { "" };
    let mut text = format!("slot {name}.{}{row}", spelled(field));
    let decl = spec.signature.slots.get(field);
    for (label, ports, side) in [
        ("sends", &slot.offers, decl.map(|d| &d.inputs)),
        ("takes", &slot.wants, decl.map(|d| &d.outputs)),
    ] {
        let mut clips = vec![];
        for (key, shape) in ports {
            let optional = matches!(side, Some(gemma::signatures::Side::Ports { ports }) if ports.get(key).is_some_and(|p| p.optional));
            let suffix = if optional { ", optional" } else { "" };
            clips.push(format!("{} ({}{suffix})", spelled(key), words::kind(shape)));
        }
        if !clips.is_empty() {
            text += &format!(", {label} {}", clips.join(", "));
        } else if matches!(side, Some(gemma::signatures::Side::Row { .. })) {
            text += &format!(", {label} all ports");
        }
    }
    text
}

fn ports(spec: &gemma::Interface, name: &str) -> String {
    let mut text = String::new();
    for (field, slot) in &spec.slots {
        text += &format!("  {}\n", slot_text(spec, name, field, slot));
    }
    for (side, word) in [(Side::Input, "in"), (Side::Output, "out")] {
        for key in parts(spec, side) {
            let name = shown(spec, side, key);
            let about = about(spec, side == Side::Input, key);
            text += &format!("  {word} {name}{about}\n");
        }
    }
    text
}

pub fn changes(before: &Facts, now: &Facts) -> Vec<String> {
    let called = |id: &str| {
        let card = now.cards.get(id).or(before.cards.get(id));
        card.map_or("a group", |card| &card.name)
    };
    let place = |home: &Option<String>| match home {
        Some(group) => format!("inside {}", called(group)),
        None => "out on the canvas".into(),
    };
    let mut lines = vec![];
    if let Some(title) = now.title.as_ref().filter(|_| before.title != now.title) {
        lines.push(format!("the project is called “{title}” now"));
    }
    if before.open != now.open {
        let inside = now.cards.values().filter(|card| card.home == now.open);
        let inside = words::list(inside.map(|card| card.name.clone()), MOST);
        let inside = inside.unwrap_or_else(|| "nothing".into());
        lines.push(match &now.open {
            Some(group) => format!("{} is open now, with {inside}", called(group)),
            None => format!("the whole canvas is open again, with {inside}"),
        });
    }
    for (id, card) in &now.cards {
        let name = &card.name;
        let old = before.cards.get(id);
        if old.is_none() && card.end {
            continue;
        }
        let Some(old) = old else {
            let there = match card.home == now.open {
                true => String::new(),
                false => format!(" {}", place(&card.home)),
            };
            lines.push(format!("{name} is new{there}"));
            continue;
        };
        if old.name != *name {
            lines.push(format!("{} is called {name} now", old.name));
        }
        if let Some(kind) = card.kind.as_ref().filter(|_| old.name == *name)
            && old.kind.as_ref().is_some_and(|old| !kind.same(old))
        {
            lines.push(format!("{name} is of the kind {} now", kind.told()));
        }
        if old.home != card.home {
            lines.push(format!("{name} is {} now", place(&card.home)));
        }
        if old.position != card.position
            && old.home == card.home
            && old.slot.is_none()
            && card.slot.is_none()
        {
            lines.push(format!("{name} moved"));
        }
        if old.slot != card.slot {
            lines.push(match &card.slot {
                Some((host, field, at)) => {
                    format!("{name} is in {}.{field} at position {at}", called(host))
                }
                None => format!("{name} is out of its slot"),
            });
        }
        if old.parts.is_empty() || card.parts.is_empty() {
            continue;
        }
        for (key, fact) in &card.parts {
            let part = format!("{name}.{}", key.0);
            match old.parts.get(key) {
                Some(old) => lines.extend(fact.since(&part, old)),
                None => lines.push(format!("{part} is {} now", fact.told())),
            }
        }
        let gone = old
            .parts
            .keys()
            .filter(|key| !card.parts.contains_key(*key));
        lines.extend(gone.map(|(part, _)| format!("{name}.{part} is gone")));
    }
    let gone = before
        .cards
        .iter()
        .filter(|(id, card)| !card.end && !now.cards.contains_key(*id));
    lines.extend(gone.map(|(_, card)| format!("{} is gone", card.name)));
    if lines.len() > MOST {
        let more = lines.split_off(MOST).len();
        lines.push(format!("and {more} more changes"));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_user_changed_is_told_once_for_a_whole_card() {
        let card = |name: &str, home: Option<&str>, parts: &[(&str, &str)]| {
            let own = |(key, value): &(&str, &str)| {
                let value = (*value).to_owned();
                (((*key).to_owned(), Side::Setting), value.into())
            };
            Card {
                name: name.into(),
                home: home.map(str::to_owned),
                position: None,
                slot: None,
                kind: None,
                end: false,
                parts: parts.iter().map(own).collect(),
            }
        };
        let facts = |list: Vec<(&str, Card)>| Facts {
            title: None,
            open: None,
            cards: list
                .into_iter()
                .map(|(id, card)| (id.into(), card))
                .collect(),
        };
        let before = facts(vec![
            ("a", card("Number", None, &[("Value", "1")])),
            ("b", card("Wave", None, &[("Speed", "2")])),
            ("c", card("Counter", None, &[("Step", "1")])),
        ]);
        let now = facts(vec![
            ("a", card("Number", None, &[("Value", "5")])),
            ("c", card("Points", Some("d"), &[])),
            ("d", card("Group", None, &[("Total", "3")])),
        ]);
        assert_eq!(
            changes(&before, &now),
            [
                "Number.Value is 5, it was 1",
                "Counter is called Points now",
                "Points is inside Group now",
                "Group is new",
                "Wave is gone",
            ]
        );
        assert!(changes(&now, &now).is_empty());
    }
}
