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
