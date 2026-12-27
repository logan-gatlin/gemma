#![cfg(target_family = "wasm")]
#![allow(dead_code, unused_imports)]

extern crate self as gemma;
extern crate self as gpui;

#[path = "../../../src/bun/mod.rs"]
mod bun;
mod devices;
mod editor;
#[path = "../../../src/graph/mod.rs"]
mod graph;
mod measure;
#[path = "../../../src/project.rs"]
mod project;
#[path = "../../../src/runtime.rs"]
mod runtime;
#[path = "../../../src/scripts.rs"]
mod scripts;
#[path = "../../../src/shapes.rs"]
mod shapes;
mod sheet;
mod sound;
mod stage;
#[path = "../../../src/words.rs"]
mod words;

use bun::*;
use graph::*;
use measure::*;
use runtime::*;
use scripts::*;
use shapes::*;
