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
pub use gemma_shared::profiler;
pub mod project;
pub use project::{Project, SHIPPED, libraries};
mod runtime;
mod scripts;
mod shapes;
pub use gemma_sound as sound;
pub mod words;
pub use bun::{
    Ahead, Basis, Interrupt, Presenter, PreviewFrame, Rooms, SHIPPED_CORE, Starved, bun_command,
    program, stay,
};

pub use graph::{
    Channel, Connection, DEFAULT_SIMULATION_HZ, Endpoint, Graph, GraphError, InputGroup, Lost,
    MAX_SIMULATION_HZ, Misfits, Node, NodeGroup, Place, RECEIVES, Routes, Settings, TRANSMITS,
    on_air,
};
pub use runtime::{
    CompiledGraph, DisplayFrame, Download, Engine, Error, Feeds, LiveGraph, MediaBuffer, Metadata,
    Picture, Prepared, Progress, Rehearsal, Verdict, ui_metrics,
};
pub use scripts::{Code, Kit, Scripts, embedded_prelude, embedded_ui, toolkit};
pub use shapes::*;
