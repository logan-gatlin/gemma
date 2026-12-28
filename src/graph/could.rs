use std::collections::{BTreeMap, BTreeSet};

use super::{
    InputShapes, Step, extent,
    spread::{Level, collected},
};
use crate::{Could, Interface, Interfaces, Ports, Shape, shapes::Length};

pub(crate) const FREE: u32 = u32::MAX;
const FEW: [u32; 4] = [1, 2, 3, 4];
const MANY: u32 = 16;
const PARTS: usize = 8192;
const MOST: usize = 512;
const MORE: &str = "…";

type Levels = Vec<Level>;

#[derive(Clone)]
struct Arriving {
    levels: Vec<Levels>,
    items: Vec<Shape>,
}

#[derive(Default)]
pub(crate) struct Open {
    pub ways: BTreeMap<String, Vec<Ports>>,
    levels: Vec<Levels>,
}

fn few<T: PartialEq>(items: impl IntoIterator<Item = T>) -> Option<Vec<T>> {
    let mut found = vec![];
    for (at, item) in items.into_iter().enumerate() {
        if at == 16 * MOST || found.len() > MOST {
            return None;
        }
        if !found.contains(&item) {
            found.push(item);
        }
    }
    Some(found)
}

fn covers(length: Length, other: Length) -> bool {
    length == other || length == Some(FREE)
}

fn together(levels: &Levels, more: &Levels) -> Levels {
    let lists = |levels: &Levels| levels.iter().filter(|level| !level.vector).count();
    let (ours, theirs) = (lists(levels), lists(more));
    let mut all = levels[..ours].to_vec();
    for (at, level) in more[..theirs].iter().enumerate() {
        match all.get_mut(at) {
            Some(known) => known.join(level),
            None => all.push(level.clone()),
        }
    }
    let last = [&levels[ours..], &more[theirs..]].concat().into_iter();
    all.extend(last.reduce(|mut known, level| {
        known.join(&level);
        known
    }));
    all
}

impl Shape {
    fn parts(&mut self) -> Option<&mut Ports> {
        match self {
            Self::Record { fields: parts, .. } | Self::Mesh { mesh: parts } => Some(parts),
            _ => None,
        }
    }

    fn free(items: Self) -> Self {
        Self::array(items, Some(FREE))
    }

