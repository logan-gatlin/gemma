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
pub const GROUND: u32 = 0x12335a;
pub const BLUE: u32 = 0x1a4470;
pub const RULE: u32 = 0xd9c9a8;
pub const IVORY: u32 = 0xfffaef;
pub const FIELD_EDGE: u32 = 0x92856f;
pub const FOCUS: u32 = 0x1d4fc4;
pub const TILE: u32 = 0x1d4a7c;
pub const MIST: u32 = 0xb4cbe6;

pub const PAPERS: [(&str, u32); 8] = [
    ("Honey", YELLOW),
    ("Poppy", RED),
    ("Mint", 0x4bcdb2),
    ("Rose", PINK),
    ("Sky", SKY),
    ("Orange", ORANGE),
    ("Lilac", 0xb49aff),
    ("Lime", 0xb4dc63),
];

pub fn paper(index: u8) -> u32 {
    PAPERS[index as usize % PAPERS.len()].1
}

pub const WHITE: u32 = 0xffffff;
pub const HOVER: u32 = 0xefe2c8;
pub const SOCKET: u32 = 0x1b222c;
pub const OPTIONAL: u32 = 0x8b97a3;
pub const FOLDER: u32 = 0x4b9fc9;
pub const FOLDER_TABS: [u32; 4] = [SKY, 0x6cbfe2, 0x5cb0d6, 0x4fa3ca];
pub const PALE: u32 = 0xc4eaf8;
pub const QUIET: u32 = 0x273c49;

pub fn band_ink(color: u32) -> u32 {
    match color {
        ROYAL => WHITE,
        VIOLET => 0x000000,
        _ => INK,
    }
}

pub fn ink(color: u32) -> u32 {
    match color {
        RED | ROYAL | GREEN | VIOLET | INK | SHADE => CREAM,
        _ => INK,
    }
}
