mod clip;
mod desk;
mod edits;
mod kernel;
mod live;
mod mixer;
mod output;
#[cfg(test)]
mod tests;

pub use clip::{Recording, decode};
pub use live::Offline;
pub use output::{Session, click, end};

use serde::Deserialize;
use std::path::PathBuf;

pub type Sample = [f32; 2];
pub type Id = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Sine,
    Triangle,
    Saw,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pass {
    Low,
    High,
    Band,
    Notch,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Voice {
    Clip { file: PathBuf },
    Tone { tone: Tone },
    Mix { from: Vec<Id> },
    Product { from: Vec<Id> },
    Filter { pass: Pass, from: [Id; 1] },
    Echo { room: f64, from: [Id; 1] },
}

impl Voice {
    fn from(&self) -> &[Id] {
        match self {
            Self::Clip { .. } | Self::Tone { .. } => &[],
            Self::Mix { from } | Self::Product { from } => from,
            Self::Filter { from, .. } | Self::Echo { from, .. } => from,
        }
    }

    fn renews(&self, old: &Self) -> bool {
        match (self, old) {
            (Self::Mix { .. }, Self::Mix { .. }) | (Self::Product { .. }, Self::Product { .. }) => {
                false
            }
            (Self::Filter { pass: a, .. }, Self::Filter { pass: b, .. }) => a != b,
            (Self::Echo { room: a, .. }, Self::Echo { room: b, .. }) => a != b,
            _ => self != old,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Beat {
    pub tick: u64,
    pub afresh: bool,
    pub set: Vec<(Id, Voice, Vec<Option<f64>>)>,
    pub turn: Vec<(Id, usize, Option<f64>)>,
    pub drop: Vec<Id>,
    pub heard: Option<Vec<Id>>,
    pub tapped: Option<Vec<Id>>,
}