    fn lengths<'a>(&'a mut self, found: &mut Vec<&'a mut Length>) {
        match self {
            Self::Array { items, length }
            | Self::Vector { items, length, .. }
            | Self::Points { items, length } => {
                found.push(length);
                items.lengths(found);
            }
            Self::Record { fields: parts, .. } | Self::Mesh { mesh: parts } => {
                parts.values_mut().for_each(|part| part.lengths(found));
            }
            Self::Union { union } => union.iter_mut().for_each(|kind| kind.lengths(found)),
            Self::Optional { optional } => optional.lengths(found),
            _ => {}
        }
    }

    fn sized(&self, size: impl Fn(usize, Length) -> Length) -> Self {
        let mut made = self.clone();
        let mut lengths = vec![];
        made.lengths(&mut lengths);
        for (at, length) in lengths.into_iter().enumerate() {
            *length = size(at, *length);
        }
        made
    }

    fn sizes(&self) -> Vec<Length> {
        let mut own = self.clone();
        let mut lengths = vec![];
        own.lengths(&mut lengths);
        lengths.into_iter().map(|length| *length).collect()
    }

    fn known(&self) -> Self {
        self.sized(|_, length| length.filter(|length| *length != FREE))
    }

    fn covers(&self, other: &Self) -> bool {
        self == other
            || match (self, other) {
                (Self::Any, _) => true,
                (
                    Self::Array { items, length },
                    Self::Array {
                        items: others,
                        length: other,
                    },
                )
                | (
                    Self::Points { items, length },
                    Self::Points {
                        items: others,
                        length: other,
                    },
                ) => covers(*length, *other) && items.covers(others),
                (
                    Self::Vector { length, name, .. },
                    Self::Vector {
                        length: other,
                        name: others,
                        ..
                    },
                ) => name == others && covers(*length, *other),
                (
                    Self::Record { fields, name, .. },
                    Self::Record {
                        fields: parts,
                        name: other,
                        ..
                    },
                ) => {
                    let mut fields = fields.iter();
                    name == other
                        && fields.len() == parts.len()
                        && fields.all(|(name, field)| {
                            parts.get(name).is_some_and(|part| field.covers(part))
                        })
                }
                (Self::Union { union }, Self::Union { union: others }) => {
                    let mut pairs = union.iter().zip(others);
                    union.len() == others.len() && pairs.all(|(kind, other)| kind.covers(other))
                }
                (Self::Optional { optional }, Self::Optional { optional: other }) => {
                    optional.covers(other)
                }
                _ => false,
            }
    }

    fn opened(self) -> Self {
        match self {
            Self::Union { union } if union.contains(&Self::Any) => Self::Any,
            Self::Array { items, length } => Self::array(items.opened(), length),
            kind => kind,
        }
    }

    fn kinds(&self) -> Vec<Self> {
        let basics = || {
            let plain = [Self::Any, Self::Number, Self::Boolean, Self::String];
            let media = [Self::Texture, Self::Sound];
            let record = Self::Record {
                fields: Ports::new(),
                name: None,
                word: None,
            };
            let color = Self::vector(Some(4), Some("color".into()));
            let vectors = [2, 3, 4].map(|length| Self::vector(Some(length), None));
            let all = plain.into_iter().chain(media).chain(vectors);
            all.chain([color, record, Self::free(Self::Any)]).collect()
        };
        let sized = |length: Length| length.or(Some(FREE));
        match self {
            Self::Any | Self::One => basics(),
            Self::Union { union } => {
                if union
                    .iter()
                    .all(|kind| matches!(kind, Self::Literal { .. }))
                {
                    return vec![self.clone()];
                }
                union.iter().flat_map(Self::kinds).collect()
            }
            Self::Optional { optional } => optional.kinds(),
            Self::Vector { length, name, .. } => vec![Self::vector(sized(*length), name.clone())],
            Self::Array { items, length } => {
                let list = |item: Self| match (&**items, &item) {
                    (Self::Any, item) if *item != Self::Any => Self::array(item.clone(), *length),
                    _ => Self::array(item, sized(*length)),
                };
                items.kinds().into_iter().map(list).collect()
            }
            Self::Points { items, length } => vec![Self::Points {
                items: items.clone(),
                length: sized(*length),
            }],
            Self::Record { .. } | Self::Mesh { .. } => {
                let mut more = self.clone();
                if let Some(parts) = more.parts() {
                    parts.insert(MORE.into(), Self::Number);
                }
                vec![more]
            }
            _ => vec![self.clone()],
        }
    }

    fn tried(&self) -> Vec<Self> {
        let sizes = self.sizes().into_iter().enumerate();
        let free = sizes.filter(|(_, length)| *length == Some(FREE));
        let free: Vec<_> = free.map(|(at, _)| at).collect();
        if free.is_empty() {
            return vec![self.clone()];
        }
        let with = |size: &dyn Fn(usize) -> Length| {
            self.sized(|at, length| {
                let free = free.iter().position(|free| *free == at);
                free.map_or(length, size)
            })
        };
        let same = |length: u32| with(&|_| Some(length));
        let mut core = self;
        while let Some(items) = core.item() {
            core = items;
        }
        match core {
            Self::Vector {
                length: Some(FREE), ..
            } => return [2, 3, 4].map(same).into(),
            Self::Any | Self::Number => {}
            _ => return [MANY, 2 * MANY].map(same).into(),
        }
        let long = |at: usize| Some(MANY + at as u32);
        let mut all = vec![with(&|_| None), with(&long)];
        all.extend(FEW.map(same));
        if free.len() > 1 {
            let one = (0..free.len()).flat_map(|level| FEW.map(|few| (level, few)));
            all.extend(
                one.map(|(level, few)| with(&|at| if at == level { Some(few) } else { long(at) })),
            );
        }
        all
    }

    fn comes_apart(&self) -> bool {
        match self {
            Self::Any => false,
            Self::Union { union } => union.iter().all(Self::comes_apart),
            Self::Optional { optional } => optional.comes_apart(),
            _ => self.item().is_none_or(Self::comes_apart),
        }
    }

    fn single(&self) -> bool {
        match self {
            Self::Any | Self::One | Self::Array { .. } | Self::Points { .. } => false,
            Self::Union { union } => union.iter().all(Self::single),
            Self::Optional { optional } => optional.single(),
            _ => true,
        }
    }

    fn loose(&self) -> bool {
        match self {
            Self::Array { items, length }
            | Self::Vector { items, length, .. }
            | Self::Points { items, length } => *length == Some(FREE) || items.loose(),
            Self::Record { fields: parts, .. } | Self::Mesh { mesh: parts } => {
                parts.contains_key(MORE) || parts.values().any(Self::loose)
            }
            Self::Union { union } => union.iter().any(Self::loose),
            Self::Optional { optional } => optional.loose(),
            _ => false,
        }
    }

    fn nests(self, depth: usize) -> Vec<Self> {
        let mut all = vec![self];
        for at in 0..depth {
            all.push(Self::free(all[at].clone()));
        }
        all
    }

    fn gathers(&self, item: &Self) -> Option<Self> {
        match self {
            Self::Union { union } => union.iter().find_map(|member| member.gathers(item)),
            Self::Vector { length, .. } if *item == Self::Number => {
                Some(Self::vector(*length, None))
            }
            _ => {
                let (length, items) = self.list()?;
                let own = Some(item.among(items)).filter(|item| items.takes(item));
                Some(Self::array(own.or_else(|| items.gathers(item))?, length))
            }
        }
    }

    fn filled(&self, wanted: &Self) -> Self {
        let mut made = self.clone();
        match wanted {
            Self::Optional { optional } => return self.filled(optional),
            Self::Union { union } => {
                let mut ways = union.iter().map(|kind| self.filled(kind));
                return ways.find(|kind| wanted.takes(kind)).unwrap_or(made);
            }
            Self::Record { fields: parts, .. } | Self::Mesh { mesh: parts } => {
                let Some(own) = made.parts() else {
                    return made;
                };
                let more = own.shift_remove(MORE).is_some();
                for (name, part) in parts {
                    if let Some(known) = own.get_mut(name) {
                        *known = known.filled(part);
                    } else if more {
                        own.insert(name.clone(), part.clone());
                    }
                }
            }
            _ => {
                if let Self::Array { items, length }
                | Self::Vector { items, length, .. }
                | Self::Points { items, length } = &mut made
                    && let Some((size, inner)) = wanted.list()
                {
                    *length = size.filter(|_| *length == Some(FREE)).or(*length);
                    **items = items.filled(inner);
                }
            }
        }
        made
    }

    fn fitted(&self, wanted: &Self) -> Vec<Self> {
        let mut all = vec![self.clone()];
        if !self.loose() {
            return all;
        }
        for wanted in wanted.members() {
            let mut wanted = Some(&wanted);
            while let Some(kind) = wanted {
                let made = self.filled(kind);
                if !all.contains(&made) {
                    all.push(made);
                }
                wanted = kind.list().map(|(_, items)| items);
            }
        }
        if let Self::Array { items, length } = self {
            let inner = items.fitted(wanted).into_iter();
            all.extend(inner.map(|items| Self::array(items, *length)));
        }
        all
    }
}

