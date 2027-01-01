#[cfg(not(target_family = "wasm"))]
mod audio;
mod decode;
#[cfg(not(target_family = "wasm"))]
mod devices;
#[cfg(not(target_family = "wasm"))]
mod fit;
#[cfg(not(target_family = "wasm"))]
mod kernel;
#[cfg(not(target_family = "wasm"))]
mod mic;
#[cfg(feature = "opus")]
mod opus;
#[cfg(not(target_family = "wasm"))]
mod output;
#[cfg(not(target_family = "wasm"))]
mod queue;
#[cfg(not(target_family = "wasm"))]
mod stream;
#[cfg(not(target_family = "wasm"))]
mod tempo;
#[cfg(test)]
mod tests;

#[cfg(not(target_family = "wasm"))]
pub use audio::{Audio, Block, Capture, DeviceChange};
pub use decode::{APRON, CHUNK, Recording, Survey, decode};
#[cfg(not(target_family = "wasm"))]
pub use devices::{Output, devices, outputs, prefer};
#[cfg(not(target_family = "wasm"))]
pub use mic::Meter;
#[cfg(not(target_family = "wasm"))]
pub use output::{click, end};

pub type Sample = [f32; 2];
pub const RATE: u32 = 48_000;
const LOUDEST: f32 = 1e6;
