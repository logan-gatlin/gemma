use super::{
    WireSource,
    document::{Document, NODE_GONE, Refusal},
};
use gemma::{
    Connection, Endpoint, Graph, Interface, Interfaces, Role, Shape, Values,
    words::{kind, plural},
};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, PartialEq)]
pub struct Want {
    shape: Shape,
    input: bool,
    onward: Option<Shape>,
    name: Option<String>,
}

pub struct Whole {
    pub ends: Interface,
    places: HashMap<(bool, String), Endpoint>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Same,
    Gathers,
    Form,
    Each,
    Bends,
    Any,
    Turns,
    Could,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    Same,
    Gathers,
    Any,
    Each,
    SideSame,
    SideGathers,
    Form,
    Bends,
    Side,
    Turns,
    Could,
}

const MOST: usize = 5;

type Step = (Grade, usize, Grade, usize);
pub type Seat = (Grade, usize, usize);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Near {
    pub strange: bool,
    pub class: usize,
    late: bool,
    pub place: usize,
    dull: bool,
}

impl Grade {
    fn new(fit: Fit, side: bool) -> Self {
        match (fit, side) {
            (Fit::Same, false) => Self::Same,
            (Fit::Gathers, false) => Self::Gathers,
            (Fit::Form, false) => Self::Form,
            (Fit::Any, false) => Self::Any,
            (Fit::Each, false) => Self::Each,
            (Fit::Same, true) => Self::SideSame,
            (Fit::Gathers, true) => Self::SideGathers,
            (Fit::Bends, false) => Self::Bends,
            (Fit::Turns, _) => Self::Turns,
            (Fit::Could, _) => Self::Could,
            (_, true) => Self::Side,
        }
    }

    pub fn sure(self) -> bool {
        matches!(self, Self::Same | Self::Gathers)
    }

    pub fn likely(self) -> bool {
        self.sure()
            || matches!(
                self,
                Self::Form | Self::Each | Self::SideSame | Self::SideGathers
            )
    }
}

fn mentions(output: &str, input: &str) -> bool {
    let mut parts = input.split_whitespace();
    let Some(first) = parts.next() else {
        return false;
    };
    let mut words = output.split_whitespace();
    while let Some(word) = words.next() {
        if word.eq_ignore_ascii_case(first) {
            let mut rest = words.clone();
            if parts.clone().all(|part| {
                rest.next()
                    .is_some_and(|next| part.eq_ignore_ascii_case(next))
            }) {
                return true;
            }
        }
    }
    false
}

fn members(shape: &Shape) -> Vec<&Shape> {
    match shape {
        Shape::Union { union } => union.iter().flat_map(members).collect(),
        Shape::Optional { optional } => members(optional),
        &Shape::NULL => vec![],
        _ => vec![shape],
    }
}

fn core(shape: &Shape) -> &Shape {
    shape.list().map_or(shape, |(_, items)| core(items))
}

fn media(shape: &Shape) -> bool {
    matches!(shape, Shape::Texture | Shape::Sound)
}

fn is_bare(shape: &Shape) -> bool {
    use Shape::{Address, Boolean, Literal, Number, String};
    matches!(shape, Address | Boolean | Literal { .. } | Number | String)
}

fn is_vector(shape: &Shape) -> bool {
    matches!(shape, Shape::Vector { .. })
}

fn is_thing(shape: &Shape) -> bool {
    matches!(core(shape), Shape::Record { .. } | Shape::Mesh { .. })
}

fn needs(spec: &Interface) -> impl Iterator<Item = &String> {
    let names = spec.inputs.keys().chain(spec.groups.keys());
    names.filter(|name| spec.role(name) == Role::Required && !spec.covers(true, name))
}

fn vague(shape: &Shape) -> bool {
    match shape {
        Shape::Record { fields, .. } => fields.is_empty(),
        _ => {
            shape.is_open()
                || shape.item().is_some_and(vague)
                || members(shape)
                    .into_iter()
                    .any(|member| member != shape && vague(member))
        }
    }
}

fn forms(wanted: &Shape, given: &Shape) -> Option<usize> {
    use Shape::Record;
    let given = members(given);
    let form = |wanted: &Shape, given: &Shape| match (wanted, given) {
        (Record { fields, .. }, Record { name: None, .. } | Shape::Any) => fields.is_empty(),
        _ => false,
    };
    let kinds = members(wanted).into_iter().enumerate();
    let places = kinds.filter_map(|(place, wanted)| {
        if given.iter().any(|given| form(wanted, given)) {
            return Some(place);
        }
        let inner = wanted.item()?;
        let items = given.iter().filter_map(|given| match given {
            Shape::Any => Some(*given),
            _ => given.item(),
        });
        let open = members(inner).into_iter().any(Shape::is_open);
        items
            .filter_map(|given| forms(inner, given).or(open.then_some(usize::MAX)))
            .min()
    });
    places.min()
}

