use gemma::Role;
use serde::Deserialize;
use std::sync::Arc;

#[derive(Clone, Deserialize, PartialEq)]
pub struct Surface {
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub grow: bool,
    #[serde(default)]
    pub unused: bool,
    pub binding: Option<String>,
    pub root: Arc<Primitive>,
}

#[derive(Deserialize, PartialEq)]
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
    pub role: Option<Role>,
}

impl Anchor {
    pub fn same_place(&self, other: &Self) -> bool {
        self.input == other.input && self.output == other.output && self.at == other.at
    }
}
