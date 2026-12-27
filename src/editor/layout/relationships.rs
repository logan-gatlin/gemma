use super::*;

fn width(text: &str, role: Type) -> Pixels {
    let scale = match role {
        Type::Title => 1.25,
        _ => 1.,
    };
    px(text
        .chars()
        .map(|c| match c {
            'i' | 'l' | ' ' => 3.,
            'W' | 'M' => 12.,
            _ => 7.,
        })
        .sum::<f32>()
        * scale)
}

#[test]
fn clipped_text_keeps_graphemes_intact_and_marks_the_omission() {
    use unicode_segmentation::UnicodeSegmentation;
    let advance = |s: &str| px(s.graphemes(true).count() as f32);
    assert_eq!(ellipsize("A👩🏽‍🔧BがCD", px(5.), advance), "A👩🏽‍🔧Bが…");
    assert_eq!(ellipsize("ÁB", px(1.), advance), "…");
    assert!(ellipsize("AB", px(0.5), advance).is_empty());
    assert_eq!(
        ellipsize("Filter output bus", px(16.), advance),
        "Filter output…"
    );
    let long = "W".repeat(120);
    let form = CardLayout::measured(&Default::default(), None, &long, &width);
    assert!(form.short_title.unwrap().ends_with('…'));
}