fn alike(a: &Shape, b: &Shape) -> bool {
    use Shape::{Address, Literal, String, Vector};
    match (a, b) {
        (Vector { name, .. }, Vector { name: other, .. }) => name == other,
        _ if a.list().is_some() && b.list().is_some() => {
            let mut items = a.item().zip(b.item()).into_iter();
            items.any(|(a, b)| related(a, b))
        }
        (String | Address, Literal { .. }) | (Literal { .. }, String | Address) => false,
        _ => !vague(a) && a.accepts(b),
    }
}

fn related(a: &Shape, b: &Shape) -> bool {
    let given = members(b);
    let mut wanted = members(a).into_iter();
    wanted.any(|a| given.iter().any(|b| alike(a, b)))
}

fn knows(wanted: &Shape, given: &Shape) -> bool {
    let name = |shape: &Shape| match core(shape) {
        Shape::Record { name, .. } => name.clone(),
        _ => None,
    };
    let kinds = |shape: &Shape| -> Vec<_> {
        let inner = |shape: &Shape| {
            members(core(shape))
                .into_iter()
                .map(name)
                .collect::<Vec<_>>()
        };
        members(shape).into_iter().flat_map(inner).collect()
    };
    let known = kinds(wanted);
    kinds(given)
        .iter()
        .all(|kind| kind.is_none() || known.contains(kind))
}

fn leaves(shape: &Shape) -> Vec<&Shape> {
    let kinds = members(shape).into_iter();
    let inside = kinds.map(|kind| kind.item().map_or_else(|| vec![kind], leaves));
    inside.flatten().collect()
}

fn place_in(wanted: &Shape, given: &Shape) -> usize {
    use Shape::{Record, Vector};
    let given = leaves(given);
    let like = |kind: &Shape, given: &Shape| match (kind, given) {
        (Vector { name, .. }, Vector { name: other, .. }) => name == other,
        (Record { name, .. }, Record { name: other, .. }) if name.is_some() => name == other,
        _ => related(kind, given),
    };
    let mut kinds = leaves(wanted).into_iter();
    let place = kinds.position(|kind| given.iter().any(|given| like(kind, given)));
    place.unwrap_or(usize::MAX)
}

fn has_rows(shape: &Shape) -> bool {
    let gaps =
        |item: &Shape| matches!(item, Shape::Union { union } if union.contains(&Shape::NULL));
    members(shape).into_iter().filter_map(Shape::item).any(gaps)
}

pub fn seats(wanted: &Shape, given: &Shape) -> bool {
    matches!(fit(wanted, given), Some(Fit::Same | Fit::Gathers))
}

fn fit(wanted: &Shape, given: &Shape) -> Option<Fit> {
    if !wanted.takes(given) {
        return wanted.connects(given).then_some(Fit::Could);
    }
    if wanted.rewrites(given) {
        return Some(Fit::Turns);
    }
    let gathers = || {
        let mut lists = members(wanted).into_iter().filter_map(Shape::item);
        lists.any(|item| related(item, given))
            && (!members(given).into_iter().all(is_vector) || place_in(wanted, given) == 0)
    };
    let lone = !given.is_list() && !vague(given);
    let mut kinds = members(wanted).into_iter();
    let lists = |kind: &Shape| kind.item().is_some() || is_vector(kind) && !related(kind, given);
    if lone && vague(wanted) && kinds.all(lists) {
        return Some(Fit::Bends);
    }
    let named = !vague(given) && (!vague(wanted) || given.item().is_some());
    Some(if named && related(wanted, given) {
        Fit::Same
    } else if !given.is_open() && forms(wanted, given).is_some() {
        Fit::Form
    } else if vague(wanted) || vague(given) {
        Fit::Any
    } else if gathers() {
        Fit::Gathers
    } else if given.item().is_some_and(|item| related(wanted, item)) {
        Fit::Each
    } else {
        Fit::Bends
    })
}

