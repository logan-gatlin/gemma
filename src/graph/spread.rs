use crate::{ArrayLength, Interface, Ports, Shape};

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
    fn items(&self) -> Option<(ArrayLength, Self)> {
        match self {
            Self::Array { length, items, .. } => {
                let length = match length {
                    ArrayLength::Symbol { .. } => ArrayLength::Any,
                    known => *known,
                };
                Some((length, (**items).clone()))
            }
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
        self.accepts(output) || output.items().is_some_and(|(_, item)| self.takes(&item))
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
            let one = |(_, item): (_, Shape)| wanted.accepts(&item);
            let one_by_one = shape.is_list() && *wanted != Shape::Any && !wanted.is_list();
            one_by_one && shape.items().is_some_and(one)
                || !wanted.accepts(shape) && wanted.takes(shape)
        };
        let mut chosen: Vec<_> = ports.clone().filter(apart).collect();
        if chosen.is_empty() {
            return levels;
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

impl Interface {
    pub(crate) fn collect(&mut self, levels: &[Level]) {
        self.spread = levels.iter().map(|level| level.ports.clone()).collect();
        for shape in self.outputs.values_mut() {
            for level in levels.iter().rev() {
                *shape = level.collect(shape.clone());
            }
        }
    }

    pub(crate) fn output_of_one(&self, port: &str) -> Option<Shape> {
        let mut shape = self.outputs.get(port)?.clone();
        for _ in &self.spread {
            shape = shape.items()?.1;
        }
        Some(shape)
    }
}
