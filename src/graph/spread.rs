use crate::shapes::{Length, holds};
use crate::{Interface, Literal, Ports, Shape};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Turn {
    Flat,
    Solid,
    Number,
    Text,
}

impl Turn {
    const ALL: [Self; 4] = [Self::Flat, Self::Solid, Self::Number, Self::Text];

    fn of(self, given: &Shape) -> Option<Shape> {
        use Shape::{Array, Boolean, Number, Points, String, Union, Vector};
        let made = match (self, given) {
            (
                Self::Number,
                Boolean
                | Shape::Literal {
                    literal: Literal::Boolean(_),
                },
            ) => Number,
            (
                Self::Text,
                Number
                | Shape::Literal {
                    literal: Literal::Number(_),
                },
            ) => String,
            (
                Self::Flat,
                Vector {
                    length: Some(3),
                    name: None,
                    ..
                },
            ) => Shape::vector(Some(2), None),
            (
                Self::Solid,
                Vector {
                    length: Some(4),
                    name: Some(_),
                    ..
                },
            ) => Shape::vector(Some(3), None),
            (_, Array { items, length }) => Shape::array(self.of(items)?, *length),
            (_, Points { items, length }) => Points {
                items: self.of(items)?.into(),
                length: *length,
            },
            (_, Union { union }) => {
                let kept = |shape: &Shape| self.leaves(shape).then(|| shape.clone());
                let member = |shape| self.of(shape).or_else(|| kept(shape));
                let members: Option<Vec<_>> = union.iter().map(member).collect();
                one_of(members?)?
            }
            _ => return None,
        };
        Some(made)
    }