impl Whole {
    pub fn of(graph: &Graph, specs: &Interfaces, main: &str, cards: &[&str]) -> Self {
        let nodes = graph.nodes.iter().map(|node| &*node.id);
        let all = nodes.chain(graph.groups.iter().map(|group| &*group.id));
        let others = all.filter(|id| *id != main && cards.contains(id));
        let cards = [main].into_iter().chain(others);
        let cards: Vec<_> = cards.filter_map(|id| Some((id, specs.get(id)?))).collect();
        let wired = |input: bool, card: &str, port: &str| {
            graph.connections.iter().any(|wire| {
                let end = if input { &wire.to } else { &wire.from };
                end.node == card && end.port == port
            })
        };
        let mut whole = Self {
            ends: Interface::default(),
            places: HashMap::new(),
        };
        if let [(_, spec)] = &cards[..] {
            whole.ends.signature = spec.signature.clone();
            whole.ends.output_groups = spec.output_groups.clone();
            whole.ends.locals = spec.locals.clone();
        }
        let mut starts = cards.clone();
        starts.sort_by_key(|(card, spec)| !needs(spec).any(|port| !wired(true, card, port)));
        for (card, spec) in &starts {
            let before = whole.ends.inputs.len();
            for (port, shape) in &spec.inputs {
                let key = whole.seat(true, card, port, spec);
                if spec.covers(true, port) || wired(true, card, port) {
                    whole.ends.unused.insert(key.clone());
                }
                whole.ends.roles.insert(key.clone(), spec.role(port));
                whole
                    .ends
                    .inputs
                    .insert(key, spec.parameters.get(port).unwrap_or(shape).clone());
            }
            for (port, group) in &spec.groups {
                let fed = group.members.iter().any(|name| wired(true, card, name));
                let key = whole.seat(true, card, port, spec);
                let role = if fed { Role::Optional } else { spec.role(port) };
                if spec.unused.contains(port) {
                    whole.ends.unused.insert(key.clone());
                }
                whole.ends.roles.insert(key.clone(), role);
                let mut group = group.clone();
                group.row += before;
                whole.ends.groups.insert(key, group);
            }
        }
        for used in [false, true] {
            for (card, spec) in &cards {
                for (port, shape) in &spec.outputs {
                    if spec.gone.contains(port) || wired(false, card, port) != used {
                        continue;
                    }
                    let key = whole.seat(false, card, port, spec);
                    whole.ends.outputs.insert(key, shape.clone());
                }
            }
        }
        whole
    }

    fn seat(&mut self, input: bool, card: &str, port: &str, spec: &Interface) -> String {
        let mut key = (input, port.to_owned());
        if self.places.contains_key(&key) {
            key.1 = format!("{card} {port}");
        }
        let labels = &mut self.ends.labels;
        let labels = if input {
            &mut labels.inputs
        } else {
            &mut labels.outputs
        };
        labels.insert(key.1.clone(), spec.name(input, port));
        let place = Endpoint {
            node: card.into(),
            port: port.into(),
        };
        self.places.insert(key.clone(), place);
        key.1
    }

    pub fn places(&self, want: &Want) -> Vec<&Endpoint> {
        let seats = want.seats(&self.ends).into_iter();
        let places = seats.map(|(_, port)| &self.places[&(!want.input, port.to_owned())]);
        places.collect()
    }
}

fn suggested_input<'a>(spec: &'a Interface, port: &str) -> Option<&'a Shape> {
    spec.parameters.get(port).or_else(|| spec.inputs.get(port))
}

impl Want {
    pub fn of(source: &WireSource, specs: &Interfaces) -> Option<Self> {
        let spec = specs.get(&source.anchor().node)?;
        let (input, port) = (source.from_input(), &source.anchor().port);
        let shape = if input {
            let more = spec.groups.get(port).map(|group| &group.shape);
            suggested_input(spec, port).or(more)
        } else {
            spec.outputs.get(port)
        };
        let onward = match source {
            WireSource::Insert(wire) => suggested_input(specs.get(&wire.to.node)?, &wire.to.port),
            _ => None,
        };
        Some(Self {
            shape: shape.cloned().unwrap_or(Shape::Any),
            input,
            onward: onward.cloned(),
            name: Some(spec.name(input, port)),
        })
    }

    pub fn is_media(&self) -> bool {
        media(&self.shape)
    }

    pub fn is_map(&self) -> bool {
        self.name
            .as_ref()
            .is_some_and(|name| name.ends_with(" map"))
    }

    pub fn is_shown_by(&self, spec: &Interface) -> bool {
        if self.is_media() {
            return spec.outputs.is_empty();
        }
        !self.input
            && members(&self.shape).into_iter().any(is_thing)
            && spec.outputs.values().any(media)
            && !spec.inputs.values().any(media)
    }

    pub fn is_bare_beside(&self, spec: &Interface) -> bool {
        let Some(wanted) = (self.onward.as_ref()).or(self.input.then_some(&self.shape)) else {
            return false;
        };
        let bare = |shape: &Shape| matches!(core(shape), Shape::Number);
        let more = |shape: &Shape| !bare(shape) && *core(shape) != Shape::Sound;
        let rich = |given: &Shape| {
            let kinds = members(given);
            kinds.into_iter().any(|kind| !bare(kind))
                && !matches!(
                    fit(wanted, given),
                    None | Some(Fit::Bends | Fit::Each | Fit::Turns)
                )
        };
        members(wanted).into_iter().any(more) && !spec.outputs.values().any(rich)
    }

    pub fn is_met_by(&self, main: &Interface, set: &Interface) -> bool {
        let seats = self.seats(set);
        !self.input
            || seats
                .first()
                .is_some_and(|(_, port)| main.outputs.contains_key(*port))
    }

