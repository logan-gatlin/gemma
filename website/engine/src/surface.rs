use super::{
    boxes::Style,
    layout::{Anchor, Holds, Port, Shows},
    widget::LongText,
};
use serde::{
    Deserialize, Deserializer,
    de::{DeserializeOwned, Error},
};
use serde_json::{Value, value::RawValue};
use std::{cell::RefCell, collections::HashMap, ops::Deref, sync::Arc};

pub type Parts = Arc<HashMap<u32, Arc<RawValue>>>;
pub type Root = Shared<Primitive>;

thread_local! {
    static PARTS: RefCell<Parts> = RefCell::default();
}

pub fn read<T: DeserializeOwned>(face: &str, parts: &Parts) -> Result<T, String> {
    PARTS.set(parts.clone());
    serde_json::from_str(face).map_err(|error| error.to_string())
}

#[derive(Default, PartialEq)]
pub struct Shared<T>(Arc<T>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<'de, T: Default + DeserializeOwned> Deserialize<'de> for Shared<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let told = Value::deserialize(d)?;
        let part = match told.as_u64() {
            None => serde_json::from_value(told),
            Some(number) => {
                let part = PARTS.with_borrow(|parts| parts.get(&(number as u32)).cloned());
                part.map_or_else(|| Ok(T::default()), |part| serde_json::from_str(part.get()))
            }
        };
        part.map(|part| Self(Arc::new(part)))
            .map_err(D::Error::custom)
    }
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct Surface {
    #[serde(default)]
    pub width: f32,
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub grow: bool,
    #[serde(default)]
    pub unused: bool,
    pub binding: Option<String>,
    pub label: Option<String>,
    pub root: Root,
}

#[derive(Default, Deserialize, PartialEq)]
pub struct Primitive {
    #[serde(default)]
    pub anchors: Vec<Anchor>,
    pub port: Option<Port>,
    pub shows: Option<Shows>,
    pub holds: Option<Holds>,
    #[serde(default)]
    pub rides: bool,
    pub part: Option<String>,
    pub words: Option<LongText>,
    pub text: Option<String>,
    pub canvas: Option<Canvas>,
    pub press: Option<Act>,
    #[serde(rename = "rightPress")]
    pub right_press: Option<Act>,
    pub drag: Option<Act>,
    #[serde(default)]
    pub style: Shared<Style>,
    #[serde(default)]
    pub children: Vec<Self>,
}

impl Primitive {
    pub fn corner(&self) -> f32 {
        self.style.corner
    }

    pub fn is_shaped(&self) -> bool {
        let acts = [&self.press, &self.right_press, &self.drag];
        let mut areas = acts.into_iter().flatten().flat_map(|act| &act.area);
        areas.any(|area| area.d.is_some())
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        self == other
    }
}

#[derive(Deserialize, PartialEq)]
pub struct Canvas {
    pub open: Option<usize>,
}

#[derive(Deserialize, PartialEq)]
pub struct Act {
    area: Option<Area>,
}

#[derive(Deserialize, PartialEq)]
struct Area {
    d: Option<String>,
}
