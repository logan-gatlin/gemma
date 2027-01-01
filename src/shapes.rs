#[path = "shapes/native.rs"]
mod native;
pub(crate) use native::{captures, tuple_index};

use crate::graph::Misfits;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type Values = IndexMap<String, Value>;
pub type Interfaces = std::collections::BTreeMap<String, std::sync::Arc<Interface>>;
pub type Ports = IndexMap<String, Shape>;
pub type Config = Values;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct CodeError {
    pub message: String,
    pub place: Option<(usize, usize)>,
}

pub type Length = Option<u32>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Shape {
    Any,
    Undefined,
    Number,
    Boolean,
    String,
    Address,
    Sound,
    Texture,
    Date,
    Bigint,
    Buffer {
        shared: bool,
    },
    Typed {
        array: String,
        parts: Vec<Shape>,
    },
    Map {
        parts: Vec<Shape>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        readonly: bool,
    },
    Set {
        parts: Vec<Shape>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        readonly: bool,
    },
    Tuple {
        parts: Vec<Shape>,
        #[serde(skip_serializing_if = "Option::is_none")]
        rest: Option<usize>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        readonly: bool,
    },
    Template {
        texts: Vec<String>,
        parts: Vec<Shape>,
    },
    Recursive {
        id: usize,
        body: Box<Shape>,
    },
    Reference {
        id: usize,
    },
    Mesh {
        mesh: Ports,
    },
    Array {
        items: Box<Shape>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        length: Length,
    },
    #[serde(alias = "color")]
    Vector {
        items: Box<Shape>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        length: Length,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    Points {
        items: Box<Shape>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        length: Length,
    },
    #[serde(rename = "struct")]
    Record {
        fields: Ports,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<Box<Shape>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        word: Option<String>,
    },
    Optional {
        optional: Box<Shape>,
    },
    Literal {
        literal: Literal,
    },
    #[serde(alias = "choice")]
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

#[derive(Clone, Copy, PartialEq)]
enum Match {
    Suggested,
    Wired,
    Guaranteed,
    Pattern,
    Assignable,
    Possible,
}

impl Shape {
    pub const NULL: Self = Self::Literal {
        literal: Literal::Null,
    };

    pub fn is_open(&self) -> bool {
        matches!(self, Self::Any | Self::Undefined)
    }

    pub fn nullish(&self) -> bool {
        matches!(self, Self::Undefined | &Self::NULL)
    }

    pub fn is_picture(&self) -> bool {
        match self {
            Self::Texture { .. } => true,
            Self::Union { union } => {
                union.iter().any(Self::is_picture)
                    && union.iter().all(|s| s.nullish() || s.is_picture())
            }
            _ => false,
        }
    }

    pub fn may_be_picture(&self) -> bool {
        match self {
            Self::Any | Self::Texture { .. } => true,
            Self::Union { union } => union.iter().any(Self::may_be_picture),
            _ => false,
        }
    }

    pub fn array(items: Self, length: Length) -> Self {
        Self::Array {
            items: items.into(),
            length,
        }
    }

    pub fn vector(length: Length, name: Option<String>) -> Self {
        Self::Vector {
            items: Self::Number.into(),
            length,
            name,
        }
    }

    pub fn list(&self) -> Option<(Length, &Self)> {
        match self {
            Self::Array { items, length }
            | Self::Vector { items, length, .. }
            | Self::Points { items, length } => Some((*length, items)),
            _ => None,
        }
    }

    pub fn item(&self) -> Option<&Self> {
        match self {
            Self::Array { items, .. } | Self::Points { items, .. } => Some(items),
            _ => None,
        }
    }

    pub fn accepts(&self, output: &Shape) -> bool {
        self.matches(output, true, Match::Suggested)
    }

    pub(crate) fn accepts_item(&self, output: &Shape) -> bool {
        self.matches(output, false, Match::Suggested)
    }

    pub(crate) fn wired(&self, output: &Shape) -> bool {
        self.matches(output, true, Match::Wired)
    }

    pub(crate) fn sure_of(&self, output: &Shape) -> bool {
        self.matches(output, true, Match::Guaranteed)
    }

    pub(crate) fn extends(&self, target: &Self) -> bool {
        target.matches(self, false, Match::Assignable)
    }

    pub(crate) fn fits_pattern(&self, pattern: &Self) -> bool {
        pattern.matches(self, false, Match::Pattern)
    }

    pub(crate) fn may_extend(&self, target: &Self) -> bool {
        target.matches(self, false, Match::Possible)
    }

    pub fn is_color(&self) -> bool {
        match self {
            Self::Optional { optional } => optional.is_color(),
            Self::Vector { name, .. } => name.as_deref() == Some("color"),
            _ => false,
        }
    }

    pub(crate) fn fill_colors(&self, given: &mut Shape) {
        use Shape::*;
        match (self, given) {
            (_, Union { union }) => {
                for part in union {
                    self.fill_colors(part);
                }
            }
            (Union { union }, actual) => {
                if !self.sure_of(actual)
                    && let Some(kind) = union.iter().find(|kind| kind.accepts(actual))
                {
                    kind.fill_colors(actual);
                }
            }
            (Optional { optional }, Optional { optional: part }) => optional.fill_colors(part),
            (Optional { optional }, part) => optional.fill_colors(part),
            (
                Record { fields, index, .. },
                Record {
                    fields: parts,
                    index: other,
                    ..
                },
            ) => {
                for (key, part) in parts {
                    if let Some(want) = fields.get(key).or(index.as_deref()) {
                        want.fill_colors(part);
                    }
                }
                if let (Some(want), Some(part)) = (index, other) {
                    want.fill_colors(part);
                }
            }
            (
                Array { items, .. } | Points { items, .. },
                Array { items: part, .. } | Points { items: part, .. },
            ) => items.fill_colors(part),
            (
                Vector {
                    name: Some(name), ..
                },
                actual,
            ) if name == "color" && matches!(actual.list(), Some((Some(3), _))) => {
                *actual = self.clone();
            }
            _ => {}
        }
    }

    fn matches(&self, output: &Shape, port: bool, rule: Match) -> bool {
        self.matches_in(output, port, rule, &[])
    }

    fn matches_in(
        &self,
        output: &Shape,
        port: bool,
        rule: Match,
        trail: &[(&Shape, &Shape)],
    ) -> bool {
        use Shape::*;
        match (self, output) {
            (Any, _) => true,
            (_, Any) => matches!(rule, Match::Suggested | Match::Wired | Match::Possible),
            (Recursive { .. } | Reference { .. }, _) | (_, Recursive { .. } | Reference { .. }) => {
                self.recursive_match(output, port, rule, trail)
            }
            (_, Union { union }) => union
                .iter()
                .all(|member| self.matches_in(member, port, rule, trail)),
            (Union { union }, _) => union
                .iter()
                .any(|member| member.matches_in(output, port, rule, trail)),
            (_, Undefined) if port => true,
            (String | Address, Template { .. }) => true,
            (Template { texts, parts }, _) => native::template(texts, parts, output, rule),
            (Tuple { .. }, _) | (_, Tuple { .. }) => native::tuple(self, output, rule, trail),
            (
                Map { parts, readonly },
                Map {
                    parts: given,
                    readonly: frozen,
                },
            )
            | (
                Set { parts, readonly },
                Set {
                    parts: given,
                    readonly: frozen,
                },
            ) => {
                (*readonly || !frozen)
                    && parts
                        .iter()
                        .zip(given)
                        .all(|(a, b)| a.matches_in(b, false, rule, trail))
            }
            (
                Typed { array, parts },
                Typed {
                    array: other,
                    parts: given,
                },
            ) => {
                array == other
                    && parts
                        .iter()
                        .zip(given)
                        .all(|(a, b)| a.matches_in(b, false, rule, trail))
            }
            (Mesh { mesh: a }, Mesh { mesh: b }) => a.iter().all(|(k, v)| {
                b.get(k).map_or(rule == Match::Wired, |actual| {
                    v.matches_in(actual, false, rule, trail)
                })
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
                String | Address,
                String
                | Address
                | Literal {
                    literal: crate::Literal::String(_),
                },
            ) => true,
            (
                Record { fields, index, .. },
                Record {
                    fields: produced,
                    index: other,
                    ..
                },
            ) => {
                index.as_ref().is_none_or(|item| {
                    other
                        .as_ref()
                        .is_none_or(|part| item.matches_in(part, false, rule, trail))
                        && produced.iter().all(|(name, part)| {
                            fields.contains_key(name) || item.matches_in(part, false, rule, trail)
                        })
                }) && fields
                    .iter()
                    .all(|(name, input)| match (input, produced.get(name)) {
                        (Optional { .. }, None) => true,
                        (Optional { optional }, Some(Optional { optional: actual })) => {
                            optional.matches_in(actual, true, rule, trail)
                        }
                        (Optional { optional }, Some(actual)) => {
                            optional.matches_in(actual, true, rule, trail)
                        }
                        (_, None | Some(Optional { .. })) => false,
                        (input, Some(actual)) => input.matches_in(actual, false, rule, trail),
                    })
            }
            _ => match (self.list(), output.list()) {
                (Some((length, items)), Some((produced, given))) => {
                    let strict =
                        matches!(rule, Match::Pattern | Match::Assignable | Match::Possible);
                    if strict {
                        match (self, output) {
                            (Array { .. }, Array { .. }) | (Points { .. }, Points { .. }) => {}
                            (Array { .. }, Vector { .. }) if rule != Match::Pattern => {}
                            (Vector { name: a, .. }, Vector { name: b, .. }) if a == b => {}
                            _ => return false,
                        }
                    }
                    let rgb = matches!(rule, Match::Suggested | Match::Wired)
                        && produced == Some(3)
                        && matches!(self, Vector { name: Some(name), .. } if name == "color");
                    let points = matches!(self, Points { .. }) && !strict;
                    if !points
                        && rule == Match::Guaranteed
                        && matches!(output, Points { .. })
                        && !items.matches_in(&Self::NULL, false, rule, trail)
                    {
                        return false;
                    }
                    let fits = |part: &Shape| {
                        points && *part == Self::NULL || items.matches_in(part, false, rule, trail)
                    };
                    (rgb || holds(length, produced))
                        && match given {
                            Union { union } => union.iter().all(fits),
                            _ => fits(given),
                        }
                }
                _ => self == output,
            },
        }
    }
}

pub(crate) fn holds(wanted: Length, given: Length) -> bool {
    wanted.is_none() || wanted == given
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortGroup {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<String>,
    pub shape: Shape,
    pub members: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub row: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min: usize,
    #[serde(default)]
    pub role: Role,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

pub type InputGroups = IndexMap<String, PortGroup>;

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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileRole {
    File,
    Folder,
    Target,
    Model,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileSlot {
    pub key: String,
    pub at: String,
    pub role: FileRole,
    pub fed: bool,
    pub endings: Vec<String>,
}

impl FileSlot {
    pub fn accepts(&self, path: &std::path::Path) -> bool {
        let ending = path.extension().and_then(|ext| ext.to_str());
        self.role != FileRole::Folder
            && (self.endings.is_empty()
                || ending
                    .is_some_and(|ext| self.endings.iter().any(|e| e.eq_ignore_ascii_case(ext))))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SlotView {
    pub rack: bool,
    pub offers: Ports,
    pub wants: Ports,
    pub items: Vec<crate::Binding>,
    pub errors: IndexMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Interface {
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub slots: IndexMap<String, SlotView>,
    #[serde(skip)]
    pub signature: std::sync::Arc<crate::signatures::NodeSignature>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<Vec<Shape>>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub args: Values,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub values: Values,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub channels: IndexMap<String, bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub speakers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileSlot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wgsl: Vec<(String, String)>,
    #[serde(default, skip_serializing)]
    pub written: Values,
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
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub stray: std::collections::BTreeSet<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub vacant: std::collections::BTreeSet<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub refused: std::collections::BTreeMap<String, Refused>,
    #[serde(default)]
    pub labels: Labels,
    #[serde(default)]
    pub words: Words,
    pub inputs: Ports,
    #[serde(default, skip_serializing)]
    pub parameters: Ports,
    #[serde(default)]
    pub groups: InputGroups,
    #[serde(
        default,
        rename = "outputGroups",
        skip_serializing_if = "IndexMap::is_empty"
    )]
    pub output_groups: InputGroups,
    pub outputs: Ports,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Refused {
    pub message: String,
    pub value: Value,
}

impl Interface {
    pub fn written(&self, setting: &str) -> Option<&Value> {
        let refused = self.refused.get(setting).map(|refused| &refused.value);
        refused.or_else(|| self.config.get(setting))
    }

    pub fn write(&mut self, values: Values) {
        self.refused
            .retain(|setting, _| !values.contains_key(setting));
        self.config.extend(values);
    }

    pub fn title<'a>(&'a self, kind: &'a str) -> &'a str {
        self.labels.title.as_deref().unwrap_or(kind)
    }

    pub fn holds(&self, input: &str) -> bool {
        self.locals.contains_key(input)
    }

    pub fn covers(&self, input: bool, port: &str) -> bool {
        match input {
            true => self.unused.contains(port) || self.stray.contains(port),
            false => self.gone.contains(port),
        }
    }

    pub fn removable(&self, name: &str) -> bool {
        self.groups
            .values()
            .any(|group| group.members.len() > group.min && group.members.iter().any(|n| n == name))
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
        let is_row = |prefix: &&String| {
            let number = port.strip_prefix(prefix.as_str());
            number.is_some_and(|number| number.parse::<u32>().is_ok())
        };
        let groups = if input {
            &self.groups
        } else {
            &self.output_groups
        };
        groups
            .keys()
            .chain(groups.values().flat_map(|group| &group.beside))
            .find(is_row)
            .map(String::as_str)
    }

    pub fn name(&self, input: bool, port: &str) -> String {
        let label = self.label(input, port);
        let owner = self.owner(input, port);
        match owner.map(|whole| self.label(input, whole)) {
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
        let group = || self.groups.get(input).map(|group| group.role);
        self.roles
            .get(input)
            .copied()
            .or_else(group)
            .unwrap_or_default()
    }
}
