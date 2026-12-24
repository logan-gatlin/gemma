use super::{Ask, Hello, Report, Request};

pub enum Connection {}

impl Connection {
    pub fn record(self, _: Request) -> Result<Report, String> {
        match self {}
    }
}

pub fn editors() -> Result<Vec<(Hello, Connection)>, String> {
    Err("not available on this system so far".into())
}

pub fn serve(_: std::path::PathBuf, _: impl Fn(Ask) + Send + 'static) {}