    pub fn near(&self, spec: &Interface) -> Option<(Grade, Near)> {
        let ((grade, row, _), port) = *self.seats(spec).first()?;
        let bare = members(&self.shape).into_iter().all(is_bare);
        let namesake = self.is_namesake(&spec.name(!self.input, port), row);
        let grade = match grade {
            Grade::SideSame | Grade::SideGathers if bare && row > 0 => Grade::Side,
            _ => grade,
        };
        let rows = spec.groups.values().map(|group| &group.shape);
        let mut inputs = spec.inputs.values().chain(rows);
        if self.input {
            let given = spec.outputs.get(port)?;
            let class = match grade {
                Grade::Gathers if has_rows(&self.shape) => Grade::Same,
                Grade::SideGathers if has_rows(&self.shape) => Grade::SideSame,
                _ => grade,
            };
            let place = place_in(&self.shape, given);
            let things = members(&self.shape).into_iter().any(is_thing);
            if things && place > 0 && leaves(given).into_iter().all(is_bare) {
                return None;
            }
            let near = Near {
                strange: grade == Grade::Turns || !knows(&self.shape, given),
                class: if namesake { 0 } else { 1 + class as usize },
                late: media(given) && inputs.any(|input| related(input, given)),
                place,
                dull: false,
            };
            return Some((grade, near));
        }
        let group = spec.groups.get(port).map(|group| &group.shape);
        let wanted = suggested_input(spec, port).or(group)?;
        let place = match grade {
            Grade::Form => forms(wanted, &self.shape)?,
            _ => place_in(wanted, &self.shape),
        };
        let subject = row == 0 && needs(spec).next().is_none();
        let plain = leaves(wanted).first().is_some_and(|kind| is_bare(kind));
        let class = match grade {
            _ if namesake => 0,
            Grade::Same if place == 0 => 1,
            Grade::Gathers if place == 0 && has_rows(wanted) && !plain => 1,
            Grade::Each if place == 0 && !subject => 1,
            Grade::Each | Grade::SideSame if place == 0 && subject => 2,
            Grade::SideSame if place == 0 => 3,
            Grade::Same => 4,
            _ => 5 + grade as usize,
        };
        let one = self.shape.item().unwrap_or(&self.shape);
        let flat = is_vector(one) && !wanted.accepts(&self.shape) && !wanted.accepts(one);
        let first = spec.outputs.values().next();
        let near = Near {
            strange: flat || grade == Grade::Turns || !knows(wanted, &self.shape),
            class,
            late: (grade.sure() || grade == Grade::Each)
                && needs(spec).any(|name| name != port && !self.fills(spec, name)),
            place,
            dull: !first.is_some_and(|shape| media(shape) || is_thing(shape)),
        };
        Some((grade, near))
    }

    pub fn takes(&self, spec: &Interface, output: &str) -> bool {
        let given = spec.outputs.get(output);
        given.is_some_and(|given| self.suits(given))
    }

    pub fn suits(&self, given: &Shape) -> bool {
        !matches!(
            fit(&self.shape, given),
            None | Some(Fit::Bends | Fit::Each | Fit::Turns)
        )
    }

    pub fn between<'a, K>(
        &self,
        other: &Self,
        nodes: impl Iterator<Item = (K, &'a Interface)>,
    ) -> Vec<K> {
        let steps = self.steps(other, nodes).into_iter().take(MOST);
        steps.map(|(_, kind, _)| kind).collect()
    }