fn widest<T>(items: impl IntoIterator<Item = T>, covers: impl Fn(&T, &T) -> bool) -> Vec<T> {
    let mut all: Vec<T> = vec![];
    for item in items {
        if !all.iter().any(|known| covers(known, &item)) {
            all.retain(|known| !covers(&item, known));
            all.push(item);
        }
    }
    all
}

fn above(levels: &Levels, others: &Levels) -> bool {
    let mut pairs = levels.iter().zip(others);
    levels.len() == others.len()
        && pairs.all(|(level, other)| {
            level.vector == other.vector
                && (level.lengths == [FREE] || level.lengths == other.lengths)
        })
}

fn merged(kinds: impl IntoIterator<Item = Shape>) -> Vec<Shape> {
    let mut alike: Vec<(Shape, Vec<Shape>)> = vec![];
    let kinds = widest(kinds.into_iter().map(Shape::opened), Shape::covers);
    if kinds.len() < 2 {
        return kinds;
    }
    for kind in kinds {
        let plain = kind.sized(|_, _| None);
        match alike.iter_mut().find(|(known, _)| *known == plain) {
            Some((_, kinds)) => kinds.push(kind),
            None => alike.push((plain, vec![kind])),
        }
    }
    let kinds = alike.into_iter().flat_map(|(_, mut kinds)| {
        let mut sizes: Vec<BTreeSet<u32>> = vec![];
        for kind in &kinds {
            let own = kind.sizes();
            sizes.resize(own.len(), BTreeSet::new());
            let sizes = sizes.iter_mut().zip(own);
            sizes.for_each(|(sizes, own)| sizes.extend(own));
        }
        let free = |at: usize| {
            let sizes = &sizes[at];
            sizes.contains(&FREE)
                || sizes.contains(&MANY) && (sizes.contains(&1) || sizes.contains(&(2 * MANY)))
        };
        for kind in &mut kinds {
            *kind = kind.sized(|at, length| if free(at) { Some(FREE) } else { length });
        }
        kinds
    });
    let kinds = widest(kinds, Shape::covers);
    let known = |kind: &Shape| kinds.iter().any(|known| known.covers(kind));
    let whole = |kind: &&Shape| match kind {
        Shape::Union { union } => !union.iter().all(known),
        _ => true,
    };
    kinds.iter().filter(whole).cloned().collect()
}

