use crate::{Interface, Shape};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Turn {
    Flat,
    Solid,
    Number,
    Text,
    Choose {
        union: Vec<Shape>,
        ways: Vec<Option<Turn>>,
    },
    Each(Box<Turn>),
}

impl Turn {
    fn rewrites(&self) -> bool {
        match self {
            Self::Number | Self::Text => true,
            Self::Flat | Self::Solid => false,
            Self::Choose { ways, .. } => ways.iter().flatten().any(Self::rewrites),
            Self::Each(turn) => turn.rewrites(),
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
    pub fn can_wire(&self, output: &Self) -> bool {
        self.takes(output) || self.wired(output)
    }

    pub(super) fn meets(&self, output: &Self, sized: bool) -> bool {
        use Shape::*;
        match (self, output) {
            _ if self.can_wire(output) => true,
            (Any | Recursive { .. } | Reference { .. }, _)
            | (_, Any | Recursive { .. } | Reference { .. }) => true,
            (Optional { optional }, _) => optional.meets(output, sized),
            (_, Optional { optional }) => self.meets(optional, sized),
            (Union { union }, _) => union.iter().any(|part| part.meets(output, sized)),
            (_, Union { union }) => union.iter().any(|part| self.meets(part, sized)),
            (Tuple { .. }, _) => matches!(output, Tuple { .. }) || output.list().is_some(),
            (_, Tuple { .. }) => self.list().is_some(),
            (Record { fields, .. }, Record { fields: given, .. }) => fields
                .iter()
                .all(|(key, part)| given.get(key).is_none_or(|given| part.meets(given, sized))),
            _ => match (self.list(), output.list()) {
                (Some((length, part)), Some((count, given))) => {
                    (length.is_none() || count.is_none() && !sized || length == count)
                        && part.meets(given, sized)
                }
                _ => false,
            },
        }
    }

    pub fn takes(&self, output: &Self) -> bool {
        self.accepts(output) || self.conversion(output).is_some()
    }

    pub(crate) fn turned(&self, output: &Self) -> Option<(Turn, Self)> {
        if self.accepts(output) {
            return None;
        }
        self.conversion(output)
    }

    fn conversion(&self, output: &Self) -> Option<(Turn, Self)> {
        use Shape::*;
        let (turn, made) = match output {
            Union { union } => {
                let (ways, made): (_, Vec<_>) = union
                    .iter()
                    .map(|part| match self.turned(part) {
                        Some((turn, shape)) => (Some(turn), shape),
                        None => (None, part.clone()),
                    })
                    .unzip();
                (
                    Turn::Choose {
                        union: union.clone(),
                        ways,
                    },
                    one_of(made)?,
                )
            }
            Boolean
            | Literal {
                literal: crate::Literal::Boolean(_),
            } => (Turn::Number, Number),
            Number
            | Literal {
                literal: crate::Literal::Number(_),
            } => (Turn::Text, String),
            Vector {
                length: Some(3),
                name: None,
                ..
            } => (Turn::Flat, Self::vector(Some(2), None)),
            Vector {
                length: Some(4),
                name: Some(_),
                ..
            } => (Turn::Solid, Self::vector(Some(3), None)),
            Array { items, length } | Points { items, length } => {
                if let Union { union } = self {
                    return union.iter().find_map(|part| part.turned(output));
                }
                let (_, wanted) = self.list()?;
                let (turn, item) = wanted.turned(items)?;
                let turn = match turn {
                    Turn::Choose { .. } | Turn::Each(_) => Turn::Each(Box::new(turn)),
                    _ => turn,
                };
                let made = match output {
                    Points { .. } => Points {
                        items: item.into(),
                        length: *length,
                    },
                    _ => Self::array(item, *length),
                };
                (turn, made)
            }
            _ => return None,
        };
        self.accepts(&made).then_some((turn, made))
    }

    pub(super) fn arrive(&self, given: &Self) -> Self {
        self.turned(given)
            .map_or_else(|| given.clone(), |(_, made)| made)
    }

    pub(super) fn narrowed(&self, other: &Self) -> Option<Self> {
        if self.sure_of(other) {
            return Some(other.clone());
        }
        if other.sure_of(self) {
            return None;
        }
        let (Self::Union { union: a }, Self::Union { union: b }) = (self, other) else {
            return None;
        };
        let left = a.iter().filter(|part| other.takes(part));
        let right = b.iter().filter(|part| self.takes(part));
        one_of(left.chain(right).cloned())
    }

    pub fn rewrites(&self, output: &Self) -> bool {
        self.turned(output).is_some_and(|(turn, _)| turn.rewrites())
    }

    pub fn count(&self) -> Option<usize> {
        match self {
            Self::Union { union } => {
                let mut sizes = union.iter().filter(|s| !s.nullish()).map(Self::count);
                let first = sizes.next()??;
                sizes.all(|size| size == Some(first)).then_some(first)
            }
            Self::Recursive { body, .. } => body.count(),
            Self::Array { length, .. } | Self::Points { length, .. } => length.map(|n| n as usize),
            _ => None,
        }
    }

    pub fn is_list(&self) -> bool {
        match self {
            Self::Recursive { body, .. } => body.is_list(),
            Self::Union { union } => union.iter().any(Self::is_list),
            _ => self.item().is_some(),
        }
    }
}

impl Interface {
    pub fn gives(&self, output: &str, wanted: &Shape) -> bool {
        self.outputs
            .get(output)
            .is_some_and(|given| wanted.takes(given))
    }

    pub fn fed(&self, port: &str, given: &Shape) -> Vec<Shape> {
        if let Some(spec) = self.with_input(port, given) {
            return spec.outputs.into_values().collect();
        }
        self.outputs.values().cloned().collect()
    }
}
