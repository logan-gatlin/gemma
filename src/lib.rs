#[cfg(test)]
extern crate self as gemma;

mod bun;
pub mod devices;
mod graph;
#[cfg(all(test, target_os = "linux"))]
#[path = "../tests/meter.rs"]
mod meter;
#[cfg(test)]
#[path = "../tests/patience.rs"]
mod patience;
pub mod profiler;
pub mod project;
pub use project::{Project, SHIPPED};
mod runtime;
mod scripts;
pub mod sound;
pub mod words;
pub use bun::{
    Ahead, Basis, Interrupt, Presenter, PreviewFrame, Rooms, SHIPPED_CORE, Starved, bun_command,
    program,
};

use indexmap::IndexMap;

pub use graph::{
    Channel, Connection, DEFAULT_SIMULATION_HZ, Endpoint, Graph, GraphError, InputGroup, Lost,
    MAX_SIMULATION_HZ, Misfits, Node, NodeGroup, Place, RECEIVES, Routes, Settings, TRANSMITS,
    on_air,
};
pub use runtime::{
    CompiledGraph, DisplayFrame, Engine, Error, Feeds, LiveGraph, MediaBuffer, Metadata, Picture,
    Prepared, Progress, Rehearsal, Verdict, ui_metrics,
};
pub use scripts::{Code, Kit, Scripts, embedded_prelude, embedded_ui, ui_source};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type Values = IndexMap<String, Value>;
pub type Interfaces = std::collections::BTreeMap<String, std::sync::Arc<Interface>>;
pub type Ports = IndexMap<String, Shape>;
pub type Config = Values;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrayLength {
    #[serde(rename = "*")]
    Any,
    #[serde(untagged)]
    Fixed(u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Shape {
    Any,
    One,
    Number,
    Boolean,
    String,
    Sound,
    #[serde(untagged)]
    Texture {
        texture: Texture,
    },
    #[serde(untagged)]
    Mesh {
        mesh: Ports,
    },
    #[serde(untagged)]
    Array {
        length: ArrayLength,
        items: Box<Shape>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        vector: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        points: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    #[serde(untagged)]
    Record {
        fields: Ports,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    #[serde(untagged)]
    Tuple {
        tuple: Vec<Shape>,
    },
    #[serde(untagged)]
    Optional {
        optional: Box<Shape>,
    },
    #[serde(untagged)]
    Literal {
        literal: Literal,
    },
    #[serde(untagged)]
    Union {
        union: Vec<Shape>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Literal {
    Number(serde_json::Number),
    Boolean(bool),
    String(String),
    Null,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texture {
    pub width: ArrayLength,
    pub height: ArrayLength,
}

impl std::fmt::Display for ArrayLength {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Any => f.write_str("*"),
            Self::Fixed(n) => write!(f, "{n}"),
        }
    }
}

impl ArrayLength {
    fn accepts(self, actual: Self) -> bool {
        self == Self::Any || self == actual
    }
}

impl Shape {
    pub const NULL: Self = Self::Literal {
        literal: Literal::Null,
    };

    pub fn is_open(&self) -> bool {
        [Self::Any, Self::One, Self::NULL].contains(self)
    }

    pub fn accepts(&self, output: &Shape) -> bool {
        self.matches(output, true, true)
    }

    pub(crate) fn sure_of(&self, output: &Shape) -> bool {
        self.matches(output, true, false)
    }

    fn matches(&self, output: &Shape, port: bool, open: bool) -> bool {
        use Shape::*;
        match (self, output) {
            (Any, _) => true,
            (_, Any | One) => open,
            (One, _) => !output.is_list() || output.items().is_none(),
            (_, Union { union }) => union.iter().all(|member| self.matches(member, port, open)),
            (Union { union }, _) => union
                .iter()
                .any(|member| member.matches(output, port, open)),
            (
                _,
                Literal {
                    literal: crate::Literal::Null,
                },
            ) if port => true,
            (Texture { texture: a }, Texture { texture: b }) => {
                a.width.accepts(b.width) && a.height.accepts(b.height)
            }
            (Mesh { mesh: a }, Mesh { mesh: b }) => a.iter().all(|(k, v)| {
                b.get(k)
                    .is_some_and(|actual| v.matches(actual, false, open))
            }),

            (
                Number,
                Literal {
                    literal: crate::Literal::Number(_),
                },
            )
            | (
                Boolean,
                Literal {
                    literal: crate::Literal::Boolean(_),
                },
            )
            | (
                String,
                Literal {
                    literal: crate::Literal::String(_),
                },
            ) => true,
            (
                Array { length, items, .. },
                Array {
                    length: produced,
                    items: elements,
                    ..
                },
            ) => length.accepts(*produced) && items.matches(elements, port, open),
            (Tuple { tuple }, Tuple { tuple: produced }) => {
                tuple.len() == produced.len()
                    && tuple
                        .iter()
                        .zip(produced)
                        .all(|(input, output)| input.matches(output, false, open))
            }
            (Array { length, items, .. }, Tuple { tuple }) => {
                length.accepts(ArrayLength::Fixed(tuple.len() as u32))
                    && tuple.iter().all(|item| items.matches(item, port, open))
            }
            (
                Tuple { tuple },
                Array {
                    length: ArrayLength::Fixed(n),
                    items,
                    ..
                },
            ) => {
                tuple.len() == *n as usize
                    && tuple.iter().all(|item| item.matches(items, false, open))
            }
            (
                Record { fields, .. },
                Record {
                    fields: produced, ..
                },
            ) => fields
                .iter()
                .all(|(name, input)| match (input, produced.get(name)) {
                    (Optional { .. }, None) => true,
                    (Optional { optional }, Some(Optional { optional: actual })) => {
                        optional.matches(actual, false, open)
                    }
                    (Optional { optional }, Some(actual)) => optional.matches(actual, false, open),
                    (input, Some(actual)) => input.matches(actual, false, open),
                    (_, None) => false,
                }),
            _ => self == output,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variadic {
    pub shape: Shape,
    pub members: Vec<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub pinned: std::collections::BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min: usize,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

pub type InputGroups = IndexMap<String, Variadic>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Required,
    Override,
    Optional,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Labels {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub inputs: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub outputs: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Words {
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub inputs: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub outputs: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Interface {
    #[serde(skip)]
    pub kept: Ports,
    #[serde(skip)]
    pub spread: Vec<Vec<String>>,
    #[serde(skip)]
    pub misfits: Misfits,
    #[serde(skip)]
    pub gone: std::collections::BTreeSet<String>,
    pub config: Values,
    #[serde(default)]
    pub locals: Values,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub roles: std::collections::BTreeMap<String, Role>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub unused: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub labels: Labels,
    #[serde(default)]
    pub words: Words,
    pub inputs: Ports,
    #[serde(default)]
    pub variadic: InputGroups,
    pub outputs: Ports,
}

impl Interface {
    pub fn title<'a>(&'a self, kind: &'a str) -> &'a str {
        self.labels.title.as_deref().unwrap_or(kind)
    }

    pub fn removable(&self, name: &str) -> bool {
        self.variadic.values().any(|group| {
            group.pinned.contains(name)
                || group.items.is_some()
                    && group.members.len() > group.min
                    && group.members.iter().any(|n| n == name)
        })
    }

    pub fn told<'a>(&'a self, input: bool, port: &str) -> Option<&'a str> {
        let labels = if input {
            &self.labels.inputs
        } else {
            &self.labels.outputs
        };
        labels.get(port).map(String::as_str)
    }

    pub fn label<'a>(&'a self, input: bool, port: &'a str) -> &'a str {
        self.told(input, port).unwrap_or(match input {
            _ if !self.lost(input, port) => port,
            true => "Lost input",
            false => "Lost output",
        })
    }

    pub fn owner(&self, input: bool, port: &str) -> Option<&str> {
        let is_row = |prefix: &&String| {
            let number = port.strip_prefix(prefix.as_str());
            input && number.is_some_and(|number| number.parse::<u32>().is_ok())
        };
        self.variadic.keys().find(is_row).map(String::as_str)
    }

    pub fn name(&self, input: bool, port: &str) -> String {
        let label = self.label(input, port);
        let owner = self.owner(input, port);
        match owner
            .filter(|_| !self.lost(input, port))
            .map(|whole| self.label(input, whole))
        {
            Some(whole) if !label.starts_with(whole) => format!("{whole} {label}"),
            _ => label.to_owned(),
        }
    }

    pub fn words(&self, input: bool, port: &str) -> Option<&str> {
        let words = if input {
            &self.words.inputs
        } else {
            &self.words.outputs
        };
        let whole = || words.get(self.owner(input, port)?);
        words.get(port).or_else(whole).map(String::as_str)
    }

    pub fn tells(&self, has: impl Fn(&str) -> bool) -> bool {
        let sides = [&self.words.inputs, &self.words.outputs];
        let mut told = sides.into_iter().flat_map(|words| words.values());
        told.any(|text| has(text))
    }

    pub fn role(&self, input: &str) -> Role {
        self.roles.get(input).copied().unwrap_or_default()
    }
}
