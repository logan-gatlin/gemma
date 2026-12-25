use gpui::{Bounds, Pixels};
use image::RgbImage;

pub enum Screen {}

impl Screen {
    pub fn open() -> Result<Self, Box<dyn std::error::Error>> {
        Err("only Linux can take pictures".into())
    }

    pub fn read(&self, _: Bounds<Pixels>) -> Result<RgbImage, Box<dyn std::error::Error>> {
        match *self {}
    }

    pub fn shows(&self, _: impl Iterator<Item = bool>) -> bool {
        match *self {}
    }
}
