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
pub(super) const CREASE: u32 = 0xe4d5b8;
pub(super) const FADED: u32 = 0x5f5b52;
pub(super) const ASH: u32 = 0xb3a98f;
pub(super) const CHALK: u32 = 0xe6f1fb;
pub(super) const GLOW: u32 = 0x6fe3ff;
pub(super) const INSIDE: u32 = 0x0e2a4b;
pub(super) const DUSK: u32 = 0x0c2443;
pub(super) const CARDBOARD: u32 = 0xcdbd9d;
pub(super) const PATCH: u32 = 0x0b213d;
pub(super) const TILE: u32 = 0x1d4a7c;
pub(super) const SEAM: u32 = 0x2b5687;
pub(super) const HAZE: u32 = 0x86a5cb;
pub(super) const MIST: u32 = 0xb4cbe6;

pub(super) fn ink(color: u32) -> u32 {
    match color {
        RED | ROYAL | GREEN | VIOLET | INK | SHADE => CREAM,
        _ => INK,
    }
}