impl Could {
    pub(super) fn anything() -> Self {
        Self {
            kinds: vec![Shape::Any],
            lists: false,
        }
    }

    pub fn meant(&self, given: &Shape, wanted: &Shape) -> Shape {
        if wanted.takes(given) {
            return given.clone();
        }
        let fits = |kind: &Shape| wanted.takes(kind);
        let kinds = [given].into_iter().chain(&self.kinds);
        let kinds = kinds.flat_map(|kind| kind.fitted(wanted));
        let mut known = kinds.clone().map(|kind| kind.among(wanted));
        let known = known.find(fits).or_else(|| {
            if !self.lists {
                return None;
            }
            kinds.filter_map(|kind| wanted.gathers(&kind)).find(fits)
        });
        known.map_or_else(|| given.clone(), |kind| kind.known())
    }

    fn arriving(
        &self,
        given: &Shape,
        wanted: &Shape,
        depth: usize,
        typed: bool,
    ) -> Option<Arriving> {
        let all = [given].into_iter().chain(&self.kinds);
        let (open, own): (Vec<_>, Vec<_>) = all.partition(|kind| **kind == Shape::Any);
        let lists = self.lists || !open.is_empty() && wanted.comes_apart();
        let depth = if lists { depth } else { 0 };
        let single = wanted.single();
        let nested = |kind: Shape| {
            let vector =
                (depth > 0 && kind == Shape::Number).then(|| Shape::vector(Some(FREE), None));
            let kinds = [kind].into_iter().chain(vector);
            kinds.flat_map(move |kind| kind.nests(if single { 0 } else { depth }))
        };
        let expand = |kind: &Shape| match kind {
            Shape::Array { .. } if !kind.comes_apart() => kind.kinds(),
            _ => vec![kind.clone()],
        };
        let own = own.into_iter().flat_map(expand).flat_map(nested);
        let own = own.flat_map(|kind| kind.fitted(wanted));
        let mut blank = open.first().map_or_else(Vec::new, |_| wanted.kinds());
        if single && !typed {
            blank.sort_by_key(|kind| *kind != Shape::Number);
            blank.truncate(1);
        }
        let blank = blank.into_iter().flat_map(nested);
        let all = few(blank.chain(own))?;
        let kinds = few(all.iter().map(|kind| kind.among(wanted)))?;
        let kinds = kinds.iter().filter(|kind| wanted.takes(kind));
        let (levels, items): (Vec<_>, Vec<_>) = kinds.map(|kind| wanted.arrive(kind)).unzip();
        let items = items.into_iter().filter(|_| typed).flat_map(|item| {
            if wanted.wraps(&item) {
                vec![item.wrapped()]
            } else if wanted.sure_of(&item) {
                vec![item]
            } else {
                wanted.kinds()
            }
        });
        let levels = levels.iter().flat_map(|levels| {
            let outer = |count| vec![Level::free(); count];
            let all = 0..=if single { depth } else { 0 };
            all.map(move |count| [outer(count), levels.clone()].concat())
        });
        Some(Arriving {
            items: few(items)?,
            levels: few(levels)?,
        })
    }
}

