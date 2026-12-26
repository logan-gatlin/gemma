use crate::{ArrayLength, Interface, Literal, Ports, Shape};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Turn {
    Flat,
    Number,
    Text,
}

impl Turn {
    const ALL: [Self; 3] = [Self::Flat, Self::Number, Self::Text];

    fn of(self, given: &Shape) -> Option<Shape> {
        use Shape::{Array, Boolean, Number, String, Union};
        let bare =
            |shape: &&Shape| matches!(shape, Boolean | Number | String | Shape::Literal { .. });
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
                Array {
                    vector: true,
                    length: ArrayLength::Fixed(3),
                    name: None,
                    items,
                    points,
                },
            ) => Array {
                vector: true,
                length: ArrayLength::Fixed(2),
                name: None,
                items: items.clone(),
                points: *points,
            },
            (
                _,
                Array {
                    vector: false,
                    length,
                    items,
                    points,
                    name,
                },
            ) => Array {
                vector: false,
                length: *length,
                items: Box::new(self.of(items)?),
                points: *points,
                name: name.clone(),
            },
            (_, Union { union }) => {
                let member = |shape| self.of(shape).or_else(|| Some(shape).filter(bare).cloned());
                let members: Option<Vec<_>> = union.iter().map(member).collect();
                one_of(members?)?
            }
            _ => return None,
        };
        Some(made)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Level {
    pub ports: Vec<String>,
    pub length: ArrayLength,
    pub vector: bool,
}

impl Level {
    fn add(&mut self, port: &str, length: ArrayLength, vector: bool) {
        self.vector &= vector;
        self.length = match (self.length, length) {
            _ if self.ports.is_empty() => length,
            (ArrayLength::Fixed(a), ArrayLength::Fixed(b)) if a != b => ArrayLength::Any,
            (ArrayLength::Fixed(_), _) => self.length,
            _ => length,
        };
        self.ports.push(port.to_owned());
    }

    fn collect(&self, item: Shape) -> Shape {
        Shape::Array {
            length: self.length,
            vector: self.vector && item == Shape::Number,
            points: false,
            name: None,
            items: Box::new(item),
        }
    }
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
    pub(crate) fn items(&self) -> Option<(ArrayLength, Self)> {
        match self {
            Self::Array { length, items, .. } => Some((*length, (**items).clone())),
            Self::Tuple { tuple } => {
                let length = ArrayLength::Fixed(tuple.len() as u32);
                Some((length, one_of(tuple.iter().cloned())?))
            }
            Self::Union { union } => {
                let lists = union.iter().filter(|member| **member != Self::NULL);
                let lists: Option<Vec<_>> = lists.map(Self::items).collect();
                let lists = lists?;
                let length = lists.first()?.0;
                let same = lists.iter().all(|(other, _)| *other == length);
                let items = one_of(lists.into_iter().map(|(_, item)| item))?;
                Some((if same { length } else { ArrayLength::Any }, items))
            }
            _ => None,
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

    pub fn rewrites(&self, output: &Self) -> bool {
        matches!(self.turned(output), Some((Turn::Number | Turn::Text, _)))
    }

    pub(crate) fn members(&self) -> Vec<Self> {
        match self {
            Self::Union { union } => union.iter().flat_map(Self::members).collect(),
            Self::Array {
                vector: false,
                name: None,
                items,
                ..
            } => {
                let with = |item| {
                    let mut list = self.clone();
                    if let Self::Array { items, .. } = &mut list {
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
            (
                Self::Array {
                    vector: false,
                    length,
                    items,
                    ..
                },
                _,
            ) => {
                let vector = matches!(output, Self::Array { vector: true, .. });
                length.accepts(ArrayLength::Fixed(1))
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
        Self::Array {
            length: ArrayLength::Fixed(1),
            vector: false,
            points: false,
            name: None,
            items: Box::new(self),
        }
    }

    pub fn count(&self) -> Option<usize> {
        match self.items().filter(|_| self.is_list())?.0 {
            ArrayLength::Fixed(length) => Some(length as usize),
            _ => None,
        }
    }

    pub fn is_list(&self) -> bool {
        match self {
            Self::Array { vector, .. } => !vector,
            Self::Union { union } => union.iter().any(Self::is_list),
            _ => false,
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
        let along = |port: &&String| declared[*port] == Shape::Any && given[*port].is_list();
        chosen.extend(ports.clone().filter(along));
        let mut level = Level {
            ports: Vec::new(),
            length: ArrayLength::Any,
            vector: true,
        };
        for port in chosen {
            let vector = !given[port].is_list();
            if let Some((length, item)) = given[port].items() {
                level.add(port, length, vector);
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
        let group = self.variadic.get(port).map(|group| &group.shape);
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
