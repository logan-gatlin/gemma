use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub type Driven = BTreeMap<String, Value>;

#[derive(Serialize)]
pub struct News(pub String, pub Value, pub Option<String>);

#[derive(Default, Deserialize)]
pub struct Watched {}

impl Watched {
    pub(crate) fn update(&mut self, _: Self) {}
}
