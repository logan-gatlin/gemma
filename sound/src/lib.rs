mod clip;
mod desk;
mod devices;
mod fit;
mod kernel;
mod live;
mod matroska;
#[cfg(all(test, target_os = "linux"))]
#[path = "../../tests/meter.rs"]
mod meter;
mod mic;
mod mixer;
mod opus;
mod output;
mod room;
mod scout;
#[cfg(test)]
mod tests;
mod warm;

pub use clip::{Recording, decode};
pub use desk::Book;
pub use devices::devices;
pub use live::Offline;
pub use output::{Session, click, end};
pub use scout::{Fact, Scout};

use serde::Deserialize;
use std::{collections::BTreeMap, path::PathBuf};

pub type Sample = [f32; 2];
pub type Id = u32;
pub const FILM: u32 = 48_000;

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
    Clip { file: PathBuf, turn: u32 },
    Tone { tone: Tone },
    Noise {},
    Input { device: String },
    Mix { from: Vec<Id> },
    Product { from: Vec<Id> },
    Filter { pass: Pass, from: [Id; 1] },
    Echo { longest: f64, from: [Id; 1] },
    Room { from: [Id; 1] },
    Pan { from: [Id; 1] },
}

impl Voice {
    fn from(&self) -> &[Id] {
        match self {
            Self::Clip { .. } | Self::Tone { .. } | Self::Noise {} | Self::Input { .. } => &[],
            Self::Mix { from } | Self::Product { from } => from,
            Self::Filter { from, .. }
            | Self::Echo { from, .. }
            | Self::Room { from }
            | Self::Pan { from } => from,
        }
    }

    fn renews(&self, old: &Self) -> bool {
        match (self, old) {
            (Self::Mix { .. }, Self::Mix { .. })
            | (Self::Product { .. }, Self::Product { .. })
            | (Self::Room { .. }, Self::Room { .. })
            | (Self::Pan { .. }, Self::Pan { .. }) => false,
            (Self::Filter { pass: a, .. }, Self::Filter { pass: b, .. }) => a != b,
            (Self::Echo { longest: a, .. }, Self::Echo { longest: b, .. }) => a != b,
            _ => self != old,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Beat {
    pub tick: u64,
    pub time: f64,
    pub afresh: bool,
    pub set: Vec<(Id, Voice, Vec<Option<f64>>)>,
    pub turn: Vec<(Id, usize, Option<f64>)>,
    pub drop: Vec<Id>,
    pub heard: Option<BTreeMap<String, Vec<Id>>>,
    pub tapped: Option<Vec<Id>>,
}
