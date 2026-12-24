use resvg::usvg::{FontdbResolver, fontdb::Database};
use std::{
    borrow::Cow,
    sync::{Arc, LazyLock},
};

pub const TEXT: &str = "Adwaita Sans";
pub const TITLE: &str = "Noto Sans";
pub const CODE: &str = "Cascadia Mono";

pub static DIGITS: LazyLock<gpui::Font> = LazyLock::new(|| gpui::Font {
    features: gpui::FontFeatures(Arc::new(vec![("tnum".into(), 1)])),
    ..gpui::font(TEXT)
});

const FILES: [&[u8]; 5] = [
    include_bytes!("../assets/fonts/AdwaitaSans-Regular.ttf"),
    include_bytes!("../assets/fonts/CascadiaMono.ttf"),
    include_bytes!("../libraries/graphics/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../libraries/graphics/fonts/NotoSans-Medium.ttf"),
    include_bytes!("../libraries/graphics/fonts/NotoSans-Bold.ttf"),
];

pub fn all() -> Vec<Cow<'static, [u8]>> {
    FILES.map(Cow::Borrowed).into()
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
