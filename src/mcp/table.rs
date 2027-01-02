use gpui::{Bounds, Context, Pixels, Task, Window};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Guest {
    pub id: usize,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Reads,
    Shows,
    Changes,
    Queues,
}

#[derive(Clone, Debug)]
pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
    pub does: Does,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Text(String),
    Picture(Vec<u8>),
    Image(std::sync::Arc<gpui::Image>),
    File(std::path::PathBuf),
}

pub type Answer = Result<Vec<Content>, String>;

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Waits(String),
    Asks(String),
    Plays(String),
    Ended(Answer),
}

pub trait Table: Sized + 'static {
    fn tools() -> Vec<Tool>;

    fn meet(&mut self, guest: &Guest, window: &mut Window, cx: &mut Context<Self>);

    fn part(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>);

    fn call(
        &mut self,
        guest: usize,
        tool: &str,
        with: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<Answer>;

    fn propose(
        &mut self,
        guest: usize,
        batch: &str,
        with: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String>;

    fn recall(&mut self, batch: &str, window: &mut Window, cx: &mut Context<Self>);

    fn idle(&self, guest: usize) -> bool;

    fn stage(&mut self, batch: &str, cx: &mut Context<Self>) -> Option<Stage>;

    fn news(&mut self, guest: usize, cx: &mut Context<Self>) -> Option<Answer>;

    fn stands(&mut self, guest: usize, cx: &mut Context<Self>) -> String;

    fn listens(&mut self, guest: usize, listens: bool, cx: &mut Context<Self>);

    fn place(&self, name: &str, window: &Window, cx: &mut Context<Self>) -> Option<Bounds<Pixels>>;
}
