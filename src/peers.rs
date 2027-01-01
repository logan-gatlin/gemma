mod book;
mod browser;
mod cards;
mod clock;
mod direct;
mod ferry;
mod find;
mod goods;
mod key;
mod lead;
mod lend;
mod pace;
mod pair;
mod pump;
mod video;
pub mod watch;
mod wire;

pub use book::{dismiss, forget, guests};
pub use ferry::Ferry;
pub use find::PORT;
pub use goods::{Goods, READS, depot};
pub use key::Key;
pub use lead::{Buttons, Fleet, Home, Lamp, Plan, Step, part, place};
pub use lend::{Lender, Order, Update};
pub use wire::{Play, usual as usual_name};

pub fn group_identity() -> String {
    wire::hash(&key::random())
}
