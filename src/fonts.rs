use gpui::{Font, FontWeight, TextSystem, font};
use resvg::usvg::{FontdbResolver, fontdb::Database};
use std::{
    borrow::Cow,
    sync::{Arc, LazyLock},
};

pub const TEXT: &str = "Adwaita Sans";
pub const TITLE: &str = "Noto Sans";
pub const SLAB: &str = "Besley";
pub const CODE: &str = "Cascadia Mono";

pub static DIGITS: LazyLock<Font> = LazyLock::new(|| Font {
    features: gpui::FontFeatures(Arc::new(vec![("tnum".into(), 1)])),
    ..font(TEXT)
});

const FILES: [&[u8]; 6] = [
    include_bytes!("../assets/fonts/AdwaitaSans-Regular.ttf"),
    include_bytes!("../assets/fonts/CascadiaMono.ttf"),
    include_bytes!("../assets/fonts/Besley-Title.ttf"),
    include_bytes!("../libraries/graphics/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../libraries/graphics/fonts/NotoSans-Medium.ttf"),
    include_bytes!("../libraries/graphics/fonts/NotoSans-Bold.ttf"),
];

pub fn all() -> Vec<Cow<'static, [u8]>> {
    FILES.map(Cow::Borrowed).into()
}

pub fn warm(text: &TextSystem) {
    let title = |weight| Font {
        weight,
        ..font(TITLE)
    };
    let slab = Font {
        weight: FontWeight::BOLD,
        ..font(SLAB)
    };
    let fonts = [
        slab,
        font(TEXT),
        title(FontWeight::MEDIUM),
        title(FontWeight::BOLD),
        font(CODE),
        title(FontWeight::NORMAL),
    ];
    for font in fonts {
        text.prewarm_fonts(&[font]);
    }
}

pub fn drawn() -> FontdbResolver {
    FontdbResolver::new(|| {
        let mut fonts = Database::new();
        for file in FILES {
            fonts.load_font_data(file.into());
        }
        fonts.set_serif_family(TITLE);
        fonts.set_sans_serif_family(TITLE);
        fonts.set_monospace_family(CODE);
        fonts
    })
}
