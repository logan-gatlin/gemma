mod audio;
mod decode;
mod devices;
mod fit;
mod kernel;
mod mic;
mod opus;
mod output;
mod queue;
mod stream;
mod tempo;
#[cfg(test)]
mod tests;
mod warm;

pub use audio::{Audio, Block, Capture};
pub use decode::{Recording, Survey, decode};
pub use devices::devices;
pub use output::{click, end};

pub type Sample = [f32; 2];
pub const FILM: u32 = 48_000;
const LOUDEST: f32 = 1e6;