    pub fn step<'a>(
        &self,
        other: &Self,
        nodes: impl Iterator<Item = (&'a str, &'a Interface)>,
    ) -> Option<&'a str> {
        let (given, wanted) = if self.input {
            (other, self)
        } else {
            (self, other)
        };
        let telling = |kind: &Shape| match kind {
            Shape::Vector { name, .. } => name.is_some(),
            Shape::Array { .. } | Shape::Points { .. } => false,
            kind => !is_bare(kind),
        };
        let mut kinds = [given, wanted]
            .into_iter()
            .flat_map(|end| leaves(&end.shape));
        if !kinds.all(telling) {
            return None;
        }
        let mut steps = self.steps(other, nodes).into_iter();
        let (place, kind, spec) = steps.next()?;
        let (_, near) = given.near(spec)?;
        let names = |grade| {
            use Grade::{Gathers, Same, SideGathers, SideSame};
            matches!(grade, Same | Gathers | SideSame | SideGathers)
        };
        let main = wanted
            .seats(spec)
            .first()
            .is_some_and(|(seat, _)| seat.1 == 0);
        let made = names(place.0) && names(place.2) && main && !near.strange && near.place == 0;
        let first = steps.next().is_none_or(|(next, ..)| place < next);
        (made && first).then_some(kind)
    }

    fn steps<'a, K>(
        &self,
        other: &Self,
        nodes: impl Iterator<Item = (K, &'a Interface)>,
    ) -> Vec<(Step, K, &'a Interface)> {
        let (given, wanted) = if self.input {
            (other, self)
        } else {
            (self, other)
        };
        if given.input == wanted.input || wanted.shape.takes(&given.shape) {
            return vec![];
        }
        let given = &Self {
            onward: Some(wanted.shape.clone()),
            ..given.clone()
        };
        let mut steps: Vec<_> = nodes
            .filter_map(|(kind, spec)| {
                let (into, port) = *given.seats(spec).first()?;
                let bound = spec.with_input(port, &given.shape);
                let (out, _) = *wanted.seats(bound.as_ref().unwrap_or(spec)).first()?;
                let mut needed = needs(spec).filter(|name| spec.inputs.contains_key(*name));
                let alone = needed.all(|name| name == port);
                let main = into.0.sure()
                    || (into.0.likely() || bound.is_some() && into.0 == Grade::Any) && into.1 == 0;
                let bare = leaves(&given.shape).into_iter().all(is_bare);
                let subject = !bare && into.1 == 0 && needs(spec).next().is_none();
                let takes = alone
                    && main
                    && (spec.role(port) != Role::Optional || subject && !given.is_media())
                    && (!given.is_media() || into.2 == 1);
                let first = spec.outputs.values().next()?;
                let makes = if wanted.is_media() {
                    out.0.likely() && (into.0.sure() || out.0.sure())
                } else {
                    !media(first) && (out.0.likely() || out.0 == Grade::Side && out.1 == 0)
                };
                (takes && makes).then_some(((into.0, into.2, out.0, into.1 + out.1), kind, spec))
            })
            .collect();
        steps.sort_by_key(|(place, ..)| *place);
        steps
    }

    fn fills(&self, spec: &Interface, port: &str) -> bool {
        let group = spec.groups.get(port).map(|group| &group.shape);
        let shape = suggested_input(spec, port).or(group);
        shape.is_some_and(|shape| seats(shape, &self.shape))
    }

    fn is_namesake(&self, other: &str, row: usize) -> bool {
        let Some(name) = &self.name else {
            return false;
        };
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        if let Some(own) = members(&self.shape).into_iter().find(|shape| media(shape)) {
            let [name, other] = [name.as_str(), other].map(|name| name.trim_end_matches(" map"));
            return same(name, other) && !kind(own).starts_with(&name.to_lowercase());
        }
        row == 0
            && leaves(&self.shape).into_iter().all(is_bare)
            && (same(name, other) || same(&plural(name), other) || same(name, &plural(other)))
    }

    fn onward(&self, spec: &Interface, port: &str, given: &Shape) -> Option<Fit> {
        let Some(on) = &self.onward else {
            return Some(Fit::Same);
        };
        let exits = spec.outputs.keys().zip(spec.fed(port, given));
        let exits = exits.filter(|(port, _)| !spec.covers(false, port));
        let exits = exits.filter(|(_, given)| on.connects(given));
        let exits = exits.map(|(_, given)| {
            if !on.takes(&given) {
                Fit::Could
            } else if on.rewrites(&given) {
                Fit::Turns
            } else if vague(on) || vague(&given) {
                Fit::Any
            } else {
                Fit::Same
            }
        });
        exits.min()
    }

    pub fn seats<'a>(&self, spec: &'a Interface) -> Vec<(Seat, &'a str)> {
        let rows = spec.inputs.keys().enumerate();
        let groups = spec.groups.iter().map(|(name, group)| (group.row, name));
        let open = |name| (spec.groups.get(name)).is_some_and(|group| group.shape.is_open());
        let mut needy = rows
            .chain(groups)
            .filter(|(_, name)| !self.input || !open(*name));
        let needy = needy.find(|(_, name)| spec.role(name) == Role::Required);
        let needy = needy.map(|(row, _)| row);
        let ports = if self.input {
            &spec.outputs
        } else {
            &spec.inputs
        };
        let more = spec.groups.iter().filter(|_| !self.input);
        let more = more.map(|(name, group)| (name, &group.shape));
        let mut seats: Vec<_> = (ports.iter().chain(more))
            .enumerate()
            .filter(|(_, (name, _))| !spec.covers(!self.input, name))
            .filter_map(|(row, (name, shape))| {
                let shape = if self.input {
                    shape
                } else {
                    spec.parameters.get(name).unwrap_or(shape)
                };
                let given = &self.shape;
                let fit = if self.input {
                    fit(given, shape)
                } else {
                    fit(shape, given)
                }?;
                let group = spec.groups.get(name).filter(|_| !self.input);
                let row = group.map_or(row, |group| group.row);
                let free = given.is_open()
                    && if self.input {
                        !vague(shape)
                    } else {
                        forms(shape, given).is_some()
                    };
                let fit = if free { Fit::Form } else { fit };
                let exit = self.onward(spec, name, given)?;
                let role = spec.role(name);
                let side = match needy {
                    _ if self.input => needy.is_some() || row > 0,
                    Some(needy) => role != Role::Required && row > needy,
                    None => role != Role::Optional || !self.is_media(),
                };
                let subject = needy.is_none() && row == 0;
                let other = spec.name(!self.input, name);
                let namesake = self.is_namesake(&other, row);
                let side = side && !(namesake || subject && matches!(fit, Fit::Each));
                let breadth = members(shape).len();
                let fit = match exit {
                    Fit::Same => fit,
                    exit => exit.max(fit),
                };
                let switches = leaves(given).iter().all(|kind| **kind == Shape::Boolean);
                let made = switches && matches!(fit, Fit::Same | Fit::Gathers);
                let grade = Grade::new(fit, side);
                let first = made || namesake && grade.sure();
                let away = [!first, !(grade.sure() || grade == Grade::Form)];
                let named =
                    !self.input && self.name.as_ref().is_some_and(|own| mentions(own, &other));
                let order = (away, grade, !named, row, breadth);
                Some((order, ((grade, row, breadth), name.as_str())))
            })
            .collect();
        seats.sort_by_key(|(order, _)| *order);
        seats.into_iter().map(|(_, seat)| seat).collect()
    }
}

