use gpui::{App, SharedString};
use std::borrow::Cow;

const CANTARELL: &[u8] = include_bytes!("../assets/fonts/Cantarell-VF.otf");
const NOTO_SANS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../assets/fonts/NotoSans-Medium.ttf"),
    include_bytes!("../assets/fonts/NotoSans-Bold.ttf"),
];

pub fn all() -> Vec<Cow<'static, [u8]>> {
    let noto = NOTO_SANS.map(Cow::Borrowed);
    [Cow::Borrowed(CANTARELL)].into_iter().chain(noto).collect()
}

const CODE: [&str; 8] = [
    "Cascadia Mono",
    "JetBrains Mono",
    "Menlo",
    "Consolas",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Adwaita Mono",
];

pub fn code(cx: &App) -> Option<SharedString> {
    let installed = cx.text_system().all_font_names();
    let family = CODE
        .iter()
        .find(|name| installed.iter().any(|f| f == *name))?;
    Some((*family).into())
}
