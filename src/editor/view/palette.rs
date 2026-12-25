use super::library::blend;

pub(super) const RED: u32 = 0xff5638;
pub(super) const ORANGE: u32 = 0xff932e;
pub(super) const YELLOW: u32 = 0xffc52e;
pub(super) const GREEN: u32 = 0x12a06b;
pub(super) const SKY: u32 = 0x8bd7f3;
pub(super) const ROYAL: u32 = 0x2b5cf0;
pub(super) const VIOLET: u32 = 0x8a5ff2;
pub(super) const PINK: u32 = 0xffb0c6;
pub(super) const CREAM: u32 = 0xf7edd8;
pub(super) const INK: u32 = 0x14161b;
pub(super) const SHADE: u32 = 0x20242c;

pub(super) const WORD: f32 = 12.;
pub(super) const SMALL_WORD: f32 = 11.;
pub(super) const SIDE_WORD: f32 = 10.5;
pub(super) const RIM: f32 = 4.;
pub(super) const DROP: f32 = 8.;
pub(super) const DROP_DARK: f32 = 0.35;

pub(super) fn ink(color: u32) -> u32 {
    match color {
        RED | ROYAL | GREEN | VIOLET | INK | SHADE => CREAM,
        _ => INK,
    }
}

pub(super) fn quiet(color: u32) -> u32 {
    let light = if ink(color) == CREAM { 0.5 } else { 0. };
    blend(SHADE, blend(color, CREAM, light), 0.75)
}
