macro_rules! script {
    ($path:literal) => {{
        #[cfg(debug_assertions)]
        {
            static TEXT: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
                let path = concat!(env!("CARGO_MANIFEST_DIR"), "/", $path);
                std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
            });
            TEXT.as_str()
        }
        #[cfg(not(debug_assertions))]
        {
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $path))
        }
    }};
}

mod bun;
mod graph;
pub mod profiler;
pub mod project;
pub use project::Project;
mod runtime;
pub use bun::{
    Ahead, Basis, Interrupt, NumberEntry, Presenter, PreviewFrame, Scripts, bun_command,
};

use indexmap::IndexMap;

pub use graph::{
    Connection, DEFAULT_SIMULATION_HZ, Endpoint, Graph, GraphError, InputGroup, MAX_SIMULATION_HZ,
    Node, NodeGroup, Place, Routes,
};
pub use runtime::{
    CompiledGraph, DisplayFrame, Engine, Error, Housing, LiveGraph, MediaBuffer, Metadata, Picture,
    Progress, embedded_prelude, embedded_ui, ui_metrics, ui_source,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type Values = IndexMap<String, Value>;
pub type Ports = IndexMap<String, Shape>;
pub type Config = Values;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrayLength {
    #[serde(rename = "*")]
    Any,
    #[serde(untagged)]
    Fixed(u32),
    #[serde(untagged)]
    Symbol { dimension: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Shape {
    Any,
    Number,
    Boolean,
    String,
    #[serde(untagged)]
    Texture {
        texture: Texture,
    },
    #[serde(untagged)]
    Audio {
        audio: Audio,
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
    pub format: String,
    pub width: ArrayLength,
    pub height: ArrayLength,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Audio {
    pub channels: ArrayLength,
    pub sample_rate: ArrayLength,
    pub frames: ArrayLength,
}

pub(crate) type Dimensions = std::collections::BTreeMap<u32, u32>;

impl std::fmt::Display for ArrayLength {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Any => f.write_str("*"),
            Self::Fixed(n) => write!(f, "{n}"),
            Self::Symbol { dimension } => write!(f, "N{dimension}"),
        }
    }
}

impl ArrayLength {
    fn accepts(self, actual: Self, dims: &mut Dimensions) -> bool {
        match (self, actual) {
            (Self::Any, _) => true,
            (Self::Symbol { dimension }, Self::Fixed(n)) => {
                *dims.entry(dimension).or_insert(n) == n
            }
            (Self::Symbol { .. }, _) => true,
            _ => self == actual,
        }
    }
}

impl Shape {
    pub const NULL: Self = Self::Literal {
        literal: Literal::Null,
    };

    pub fn is_open(&self) -> bool {
        [Self::Any, Self::NULL].contains(self)
    }

    pub fn accepts(&self, output: &Shape) -> bool {
        let mut dims = Dimensions::new();
        if !self.clone().match_source(output, true, &mut dims) {
            return false;
        }
        dims.is_empty() || self.clone().match_source(output, true, &mut dims)
    }

    pub(crate) fn match_source(
        &mut self,
        output: &Shape,
        port: bool,
        dims: &mut Dimensions,
    ) -> bool {
        self.fit(output, port, true, dims)
    }

    fn fit(&mut self, output: &Shape, port: bool, gray: bool, dims: &mut Dimensions) -> bool {
        use Shape::*;
        match (&mut *self, output) {
            (Any, _) => true,
            (_, Union { union }) => {
                let mut common: Option<Dimensions> = None;
                let mut patterns = Vec::with_capacity(union.len());
                for member in union {
                    let mut branch = dims.clone();
                    let mut pattern = self.clone();
                    if !pattern.fit(member, port, gray, &mut branch) {
                        return false;
                    }
                    patterns.push(pattern);
                    if let Some(shared) = &mut common {
                        shared.retain(|k, v| branch.get(k) == Some(v));
                    } else {
                        common = Some(branch);
                    }
                }
                if let Some(shared) = common {
                    *dims = shared;
                }
                *self = Union { union: patterns };
                true
            }
            (Union { union }, _) => {
                for gray in [false, true].into_iter().take(1 + usize::from(gray)) {
                    for pattern in &*union {
                        let mut branch = dims.clone();
                        let mut pattern = pattern.clone();
                        if pattern.fit(output, port, gray, &mut branch) {
                            *dims = branch;
                            *self = pattern;
                            return true;
                        }
                    }
                }
                false
            }
            (
                _,
                Literal {
                    literal: crate::Literal::Null,
                },
            ) if port => true,
            (Texture { texture: a }, Texture { texture: b }) => {
                (a.format == b.format || gray && a.format == "rgba8" && b.format == "r8")
                    && a.width.accepts(b.width, dims)
                    && a.height.accepts(b.height, dims)
            }
            (Audio { audio: a }, Audio { audio: b }) => {
                a.channels.accepts(b.channels, dims)
                    && a.sample_rate.accepts(b.sample_rate, dims)
                    && a.frames.accepts(b.frames, dims)
            }
            (Mesh { mesh: a }, Mesh { mesh: b }) => a.iter_mut().all(|(k, v)| {
                b.get(k)
                    .is_some_and(|actual| v.fit(actual, false, gray, dims))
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
            ) => length.accepts(*produced, dims) && items.fit(elements, port, gray, dims),
            (Tuple { tuple }, Tuple { tuple: produced }) => {
                tuple.len() == produced.len()
                    && tuple
                        .iter_mut()
                        .zip(produced)
                        .all(|(input, output)| input.fit(output, false, gray, dims))
            }
            (Array { length, items, .. }, Tuple { tuple }) => {
                length.accepts(ArrayLength::Fixed(tuple.len() as u32), dims)
                    && tuple
                        .iter()
                        .all(|item| items.clone().fit(item, port, gray, dims))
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
                    && tuple
                        .iter_mut()
                        .all(|item| item.fit(items, false, gray, dims))
            }
            (
                Record { fields, .. },
                Record {
                    fields: produced, ..
                },
            ) => fields
                .iter_mut()
                .all(|(name, input)| match (input, produced.get(name)) {
                    (Optional { .. }, None) => true,
                    (Optional { optional }, Some(Optional { optional: actual })) => {
                        optional.fit(actual, false, gray, dims)
                    }
                    (Optional { optional }, Some(actual)) => {
                        optional.fit(actual, false, gray, dims)
                    }
                    (input, Some(actual)) => input.fit(actual, false, gray, dims),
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
    pub weights: Option<String>,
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
    #[serde(default)]
    pub inputs: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub outputs: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Interface {
    #[serde(skip)]
    pub retained_type: Option<Shape>,
    #[serde(skip)]
    pub spread: Vec<Vec<String>>,
    pub config: Values,
    #[serde(default)]
    pub locals: Values,
    #[serde(default)]
    pub input_components: Components,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub roles: std::collections::BTreeMap<String, Role>,
    #[serde(default)]
    pub labels: Labels,
    #[serde(default)]
    pub output_components: Components,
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
        let parts = if input {
            &self.input_components
        } else {
            &self.output_components
        };
        let part = port.rsplit_once('.');
        let part = part.and_then(|(whole, _)| parts.get_key_value(whole));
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
