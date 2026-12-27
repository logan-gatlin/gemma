pub const RED: u32 = 0xff5638;
pub const ORANGE: u32 = 0xff932e;
pub const YELLOW: u32 = 0xffc52e;
pub const GREEN: u32 = 0x12a06b;
pub const SKY: u32 = 0x8bd7f3;
pub const ROYAL: u32 = 0x2b5cf0;
pub const VIOLET: u32 = 0x8a5ff2;
pub const PINK: u32 = 0xffb0c6;
pub const CREAM: u32 = 0xf7edd8;
pub const INK: u32 = 0x14161b;
pub const SHADE: u32 = 0x20242c;
pub const CREASE: u32 = 0xe4d5b8;
pub const FADED: u32 = 0x5f5b52;
pub const ASH: u32 = 0xb3a98f;
pub const CHALK: u32 = 0xe6f1fb;
pub const GLOW: u32 = 0x6fe3ff;
pub const INSIDE: u32 = 0x0e2a4b;
pub const CARDBOARD: u32 = 0xcdbd9d;
pub const PATCH: u32 = 0x0b213d;
pub const TILE: u32 = 0x1d4a7c;
pub const SEAM: u32 = 0x2b5687;
pub const HAZE: u32 = 0x86a5cb;
pub const MIST: u32 = 0xb4cbe6;

pub fn ink(color: u32) -> u32 {
    match color {
        RED | ROYAL | GREEN | VIOLET | INK | SHADE => CREAM,
        _ => INK,
    }
}