fn kindred(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| kindred(a, b))
        }
        (Value::Null, _) => false,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

fn by_name(spec: &Interface, name: &str, value: &Value) -> Values {
    if spec.config.get(name).is_some_and(|own| kindred(own, value)) {
        return [(name.to_owned(), value.clone())].into_iter().collect();
    }
    if matches!(spec.outputs.get(name), Some(Shape::Vector { name: Some(kind), .. }) if kind == "color")
        && let Some(channels) = gemma::swatch(value)
        && channels
            .iter()
            .all(|(key, value)| spec.config.get(key).is_some_and(|own| kindred(own, value)))
    {
        return channels;
    }
    let alone = spec.groups.first().filter(|_| spec.groups.len() == 1);
    let (Some(items), Some((_, group))) = (value.as_array(), alone) else {
        return Values::default();
    };
    let row = matches!(group.shape, Shape::Number)
        && group.members.len() >= items.len()
        && items.iter().all(Value::is_number);
    if !row {
        return Values::default();
    }
    let members = group.members.iter().cloned();
    members.zip(items.iter().cloned()).collect()
}

impl Document {
    pub fn keep_value(&mut self, wire: &Connection) {
        let Endpoint { node: card, port } = &wire.from;
        let Some(to) = self.graph.end(&wire.to).cloned() else {
            return;
        };
        let find = |id: &str| self.graph.nodes.iter().find(|node| node.id == id);
        let specs = self.live.interfaces();
        let ends = (find(card), find(&to.node), specs.get(&to.node));
        let (Some(new), Some(old), Some(asked)) = ends else {
            return;
        };
        let value = old.config.get(&to.port).or(asked.config.get(&to.port));
        let Some(value) = value.filter(|value| !value.is_null()).cloned() else {
            return;
        };
        let Some(spec) = self.live.interfaces().get(card) else {
            return;
        };
        let picture = matches!(spec.outputs.get(port), Some(Shape::Texture));
        let mut values = by_name(spec, if picture { &to.port } else { port }, &value);
        values.retain(|key, _| new.saved(key).is_none());
        if !values.is_empty() {
            _ = self.set(card, values);
        }
    }

    pub fn plug(
        &mut self,
        wire: &WireSource,
        main: &str,
        cards: &[&str],
    ) -> Result<Connection, Refusal> {
        let mut specs = self.interfaces(&self.routes());
        let want = Want::of(wire, &specs).ok_or(NODE_GONE)?;
        specs.get(main).ok_or(NODE_GONE)?;
        for id in std::iter::once(main).chain(cards.iter().copied().filter(|id| *id != main)) {
            self.offer_ports(&mut specs, id);
        }
        let whole = Whole::of(&self.graph, &specs, main, cards);
        let mut last = Refusal::from("It has no port for this cable.");
        let before = self.graph.connections.clone();
        for end in whole.places(&want) {
            match self.join_among(wire.clone(), end.clone(), main, cards) {
                Ok(()) => {
                    let mut wires = self.graph.connections.iter();
                    let new = |to: &Connection| {
                        let own = if wire.from_input() { &to.from } else { &to.to };
                        own.node == end.node && !before.contains(to)
                    };
                    return wires.find(|to| new(to)).cloned().ok_or(last);
                }
                Err(refusal) => last = refusal,
            }
        }
        Err(last)
    }

    pub fn refusal(&mut self, wire: WireSource, end: Endpoint) -> Option<String> {
        let wire = match wire {
            WireSource::Insert(wire) => WireSource::Move(wire),
            wire => wire,
        };
        self.trying = true;
        let refused = self.join(wire, end).err();
        self.trying = false;
        refused.map(|why| why.text)
    }

    pub fn join(&mut self, wire: WireSource, end: Endpoint) -> Result<(), Refusal> {
        let card = end.node.clone();
        self.join_among(wire, end, &card, &[])
    }

