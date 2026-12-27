use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub type Sample = [f32; 2];
pub type Id = u32;
pub type Beat = Value;
pub const FILM: u32 = 48_000;

pub struct Offline {
    pub sound: Vec<Sample>,
}

impl Offline {
    pub fn new(_: u32, _: u32) -> Self {
        Self { sound: vec![] }
    }

    pub fn listen(&mut self, _: &Beat) -> Vec<(Id, Vec<Sample>)> {
        vec![]
    }

    pub fn run(&mut self, _: u64) -> Vec<(Id, Vec<Sample>)> {
        vec![]
    }
}

pub struct Recording;

impl Recording {
    pub fn open(_: &Path) -> Result<Arc<Self>, String> {
        Err("There are no files here.".into())
    }
}

#[derive(Deserialize, Serialize)]
pub struct Fact {
    file: PathBuf,
    turn: u32,
    error: Option<String>,
}

impl Fact {
    pub fn new(file: &Path, turn: u32, opened: &Result<Arc<Recording>, String>) -> Self {
        Self {
            file: file.to_owned(),
            turn,
            error: opened.as_ref().err().cloned(),
        }
    }
}

#[derive(Default)]
pub struct Scout;

impl Scout {
    pub fn look(&mut self, _: Vec<(PathBuf, bool)>) {}

    pub fn news(&self) -> Vec<Fact> {
        vec![]
    }
}
