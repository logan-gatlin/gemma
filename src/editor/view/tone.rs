use super::colors::{CREAM, GREEN, ORANGE, PINK, RED, ROYAL, SKY, VIOLET, YELLOW};
use gemma::{Literal, Shape};

pub(super) const DEAD: u32 = 0x4a5058;
pub(super) const CHOOSE: &str = "Choose channel";

pub(super) fn tone(shape: &Shape) -> u32 {
    match shape {
        Shape::Number => YELLOW,
        Shape::Boolean => GREEN,
        Shape::String | Shape::Address => CREAM,
        Shape::Sound => SKY,
        Shape::Texture => RED,
        Shape::Mesh { .. } => VIOLET,
        Shape::Points { .. } => ROYAL,
        Shape::Vector {
            name: Some(name), ..
        }
        | Shape::Record {
            name: Some(name), ..
        } => match name.as_str() {
            "color" => PINK,
            "path" | "drawing" => ROYAL,
            _ => ORANGE,
        },
        Shape::Array { items, .. } | Shape::Vector { items, .. } => tone(items),
        Shape::Optional { optional } => tone(optional),
        Shape::Union { union } => {
            let mut tones = union
                .iter()
                .filter(|shape| **shape != Shape::NULL)
                .map(tone);
            let first = tones.next().unwrap_or(ORANGE);
            if tones.all(|tone| tone == first) {
                first
            } else {
                ORANGE
            }
        }
        Shape::Literal { literal } => match literal {
            Literal::Number(_) => YELLOW,
            Literal::Boolean(_) => GREEN,
            Literal::String(_) => CREAM,
            Literal::Null => DEAD,
        },
        Shape::Any | Shape::One | Shape::Record { .. } => ORANGE,
    }
}
