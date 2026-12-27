use gpui::{App, AppContext as _, Font, FontWeight, font};
use resvg::usvg::{FontdbResolver, fontdb::Database};
use std::{
    borrow::Cow,
    sync::{Arc, LazyLock},
};

pub const TEXT: &str = "Adwaita Sans";
pub const TITLE: &str = "Noto Sans";
pub const SLAB: &str = "Besley";
pub const CODE: &str = "Cascadia Mono";

pub const LABEL: FontWeight = FontWeight::BOLD;
pub const NAME: FontWeight = FontWeight::EXTRA_BOLD;

pub static DIGITS: LazyLock<Font> = LazyLock::new(|| Font {
    features: gpui::FontFeatures(Arc::new(vec![("tnum".into(), 1)])),
    ..font(TEXT)
});

const FILES: [&[u8]; 7] = [
    include_bytes!("../assets/fonts/AdwaitaSans-Regular.ttf"),
    include_bytes!("../assets/fonts/CascadiaMono.ttf"),
    include_bytes!("../assets/fonts/Besley-Title.ttf"),
    include_bytes!("../assets/fonts/Besley-Name.ttf"),
    include_bytes!("../libraries/graphics/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../libraries/graphics/fonts/NotoSans-Medium.ttf"),
    include_bytes!("../libraries/graphics/fonts/NotoSans-Bold.ttf"),
];

pub fn all() -> Vec<Cow<'static, [u8]>> {
    FILES.map(Cow::Borrowed).into()
}

pub fn warm(cx: &App) {
    let title = |weight| Font {
        weight,
        ..font(TITLE)
    };
    let slab = |weight| Font {
        weight,
        ..font(SLAB)
    };
    let fonts = [
        slab(LABEL),
        slab(NAME),
        font(TEXT),
        title(FontWeight::MEDIUM),
        title(FontWeight::BOLD),
        font(CODE),
        title(FontWeight::NORMAL),
        DIGITS.clone(),
    ];
    let text = cx.text_system().clone();
    for font in &fonts {
        text.resolve_font(font);
    }
    cx.background_spawn(async move {
        for font in fonts {
            text.prewarm_fonts(&[font]);
        }
    })
    .detach();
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