impl Open {
    fn feed(&mut self, mut arriving: Arriving) -> Option<Vec<Shape>> {
        for level in arriving.levels.iter_mut().flatten() {
            level.ports.clear();
        }
        let more = widest(arriving.levels, above);
        if !more.is_empty() {
            let known = self.levels.iter();
            let all = known.flat_map(|known| more.iter().map(|more| together(known, more)));
            self.levels = widest(few(all)?, above);
        }
        few(arriving.items.iter().flat_map(Shape::tried))
    }

    pub fn is_any(&self) -> bool {
        self.levels.is_empty()
    }

    pub fn could(
        &self,
        own: &Ports,
        given: &Ports,
        found: Option<&Found>,
    ) -> BTreeMap<String, Could> {
        let could = own.iter().filter_map(|(port, shape)| {
            let given = &given[port];
            let could = found.map_or_else(
                || Some(Could::anything()),
                |found| {
                    let found = found.get(port).map_or(&[][..], Vec::as_slice);
                    let open = found.iter().any(|kind| kind != shape);
                    self.of(given, merged(found.iter().chain([shape]).cloned()), open)
                },
            );
            Some((port.clone(), could?))
        });
        could.collect()
    }

    fn of(&self, given: &Shape, found: Vec<Shape>, open: bool) -> Option<Could> {
        let single = self.levels.contains(&vec![]);
        let (nested, ways): (Vec<_>, Vec<_>) = self.levels.iter().partition(|levels| {
            single && !levels.is_empty() && levels.iter().all(|level| *level == Level::free())
        });
        let ways = ways.into_iter();
        let made = ways.flat_map(|levels| found.iter().map(|kind| collected(kind, levels)));
        let Some(made) = few(made) else {
            return Some(Could::anything());
        };
        let nested = !nested.is_empty();
        let open = open || nested || made.iter().any(|kind| kind != given);
        let mut kinds = merged(made);
        let known: Vec<_> = kinds.iter().chain([given]).cloned().collect();
        let list = |kind: &Shape, sized: bool| {
            let free = |length: Length| length == Some(FREE) || sized && kind.item().is_some();
            let item = kind.list().filter(|(length, _)| free(*length));
            item.is_some_and(|(_, item)| known.iter().any(|kind| kind.covers(item)))
        };
        let lists = nested || kinds.iter().any(|kind| list(kind, false));
        kinds.retain(|kind| (kind != given || *kind == Shape::Any) && !list(kind, lists));
        if extent(kinds.iter()).0 > PARTS {
            return Some(Could::anything());
        }
        open.then_some(Could { kinds, lists })
    }
}

pub(crate) type Found = BTreeMap<String, Vec<Shape>>;

