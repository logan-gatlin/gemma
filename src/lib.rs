mod bun;
pub mod devices;
mod graph;
#[cfg(test)]
#[path = "../tests/patience.rs"]
mod patience;
pub mod profiler;
pub mod project;
pub use project::Project;
mod runtime;
mod scripts;
pub mod sound;
pub mod words;
pub use bun::{
    Ahead, Basis, Interrupt, Presenter, PreviewFrame, SHIPPED_CORE, bun_command, carry_bun,
};

use indexmap::IndexMap;

pub use graph::{
    Connection, DEFAULT_SIMULATION_HZ, Endpoint, Graph, GraphError, InputGroup, MAX_SIMULATION_HZ,
    Node, NodeGroup, Place, Routes, Settings,
};
pub use runtime::{
    CompiledGraph, DisplayFrame, Engine, Error, Housing, LiveGraph, MediaBuffer, Metadata, Picture,
    Progress, Reel, Verdict, ui_metrics,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PinnedInput {
    Open,
    Connected,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variadic {
    pub shape: Shape,
    pub members: Vec<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub pinned: std::collections::BTreeMap<String, PinnedInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min: usize,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

pub type InputGroups = IndexMap<String, Variadic>;
pub type Components = IndexMap<String, Vec<String>>;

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
pub struct Interface {
    #[serde(skip)]
    pub kept: Ports,
    #[serde(skip)]
    pub spread: Vec<Vec<String>>,
    pub config: Values,
    #[serde(default)]
    pub locals: Values,
    #[serde(default)]
    pub components: Components,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub roles: std::collections::BTreeMap<String, Role>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub unused: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub labels: Labels,
    pub inputs: Ports,
    #[serde(default)]
    pub variadic: InputGroups,
    pub outputs: Ports,
}

impl Interface {
    pub fn removable_item(&self, name: &str) -> bool {
        self.variadic.values().any(|group| {
            group.items.is_some()
                && group.members.len() > group.min
                && group.members.iter().any(|n| n == name)
        })
    }

    pub fn label<'a>(&'a self, input: bool, port: &'a str) -> &'a str {
        let labels = if input {
            &self.labels.inputs
        } else {
            &self.labels.outputs
        };
        labels.get(port).map_or(port, String::as_str)
    }

    pub fn owner(&self, input: bool, port: &str) -> Option<&str> {
        let part = port.rsplit_once('.').filter(|_| input);
        let part = part.and_then(|(whole, _)| self.components.get_key_value(whole));
        let is_row = |prefix: &&String| {
            let number = port.strip_prefix(prefix.as_str());
            input && number.is_some_and(|number| number.parse::<u32>().is_ok())
        };
        let owner = part.map(|(whole, _)| whole);
        let owner = owner.or_else(|| self.variadic.keys().find(is_row));
        owner.map(String::as_str)
    }

    pub fn name(&self, input: bool, port: &str) -> String {
        let label = self.label(input, port);
        match self
            .owner(input, port)
            .map(|whole| self.label(input, whole))
        {
            Some(whole) if !label.starts_with(whole) => format!("{whole} {label}"),
            _ => label.to_owned(),
        }
    }

    pub fn role(&self, input: &str) -> Role {
        self.roles.get(input).copied().unwrap_or_default()
    }

    pub fn pinned_input(&self, name: &str) -> Option<PinnedInput> {
        self.variadic
            .values()
            .find_map(|group| group.pinned.get(name).copied())
    }
}
