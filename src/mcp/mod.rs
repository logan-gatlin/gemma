mod docs;
mod picture;
mod room;
mod server;
mod table;
mod wire;

pub(crate) use picture::Snapshot;
pub use room::open;
pub use server::command;
pub use table::{Answer, Content, Does, Guest, Stage, Table, Tool};