impl Step<'_> {
    pub fn open(
        &self,
        spec: &Interface,
        inputs: &InputShapes,
        upstream: &Interfaces,
    ) -> Option<Open> {
        self.ways(spec, inputs, upstream).map_or_else(
            || Some(Open::default()),
            |(open, undecided)| undecided.then_some(open),
        )
    }

    fn ways(
        &self,
        spec: &Interface,
        inputs: &InputShapes,
        upstream: &Interfaces,
    ) -> Option<(Open, bool)> {
        let depth = 1 + inputs.levels.iter().filter(|level| !level.vector).count();
        let anything = Could::anything();
        let typed = !spec.deciding.is_empty();
        let mut blank: Vec<(&Shape, _)> = vec![];
        let mut nothing = |wanted| {
            if !blank.iter().any(|(known, _)| *known == wanted) {
                blank.push((wanted, anything.arriving(&Shape::Any, wanted, depth, typed)));
            }
            let arriving = blank.iter().find(|(known, _)| *known == wanted);
            arriving.and_then(|(_, arriving)| arriving.clone())
        };
        let mut undecided = false;
        let mut open = Open {
            levels: vec![vec![]],
            ..Open::default()
        };
        for (port, wanted) in &spec.inputs {
            if spec.covers(true, port) {
                continue;
            }
            let possible = inputs.possible.get(port).unwrap_or(wanted);
            let arriving = match self.sources.get(port) {
                None => nothing(possible)?,
                Some(from) => {
                    let Some(source) = upstream.get(&from.node) else {
                        continue;
                    };
                    let given = source.outputs.get(&from.port);
                    let Some((could, given)) = source.could.get(&from.port).zip(given) else {
                        let (levels, _) = wanted.arrive(&inputs.given[port]);
                        open.feed(Arriving {
                            levels: vec![levels],
                            items: vec![],
                        })?;
                        continue;
                    };
                    could.arriving(given, possible, depth, typed)?
                }
            };
            undecided = true;
            let kinds = open.feed(arriving)?.into_iter();
            if typed {
                let ways = kinds.map(|kind| Ports::from([(port.clone(), kind)]));
                open.ways.insert(port.clone(), ways.collect());
            }
        }
        for (name, group) in &spec.groups {
            if spec.unused.contains(name) {
                continue;
            }
            undecided = true;
            let kinds = open.feed(nothing(&group.shape)?)?;
            if !typed {
                continue;
            }
            let rows = group.members.iter();
            let rows = rows.filter_map(|member| member.strip_prefix(name.as_str())?.parse().ok());
            let next = rows.max().map_or(0, |last: u32| last + 1);
            let more = |count: u32, kind: &Shape| {
                let rows = next..next + count;
                let rows = rows.map(|row| (format!("{name}{row}"), kind.clone()));
                rows.collect::<Ports>()
            };
            let counts = (2..=5).flat_map(|count| Some(more(count, kinds.first()?)));
            let ways = kinds.iter().map(|kind| more(1, kind)).chain(counts);
            open.ways.insert(name.clone(), ways.collect());
        }
        if let Some(air) = self
            .air
            .as_ref()
            .filter(|air| spec.deciding.contains(air.address()))
        {
            let source = self.broadcast.as_ref().and_then(|from| {
                let source = upstream.get(&from.node)?;
                Some((
                    source.outputs.get(&from.port)?,
                    source.could.get(&from.port),
                ))
            });
            let kinds = match (source, air.said()) {
                (Some((_, None)), _) => return Some((open, undecided)),
                (_, Some(said)) => vec![said.clone(), Shape::free(said.clone())],
                (None, _) => Shape::Any.kinds(),
                (Some((given, Some(could))), _) => {
                    could.arriving(given, &Shape::Any, depth, true)?.items
                }
            };
            undecided = true;
            let address = air.address();
            let kinds = few(kinds.iter().flat_map(Shape::tried))?.into_iter();
            let ways = kinds.map(|kind| Ports::from([(address.to_owned(), kind)]));
            open.ways.insert(address.to_owned(), ways.collect());
        }
        Some((open, undecided))
    }
}
