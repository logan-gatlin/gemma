use super::*;
use crate::{editor::display::Display, shown::look};
use serde_json::{Value, json};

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

fn card(title: &str, widgets: Value) -> CardLayout {
    let spec = serde_json::from_value(json!({
        "config": {}, "inputs": {}, "outputs": {}
    }))
    .unwrap();
    let widgets: Vec<Widget> = serde_json::from_value(widgets).unwrap();
    CardLayout::measured(&spec, &widgets, title, &width)
}

fn field() -> Value {
    json!({"type":"surface", "width":212, "height":28, "grow":true, "root":{}})
}

#[test]
fn titles_reserve_their_ink_and_fixed_faces_keep_their_center() {
    let body = json!([{"type":"surface","width":64,"height":64,"root":{}}]);
    let narrow = card("iiiiiiiiiiiiiiii", body.clone());
    let title = "WWWWWWWWWWWWWWWW";
    let wide = card(title, body);
    assert!(wide.header.size.width > narrow.header.size.width);
    assert!(
        wide.header.size.width >= width(title, Type::Title) + wide.inner(true) + wide.inner(false)
    );
    for card in [narrow, wide] {
        let face = card.widgets[0].bounds;
        assert_eq!(face.size.width, face.size.height);
        assert_eq!(face.center().x, card.header.center().x);
    }
}

#[test]
fn empty_groups_cost_no_space_and_sections_are_further_apart_than_peers() {
    let field = field();
    let blank = json!({"type":"row","children":[{"type":"column","children":[]}]});
    let plain = card("", json!([field, field]));
    let padded = card("", json!([blank, field, blank, field, blank]));
    assert_eq!(plain.bounds, padded.bounds);
    assert_eq!(plain.widgets[0].bounds, padded.widgets[1].bounds);
    assert_eq!(plain.widgets[1].bounds, padded.widgets[3].bounds);
    let pair = json!({"type":"column","children":[field,field]});
    let two = card("", json!([pair, pair]));
    let outer = two.widgets[1].bounds.top() - two.widgets[0].bounds.bottom();
    let inner = plain.widgets[1].bounds.top() - plain.widgets[0].bounds.bottom();
    assert!(outer > inner);
    let joined = card("", json!([{"type":"row","children":[field,blank,field]}]));
    let row = &joined.widgets[0].children;
    assert_eq!(row[2].bounds.left() - row[0].bounds.right(), inner);
}

#[test]
fn narrow_contacts_keep_their_own_jacks_and_only_request_needed_clearance() {
    let spec = serde_json::from_value(json!({
        "config": {}, "inputs": {"i":{"type": "number"},"j":{"type": "number"}}, "outputs":{"k":{"type": "number"}}
    }))
    .unwrap();
    for h in (10..=560).map(|i| i as f32 / 10.) {
        let dot = json!({"type":"surface","width":32,"height":h,"root":{}});
        let widgets: Vec<Widget> = serde_json::from_value(json!([
            {"type":"column","gap":0,"children":[
                {"type":"ports","ends":[{"input":"i","at":0.8}],"widget":dot},
                {"type":"ports","ends":[{"output":"k"}],"widget":dot},
                {"type":"ports","ends":[{"input":"j","at":0.2}],"widget":dot},
            ]}
        ]))
        .unwrap();
        let card = CardLayout::new(&spec, &widgets);
        let top = card.widgets[0].bounds.top();
        let rows = &card.widgets[0].children;
        let a = card.ports.offset(true, 0).y;
        let b = card.ports.offset(true, 1).y;
        assert!((a - top - rows[0].bounds.top() - px(h * 0.8)).abs() < px(0.001));
        assert!(
            (b - top - rows[2].bounds.top() - px(h * 0.2)).abs() < px(0.001),
            "second jack detached from a {h}-pixel face"
        );
        assert!(b - a >= px(2. * PORT_RADIUS) - px(0.001));
        assert_eq!(rows[1].bounds.top(), rows[0].bounds.bottom());
    }
}

#[tokio::test]
async fn automatic_ports_follow_active_rows_through_wrapping_and_nested_groups() {
    let mut engine =
        gemma::Engine::for_editor(include_str!("../../prelude.ts"), catalog::BUDGET).unwrap();
    engine
        .register(
            "unfamiliar",
            r#"
        export default {
          settings: { c: setting(number(), 8) }, inputs: { a:input(number(),2), b:input(number(),5) },
          outputs:{d:number()},
          display:()=>[
            ui.row([ui.number("a"), ui.number("b")]),
            ui.ports(ui.column([ui.field(gp.div())]), {output:"d"})
          ]
        }
    "#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&Default::default()).unwrap();
    let (spec, display) = live.template("unfamiliar", &[]).unwrap();
    let display: Display = serde_json::from_value(display).unwrap();
    assert_eq!(display.error, None);
    let card = CardLayout::measured(&spec, &display.widgets, "", &width);
    let pair = &card.widgets[0];
    assert!(pair.children[1].bounds.top() > pair.children[0].bounds.bottom());
    for (i, item) in pair.children.iter().enumerate() {
        let center = pair.bounds.top() + item.bounds.bottom() - px(CONTROL_HEIGHT * 0.5);
        assert_eq!(card.ports.offset(true, i).y, center);
    }
    let center = card.widgets[1].bounds.bottom() - px(CONTROL_HEIGHT * 0.5);
    assert_eq!(card.ports.offset(false, 0).y, center);
}

#[tokio::test]
async fn a_missing_sample_cannot_move_a_wired_field_or_its_neighbor() {
    let mut engine =
        gemma::Engine::for_editor(include_str!("../../prelude.ts"), catalog::BUDGET).unwrap();
    engine
        .register(
            "source",
            r#"export default {
        outputs:{v:number()},
        execute:() => performance.now() ? {v:3.5} : null,
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "meter",
            r#"export default { settings: { threshold: setting(number(), 2) },
        inputs: { v:input(number({ unit: "centimeters per second" }),1) },
        display: () => [ui.number("v"), ui.number("threshold")],
    }"#,
        )
        .await
        .unwrap();
    let graph = serde_json::from_value(json!({"nodes":{
        "s":{"kind":"source"},
        "n":{"kind":"meter","inputs":{"v":"s.v"}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let ids = ["s".to_owned(), "n".to_owned()];
    let mut sample = |time| {
        live.refresh_at(&ids, std::time::Duration::from_secs(time))
            .unwrap();
        let mut data = look(&mut live, &ids, None).displays;
        let d: Display = serde_json::from_value(data.remove("n").unwrap()).unwrap();
        assert_eq!(d.error, None);
        let card = CardLayout::measured(&live.interfaces()["n"], &d.widgets, "", &width);
        (d, card)
    };
    let (empty, before) = sample(0);
    let (value, after) = sample(1);
    assert_eq!(empty.driven["v"], Value::Null);
    assert_eq!(value.driven["v"], 3.5);
    assert!(empty.same_layout(&value));
    assert_eq!(before.bounds, after.bounds);
    assert_eq!(before.widgets[1].bounds, after.widgets[1].bounds);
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
    let form = card(&long, json!([field()]));
    assert!(form.short_title.unwrap().ends_with('…'));
}
