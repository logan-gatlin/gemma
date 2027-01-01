mod docs;
mod picture;
mod room;
mod server;
mod started;
mod table;
mod wire;

pub(crate) use picture::Snapshot;
pub use room::{Doors, open};
pub use server::command;
pub use started::{Heard, NAME, Program, STARTS, Talk, Why, found};
pub use table::{Answer, Content, Does, Guest, Stage, Table, Tool};

fn kind(data: &str) -> &'static str {
    match data.starts_with("/9j/") {
        true => "image/jpeg",
        false => "image/png",
    }
}