    fn join_among(
        &mut self,
        wire: WireSource,
        end: Endpoint,
        main: &str,
        cards: &[&str],
    ) -> Result<(), Refusal> {
        match wire {
            WireSource::Output(from) => self.connect(from, end),
            WireSource::EmptyInput(to) => self.connect(end, to),
            WireSource::Move(wire) => self.rewire(wire, end),
            WireSource::Insert(wire) => {
                self.rewire(wire.clone(), end)?;
                let next = self.plug(&WireSource::EmptyInput(wire.to), main, cards)?;
                if next.late || !wire.late {
                    return Ok(());
                }
                let mut graph = self.graph.clone();
                let mut wires = graph.connections.iter_mut();
                wires.find(|to| **to == next).expect("a new cable").late = true;
                self.commit(graph)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fixture;
    use serde_json::{Value, json};

    fn want(shape: Value, input: bool) -> Want {
        let shape = serde_json::from_value(shape).unwrap();
        Want {
            shape,
            input,
            onward: None,
            name: None,
        }
    }

    fn node(inputs: Value, roles: Value, outputs: Value) -> Interface {
        let node = json!({ "config": {}, "inputs": inputs, "roles": roles, "outputs": outputs });
        serde_json::from_value(node).unwrap()
    }

    #[test]
    fn a_card_put_into_a_late_cable_leaves_the_part_behind_it_late() {
        let plus = "export default class { static test = 'in x:number; out y:number'; execute(rows) { return rows.map(({x}) => ({y:x})); } }";
        let mut engine = gemma::Engine::new().unwrap();
        engine.fixture("plus", plus).unwrap();
        let mut doc = Document::new(engine.live(&Graph::default()).unwrap());
        let [a, b, new] = [(); 3].map(|()| doc.add("plus").unwrap());
        let wire = |from: &String, to: &String, late| {
            let [from, to] = [(from, "y"), (to, "x")].map(|(node, port)| Endpoint {
                node: node.clone(),
                port: port.into(),
            });
            Connection {
                late,
                ..Connection::new(from, to)
            }
        };
        let mut graph = doc.graph.clone();
        graph.connections.push(wire(&a, &b, true));
        doc.commit(graph).unwrap();
        let wires = WireSource::Insert(wire(&a, &b, true));
        doc.plug(&wires, &new, &[]).unwrap();
        let expected = [wire(&a, &new, false), wire(&new, &b, true)];
        assert_eq!(doc.graph.connections[..], expected);
    }

    #[test]
    fn a_cable_prefers_the_port_that_is_made_for_it() {
        let color =
            json!({ "type": "vector", "length": 4, "items": {"type": "number"}, "name": "color" });
        let place = json!({ "type": "vector", "length": 3, "items": {"type": "number"} });
        let node = node(
            json!({ "all": {"type": "any"}, "size": {"type": "number"}, "at": place, "tint": color, "many": { "type": "array", "items": color } }),
            json!({ "size": "override", "tint": "override" }),
            json!({ "count": {"type": "number"}, "tint": color, "text": {"type": "string"} }),
        );
        let ports = |want: Want| -> Vec<&str> {
            let seats = want.seats(&node);
            seats.into_iter().map(|(_, port)| port).collect()
        };
        assert_eq!(
            ports(want(color, false)),
            ["many", "all", "tint", "at", "size"]
        );
        assert_eq!(ports(want(json!({"type": "number"}), false))[0], "all");
        assert_eq!(
            ports(want(json!({"type": "string"}), true)),
            ["text", "count"]
        );
        assert_eq!(ports(want(place, true)), ["tint"]);

        let [any, number, boolean] =
            ["any", "number", "boolean"].map(|kind| json!({ "type": kind }));
        let list = |items: &Value| json!({ "type": "array", "items": items });
        let (all, numbers) = (list(&any), list(&number));
        let line = json!({ "type": "vector", "items": {"type": "number"} });
        let either = json!({ "type": "union", "union": [line, all] });
        for (inputs, given, port) in [
            (json!({ "one": number, "all": any }), &number, "one"),
            (json!({ "all": all, "one": number }), &number, "one"),
            (json!({ "all": either, "one": number }), &number, "one"),
            (json!({ "one": number, "all": all }), &numbers, "all"),
            (json!({ "all": any, "one": boolean }), &boolean, "one"),
        ] {
            let node = self::node(inputs, json!({ "one": "override" }), json!({}));
            assert_eq!(want(given.clone(), false).seats(&node)[0].1, port);
        }

        let picture = json!({"type": "texture"});
        let inputs = json!({ "image": picture, "mask": picture, "map": picture });
        let node = self::node(inputs, json!({}), json!({}));
        for (name, port) in [
            ("Image", "image"),
            ("Mask map", "mask"),
            ("Motion map", "map"),
        ] {
            let name = Some(name.into());
            let want = want(picture.clone(), false);
            let seats = Want { name, ..want }.seats(&node);
            assert_eq!(seats[0].1, port);
        }
    }

    #[test]
    fn named_parameters_prefer_the_control_that_takes_the_cable() {
        let mut spec = node(
            json!({"gain":{"type":"one"},"mask":{"type":"one"}}),
            json!({}),
            json!({}),
        );
        spec.parameters =
            serde_json::from_value(json!({"gain":{"type":"number"},"mask":{"type":"texture"}}))
                .unwrap();
        for (kind, expected) in [("texture", "mask"), ("number", "gain")] {
            let cable = want(json!({"type":kind}), false);
            assert_eq!(cable.seats(&spec)[0].1, expected);
        }
    }

    #[test]
    fn a_cable_leaves_the_cables_of_a_ready_made_set_alone() {
        let picture = json!({"type": "texture"});
        let mut first = node(
            json!({ "image": picture }),
            json!({}),
            json!({ "whole": picture }),
        );
        first
            .labels
            .outputs
            .insert("whole".into(), "Whole frame".into());
        let last = node(
            json!({ "image": picture }),
            json!({}),
            json!({ "image": picture }),
        );
        let graph = json!({"nodes":{
            "last":{"kind":"a","inputs":{"image":"first.whole"}},
            "first":{"kind":"b"}
        }});
        let graph = serde_json::from_value(graph).unwrap();
        let specs = [("first", first), ("last", last)];
        let specs = specs.map(|(id, spec)| (id.to_owned(), spec.into()));
        let whole = Whole::of(&graph, &specs.into(), "last", &["first"]);
        let best = |input| whole.places(&want(picture.clone(), input))[0].node.as_str();
        assert_eq!([best(false), best(true)], ["first", "last"]);
        let frame = Want {
            name: Some("Frame".into()),
            ..want(picture, true)
        };
        assert_eq!(whole.places(&frame)[0].node, "last");
    }

    #[test]
    fn the_node_that_is_made_for_a_value_is_nearer_than_one_that_takes_it_too() {
        let nodes = [
            json!({ "a": {"type": "number"}, "b": {"type": "string"} }),
            json!({ "a": {"type": "number"}, "b": {"type": "number"} }),
            json!({ "a": { "type": "union", "union": [{"type": "string"}, {"type": "number"}] } }),
        ];
        let near = nodes.map(|inputs| {
            let node = node(inputs, json!({}), json!({ "out": {"type": "number"} }));
            want(json!({"type": "number"}), false)
                .near(&node)
                .unwrap()
                .1
        });
        assert!(near[1] < near[0] && near[0] < near[2]);
    }

    #[test]
    fn a_step_between_two_ports_takes_one_and_makes_the_other() {
        let nodes = [
            (
                "layout",
                json!({ "text": {"type": "string"}, "size": {"type": "number"} }),
                json!({ "size": "override" }),
                json!({ "at": {"type": "number"}, "letters": {"type": "boolean"} }),
            ),
            (
                "date",
                json!({ "day": {"type": "string"} }),
                json!({ "day": "override" }),
                json!({ "letters": {"type": "boolean"} }),
            ),
            (
                "count",
                json!({ "text": {"type": "string"} }),
                json!({}),
                json!({ "count": {"type": "number"} }),
            ),
            (
                "both",
                json!({ "text": {"type": "string"}, "more": {"type": "string"} }),
                json!({}),
                json!({ "letters": {"type": "boolean"} }),
            ),
            (
                "film",
                json!({ "file": {"type": "string"} }),
                json!({ "file": "override" }),
                json!({ "sound": {"type": "sound"}, "loud": {"type": "boolean"} }),
            ),
            (
                "has",
                json!({ "text": {"type": "string"} }),
                json!({}),
                json!({ "letters": {"type": "boolean"} }),
            ),
        ];
        let nodes =
            nodes.map(|(name, inputs, roles, outputs)| (name, node(inputs, roles, outputs)));
        let between = |from: Want, to: Want| {
            let nodes = nodes.iter().map(|(name, spec)| (*name, spec));
            from.between(&to, nodes).join(" ")
        };
        let text = || want(json!({"type": "string"}), false);
        let flag = || want(json!({"type": "boolean"}), true);
        assert_eq!(between(text(), flag()), "has layout date");
        assert_eq!(between(flag(), text()), "has layout date");
        assert_eq!(between(text(), want(json!({"type": "string"}), true)), "");
        assert_eq!(between(text(), want(json!({"type": "any"}), true)), "");
        let mut insert = text();
        insert.onward = Some(Shape::Texture);
        let grade = |output| {
            let spec = node(
                json!({"text":{"type":"string"}}),
                json!({}),
                json!({"image":output}),
            );
            insert.seats(&spec)[0].0.0
        };
        let image = json!({"type":"texture"});
        assert!(
            grade(image.clone()) < grade(json!({"type":"union","union":[image,{"type":"number"}]}))
        );
    }
}
