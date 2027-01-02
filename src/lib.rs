#[cfg(test)]
extern crate self as gemma;

mod bun;
pub mod checker;
pub mod devices;
#[cfg(test)]
#[path = "../tests/fixture.rs"]
mod fixture;
mod graph;
#[cfg(all(test, target_os = "linux"))]
#[path = "../tests/meter.rs"]
mod meter;
pub mod network;
#[cfg(test)]
#[path = "../tests/patience.rs"]
mod patience;
pub use gemma_shared::profiler;
#[cfg(not(target_family = "wasm"))]
pub use gemma_shared::touch;
pub mod project;
pub use project::{Project, SHIPPED, libraries};
mod rate;
pub use rate::{Exposure, FrameRate};
mod runtime;
mod scripts;
mod shapes;
pub mod signatures;
pub use gemma_sound as sound;
#[cfg(not(target_family = "wasm"))]
pub mod trust;
pub mod words;
pub use bun::{
    Basis, Interrupt, Numbered, Presenter, PreviewFrame, PreviewTicket, PreviewView, RemoteCards,
    Starved, bun_command, helper, load_into, program, rehearse, stay,
};
#[cfg(not(target_family = "wasm"))]
pub use bun::{force, script};

pub fn left() {
    devices::end();
    bun::left();
}

pub use graph::{
    Binding, Change, Channel, Clips, Connection, DEFAULT_TICKS, Endpoint, Entry, Film, Flaw, Form,
    Freight, Graph, GraphError, GroupOrigin, Item, Items, LEAVING, MOST_TICKS, Misfits, Node,
    NodeGroup, Place, ProjectNode, RECEIVER, Resources, Routes, Settings, Setup, Share, SharedList,
    Sheet, Slot, Slots, Spot, States, TRANSMITTER, Variants, View, address, match_inputs, node_id,
    on_air,
};
pub use runtime::{
    Access, Aimed, AudioBlock, Borders, Broadcasts, CompiledGraph, Deed, DisplayFrame, Engine,
    Error, Feeds, InputRead, InputSource, Inspection, Inspector, Inventory, Kept, LiveGraph, Load,
    MediaBuffer, Metadata, Picture, Prepared, Progress, Pull, Rehearsal, TraceCapture, TracedInput,
    TracedOutput, TracedRun, swatch, ui_metrics,
};
pub use scripts::{CORE, Code, Kit, Scripts, embedded_prelude, embedded_ui, toolkit};
pub use shapes::*;
