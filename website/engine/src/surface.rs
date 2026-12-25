use serde::{
    Deserialize, Deserializer,
    de::{DeserializeOwned, Error},
};
use serde_json::value::RawValue;
use std::{cell::RefCell, collections::HashMap, sync::Arc};

pub type Parts = Arc<HashMap<u32, Arc<RawValue>>>;
pub type Root = Arc<Primitive>;

thread_local! {
    static PARTS: RefCell<Parts> = RefCell::default();
}

pub fn read<T: DeserializeOwned>(face: &str, parts: &Parts) -> Result<T, String> {
    PARTS.set(parts.clone());
    serde_json::from_str(face).map_err(|error| error.to_string())
}

fn root<'de, D: Deserializer<'de>>(d: D) -> Result<Root, D::Error> {
    let number = u32::deserialize(d)?;
    let part = PARTS.with_borrow(|parts| parts.get(&number).cloned());
    part.map_or_else(
        || Ok(Arc::default()),
        |part| serde_json::from_str(part.get()).map_err(D::Error::custom),
    )
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct Surface {
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub grow: bool,
    #[serde(default)]
    pub unused: bool,
    pub binding: Option<String>,
    pub label: Option<String>,
    #[serde(deserialize_with = "root")]
    pub root: Root,
}

#[derive(Default, Deserialize, PartialEq)]
pub struct Primitive {
    #[serde(default)]
    pub anchors: Vec<Anchor>,
    #[serde(default)]
    pub children: Vec<Self>,
}

impl Primitive {
    pub fn visit(&self, f: &mut impl FnMut(&Self)) {
        f(self);
        for child in &self.children {
            child.visit(f);
        }
    }

    pub fn has_anchors(&self) -> bool {
        !self.anchors.is_empty() || self.children.iter().any(Self::has_anchors)
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        self == other
    }
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct Anchor {
    pub input: Option<String>,
    pub output: Option<String>,
    pub at: Option<f32>,
}

impl Anchor {
    pub fn same_place(&self, other: &Self) -> bool {
        self.input == other.input && self.output == other.output && self.at == other.at
    }
}