    fn leaves(self, given: &Shape) -> bool {
        let cut = match self {
            Self::Flat => Some(3),
            Self::Solid => Some(4),
            _ => None,
        };
        let long = |length: Length| cut.is_none() || length.is_some() && length != cut;
        match given {
            Shape::Any | Shape::One => false,
            Shape::Vector { length, .. } => long(*length),
            Shape::Array { items, length } | Shape::Points { items, length } => {
                self.leaves(items) && (**items != Shape::Number || long(*length))
            }
            Shape::Union { union } => union.iter().all(|member| self.leaves(member)),
            _ => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Level {
    pub ports: Vec<String>,
    pub lengths: Vec<u32>,
    pub vector: bool,
}

impl Level {
    fn add(&mut self, port: &str, lengths: Vec<u32>, vector: bool) {
        self.vector &= vector;
        if self.lengths.is_empty() || self.ports.is_empty() {
            self.lengths = lengths;
        } else if !lengths.is_empty() {
            self.lengths.retain(|length| lengths.contains(length));
        }
        self.ports.push(port.to_owned());
    }

    fn collect(&self, item: Shape) -> Shape {
        if self.vector && item == Shape::Number {
            let lengths = self.lengths.iter();
            let vectors = lengths.map(|length| Shape::vector(Some(*length), None));
            return one_of(vectors).unwrap_or(Shape::vector(None, None));
        }
        Shape::array(item, one(&self.lengths))
    }
}

fn one(lengths: &[u32]) -> Length {
    Some(lengths)
        .filter(|lengths| lengths.len() == 1)?
        .first()
        .copied()
}

fn one_of(shapes: impl IntoIterator<Item = Shape>) -> Option<Shape> {
    let mut members: Vec<Shape> = Vec::new();
    for shape in shapes {
        if !members.contains(&shape) {
            members.push(shape);
        }
    }
    if members.len() > 1 {
        return Some(Shape::Union { union: members });
    }
    members.pop()
}

impl Shape {
    pub(crate) fn items(&self) -> Option<(Vec<u32>, Self)> {
        match self {
            Self::Union { union } => {
                let lists = union.iter().filter(|member| **member != Self::NULL);
                let lists: Option<Vec<_>> = lists.map(Self::items).collect();
                let lists = lists?;
                let known = lists.iter().all(|(lengths, _)| !lengths.is_empty());
                let mut lengths: Vec<u32> = lists.iter().flat_map(|(own, _)| own.clone()).collect();
                lengths.sort_unstable();
                lengths.dedup();
                let items = one_of(lists.into_iter().map(|(_, item)| item))?;
                Some((if known { lengths } else { Vec::new() }, items))
            }
            _ => {
                let (length, items) = self.list()?;
                Some((Vec::from_iter(length), items.clone()))
            }
        }
    }

    pub fn takes(&self, output: &Self) -> bool {
        self.holds(output) || self.turned(output).is_some()
    }

    fn holds(&self, output: &Self) -> bool {
        self.fits(output) || self.spreads(output)
    }

    pub(crate) fn turned(&self, output: &Self) -> Option<(Turn, Self)> {
        let ways = Turn::ALL.into_iter();
        let mut ways = ways.filter_map(|turn| Some((turn, turn.of(output)?)));
        let way = ways.find(|(_, made)| self.holds(made));
        way.filter(|_| !self.holds(output))
    }

    pub(super) fn narrowed(&self, other: &Self) -> Option<Self> {
        if self.sure_of(other) {
            return Some(other.clone());
        }
        let of = |list: &Self, item: &Self| match list {
            Self::Array { items, length } if !item.is_list() && items.sure_of(item) => {
                Some(Self::array(item.clone(), *length))
            }
            _ => None,
        };
        of(self, other).or_else(|| of(other, self))
    }

    pub fn rewrites(&self, output: &Self) -> bool {
        matches!(self.turned(output), Some((Turn::Number | Turn::Text, _)))
    }

    pub(crate) fn members(&self) -> Vec<Self> {
        match self {
            Self::Union { union } => union.iter().flat_map(Self::members).collect(),
            Self::Array { items, .. } | Self::Points { items, .. } => {
                let with = |item| {
                    let mut list = self.clone();
                    if let Self::Array { items, .. } | Self::Points { items, .. } = &mut list {
                        **items = item;
                    }
                    list
                };
                match &**items {
                    Self::Union { union } if union.contains(&Self::NULL) => vec![self.clone()],
                    items => items.members().into_iter().map(with).collect(),
                }
            }
            _ => vec![self.clone()],
        }
    }

    pub fn among(&self, wanted: &Self) -> Self {
        let members = self.members();
        let among = |fits: fn(&Self, &Self) -> bool| {
            let fitting = members.iter().filter(|member| fits(wanted, member));
            one_of(fitting.cloned())
        };
        let known = among(Self::holds).or_else(|| among(Self::takes));
        known.unwrap_or_else(|| self.clone())
    }

    fn spreads(&self, output: &Self) -> bool {
        self.accepts(output) || output.items().is_some_and(|(_, item)| self.spreads(&item))
    }

    pub(crate) fn wraps(&self, output: &Self) -> bool {
        match (self, output) {
            (_, Self::Union { union }) => {
                let mut members = union.iter().filter(|member| **member != Self::NULL);
                members.all(|member| self.wraps(member))
            }
            (Self::Union { union }, _) => {
                let whole = |member: &Self| member.accepts(output) && !member.wraps(output);
                union.iter().any(|member| member.wraps(output)) && !union.iter().any(whole)
            }
            (Self::Array { items, length } | Self::Points { items, length }, _) => {
                let vector = matches!(output, Self::Vector { .. });
                holds(*length, Some(1))
                    && items.accepts(output)
                    && (vector || !self.accepts(output))
            }
            _ => false,
        }
    }

    pub(super) fn fits(&self, output: &Self) -> bool {
        let fit = |shape: &Self| self.accepts(shape) || self.wraps(shape);
        fit(output) || matches!(output, Self::Union { union } if union.iter().all(fit))
    }

    pub(super) fn wrapped(self) -> Self {
        Self::array(self, Some(1))
    }

    pub fn count(&self) -> Option<usize> {
        let (lengths, _) = self.items().filter(|_| self.is_list())?;
        one(&lengths).map(|length| length as usize)
    }

    pub fn is_list(&self) -> bool {
        match self {
            Self::Union { union } => union.iter().any(Self::is_list),
            _ => self.item().is_some(),
        }
    }
}

pub(super) fn spread<'a>(
    ports: impl Iterator<Item = &'a String> + Clone,
    declared: &Ports,
    given: &mut Ports,
) -> Vec<Level> {
    let mut levels = Vec::new();
    loop {
        let apart = |port: &&String| {
            let (wanted, shape) = (&declared[*port], &given[*port]);
            let one = |(_, item): (_, Shape)| item != Shape::Any && wanted.accepts(&item);
            let one_by_one = shape.is_list() && *wanted != Shape::Any && !wanted.is_list();
            one_by_one && shape.items().is_some_and(one)
                || !wanted.accepts(shape) && wanted.spreads(shape)
        };
        let mut chosen: Vec<_> = ports.clone().filter(apart).collect();
        if chosen.is_empty() {
            return levels;
        }
        if chosen.iter().any(|port| given[*port].is_list()) {
            chosen.retain(|port| given[*port].is_list());
        }
        let mut level = Level {
            ports: Vec::new(),
            lengths: Vec::new(),
            vector: true,
        };
        for port in chosen {
            let vector = !given[port].is_list();
            if let Some((lengths, item)) = given[port].items() {
                level.add(port, lengths, vector);
                given[port] = item;
            }
        }
        levels.push(level);
    }
}

fn collected(shape: &Shape, levels: &[Level]) -> Shape {
    let levels = levels.iter().rev();
    levels.fold(shape.clone(), |shape, level| level.collect(shape))
}

impl Interface {
    pub(crate) fn collect(&mut self, levels: &[Level]) {
        self.spread = levels.iter().map(|level| level.ports.clone()).collect();
        for shape in self.outputs.values_mut() {
            *shape = collected(shape, levels);
        }
    }

    pub fn meant(&self, output: &str, given: &Shape, wanted: &Shape) -> Shape {
        if self.undecided.contains(output) {
            given.among(wanted)
        } else {
            given.clone()
        }
    }

    pub fn gives(&self, output: &str, wanted: &Shape) -> bool {
        let given = self.outputs.get(output);
        given.is_some_and(|given| wanted.takes(&self.meant(output, given, wanted)))
    }

    pub fn fed(&self, port: &str, given: &Shape) -> Vec<Shape> {
        let name = port.to_owned();
        let group = self.groups.get(port).map(|group| &group.shape);
        let wanted = self.inputs.get(port).or(group).unwrap_or(&Shape::Any);
        let turned = wanted.turned(given).map(|(_, made)| made);
        let given = turned.unwrap_or_else(|| given.clone());
        let declared = Ports::from([(name.clone(), wanted.clone())]);
        let mut item = Ports::from([(name.clone(), given)]);
        let levels = spread([&name].into_iter(), &declared, &mut item);
        let own = Some(&item[&name]).filter(|given| !given.is_open());
        let outputs = self.outputs.values().map(|shape| {
            let same = own.filter(|_| shape == wanted);
            collected(same.unwrap_or(shape), &levels)
        });
        outputs.collect()
    }
}
