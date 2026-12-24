use super::*;
use crate::editor::display::Display;
use serde_json::{Value, json};

fn width(text: &str, role: Type) -> Pixels {
    let scale = match role {
        Type::Title => 1.25,
        Type::Encoder(size) => size / 13.,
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
    CardLayout::measured("fixture", &spec, &widgets, &HashSet::new(), title, &width)
}

fn bank(labels: &[&str], label: &str, width: usize) -> Value {
    json!({
        "type":"surface", "width":width, "height":34, "grow":true, "label":label,
        "keys":{"labels":labels,"gap":1,"inset":2},
        "root":{"children":vec![json!({});labels.len()]}
    })
}

#[test]
fn titles_reserve_their_ink_and_fixed_faces_keep_their_center() {
    let body = json!([{"type":"surface","width":64,"height":64,"root":{}}]);
    let narrow = card("iiiiiiiiiiiiiiii", body.clone());
    let title = "WWWWWWWWWWWWWWWW";
    let wide = card(title, body);
    assert!(wide.header.size.width > narrow.header.size.width);
    assert!(wide.header.size.width >= width(title, Type::Title) + px(2. * INSET));
    for card in [narrow, wide] {
        let face = card.widgets[0].bounds;
        assert_eq!(face.size.width, face.size.height);
        assert_eq!(face.center().x, card.header.center().x);
    }
}

#[test]
fn a_bank_reserves_the_longest_caption_at_both_sides_of_a_wrap() {
    let labels = ["iii", "WWWWW", "iii", "iii", "iii", "iii", "iii"];
    let minimum = f32::from(width("WWWWW", Type::Key)) as usize + 16;
    let full = minimum * labels.len() + labels.len() - 1 + 4;
    let mut previous = f32::MAX;
    for room in 116..=full + 5 {
        let card = card(
            "",
            json!([bank(&labels, "", room), {"type":"text","text":"next"}]),
        );
        let item = &card.widgets[0];
        let total = f32::from(item.bounds.size.height);
        assert!(total <= previous, "more room must never add rows at {room}");
        previous = total;
        assert_eq!(total == 34., room >= full);
        assert!(card.widgets[1].bounds.top() > item.bounds.bottom());
        if let Some(keys) = &item.key_rows {
            let mut seen = Vec::new();
            let mut size: Option<f32> = None;
            for bed in keys.beds() {
                seen.extend(bed.keys);
                let button =
                    (f32::from(bed.width) - 4. - (bed.columns - 1) as f32) / bed.columns as f32;
                assert!((button - *size.get_or_insert(button)).abs() < 0.001);
                assert!(button >= minimum as f32 - 0.001);
                assert!(bed.width <= item.bounds.size.width + px(0.001));
            }
            assert_eq!(seen, (0..labels.len()).collect::<Vec<_>>());
        }
    }
}

#[test]
fn form_controls_use_one_edge_without_starving_a_narrow_cell() {
    let sheet = card(
        "",
        json!([
            {"type":"number","binding":"a","label":"Rate"},
            bank(&["Wet","Dry","Both"], "Blend", 212),
            {"type":"surface","width":212,"height":28,"grow":true,"root":{},"label":"Sync"},
            {"type":"grid","columns":2,"children":[
                {"type":"labelValue","label":"A","value":"8"},
                {"type":"labelValue","label":"B","value":"8"}
            ]},
            {"type":"readout","label":"WWWWWW","source":{"kind":"output","key":"delta"}}
        ]),
    );
    let widgets = &sheet.widgets;
    let a = &widgets[3].children[0];
    for cell in &widgets[..3] {
        assert_eq!(
            cell.bounds.left() + cell.value_left(),
            widgets[3].bounds.left() + a.value_left()
        );
    }
    assert!(a.value_width() >= px(76.));
    assert!(widgets[4].caption.is_some());
    assert_eq!(widgets[4].value_width(), widgets[4].bounds.size.width);
}

#[test]
fn a_compact_pair_and_the_field_below_it_share_edges_without_squeezing_digits() {
    let form = card(
        "",
        json!([
            {"type":"row","children":[
                {"type":"number","binding":"a","compact":true},
                {"type":"integer","binding":"b","compact":true}
            ]},
            {"type":"number","binding":"c"}
        ]),
    );
    let row = &form.widgets[0];
    let below = form.widgets[1].bounds;
    let a = &row.children[0];
    let b = &row.children[1];
    assert_eq!(row.bounds.left() + a.bounds.left(), below.left());
    assert_eq!(row.bounds.left() + b.bounds.right(), below.right());
    assert_eq!(a.bounds.right() + px(GAP), b.bounds.left());
    assert_eq!(a.bounds.size, b.bounds.size);
    assert_eq!(row.bounds.size.height, px(COMPACT_LABEL + CONTROL_HEIGHT));
    let trim = 2. * (KEY_INSET + COMPACT_STEP + KEY_GAP + VALUE_PAD + 1.);
    assert!(a.value_width() - px(trim) >= width("-123.4567", Type::Digits));
}

#[test]
fn empty_groups_cost_no_space_and_sections_are_further_apart_than_peers() {
    let field = json!({"type":"number","binding":"a"});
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
        "config": {}, "inputs": {"i":"number","j":"number"}, "outputs":{"k":"number"}
    }))
    .unwrap();
    for h in (10..=560).map(|i| i as f32 / 10.) {
        let dot = json!({"type":"surface","width":32,"height":h,"root":{}});
        let widgets: Vec<Widget> = serde_json::from_value(json!([
            {"type":"column","gap":0,"children":[
                {"type":"ports","input":"i","at":0.8,"widget":dot},
                {"type":"ports","output":"k","widget":dot},
                {"type":"ports","input":"j","at":0.2,"widget":dot},
            ]}
        ]))
        .unwrap();
        let card = CardLayout::new("dots", &spec, &widgets, &HashSet::new());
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
        gemma::Engine::for_editor(include_str!("../../prelude.js"), catalog::BUDGET).unwrap();
    engine
        .register(
            "unfamiliar",
            r#"
        export default {
          inputs:{a:input(number(),2),b:input(number(),5),c:input(number(),8)},
          outputs:{d:number()},
          display:()=>[
            ui.row([
              ui.number("a",{compact:true,label:"Begin"}),
              ui.number("b",{compact:true,label:"End"})
            ]),
            ui.ports(ui.column([ui.slider("c",{min:0,max:10,
              label:"The accumulated duration of the active interval"})]), {output:"d"})
          ]
        }
    "#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&Default::default()).unwrap();
    let (spec, display) = live.template("unfamiliar").unwrap();
    let display: Display = serde_json::from_value(display).unwrap();
    assert_eq!(display.error, None);
    let card = CardLayout::measured("n", &spec, &display.widgets, &HashSet::new(), "", &width);
    let pair = &card.widgets[0];
    assert!(pair.children[1].bounds.top() > pair.children[0].bounds.bottom());
    for (i, item) in pair.children.iter().enumerate() {
        let center = pair.bounds.top() + item.bounds.bottom() - px(CONTROL_HEIGHT * 0.5);
        assert_eq!(card.ports.offset(true, i).y, center);
    }
    let slider = &card.widgets[1].children[0];
    let label = slider.caption.as_ref().unwrap();
    assert!(label.lines().count() > 1);
    assert_eq!(
        label.replace('\n', " "),
        "The accumulated duration of the active interval"
    );
    for line in label.lines() {
        assert!(width(line, Type::Legend) <= slider.bounds.size.width);
    }
    let center = card.widgets[1].bounds.bottom() - px(TRACK + GAP + CONTROL_HEIGHT * 0.5);
    assert_eq!(card.ports.offset(true, 2).y, center);
    assert_eq!(card.ports.offset(false, 0).y, center);
}

#[test]
fn the_label_and_numeric_budgets_can_come_from_different_rows() {
    let form = card(
        "",
        json!([
            {"type":"readout","label":"Time","source":{"kind":"input","key":"time"}},
            {"type":"number","binding":"start","label":"Start","profile":"duration","unit":"s"},
            {"type":"number","binding":"width","label":"Width","profile":"duration","unit":"ms"},
            {"type":"number","binding":"x","label":"X","unit":"centimeters per second"},
            {"type":"number","binding":"amplitude","label":"Amplitude"}
        ]),
    );
    let edge = form.widgets[0].value_left();
    assert!(edge >= width("Amplitude", Type::Legend));
    for field in &form.widgets {
        assert_eq!(field.value_left(), edge);
        assert!(field.value_width() >= field.min_value);
    }
    let numbers = card(
        "",
        json!([
            {"type":"number","binding":"a","precise":true,"compact":true},
            {"type":"integer","binding":"b","min":0,"max":3},
            {"type":"integer","binding":"c","min":9111110,"max":9111113}
        ]),
    );
    let precise = &numbers.widgets[0];
    let trim = px(2. * (KEY_INSET + COMPACT_STEP + KEY_GAP + VALUE_PAD + 1.));
    assert!(precise.value_width() - trim >= width("-9007199254740991", Type::Digits));
    assert_eq!(numbers.widgets[1].integer_keys, Some(0..=3));
    assert_eq!(numbers.widgets[2].integer_keys, None);
}

#[tokio::test]
async fn registers_fit_the_actual_formatted_sign_exponent_and_unit_between_both_keys() {
    let mut engine =
        gemma::Engine::for_editor(include_str!("../../prelude.js"), catalog::BUDGET).unwrap();
    engine
        .register(
            "ranges",
            r#"
        export default {
          config: { a: -Number.MAX_VALUE, b: -0.0000012345678901234567, c: -101311111111,
            d: -Number.MAX_SAFE_INTEGER, e: -1.123e-285, f: 9e-101, g: 1e250 },
          display: () => [
            ui.number("a", { precise:true }),
            ui.number("b", { precise:true, unit:"Hz", compact:true }),
            ui.number("c", { format:"duration" }),
            ui.integer("d", { format:"duration" }),
            ui.number("e", { format:"scientific", compact:true }),
            ui.number("f", { standalone:true, unit:"mm" }),
            ui.integer("g", { precise:true, standalone:true }),
          ]
        }
    "#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&Default::default()).unwrap();
    let (spec, display) = live.template("ranges").unwrap();
    let display: Display = serde_json::from_value(display).unwrap();
    assert_eq!(display.error, None);
    assert_eq!(display.widgets.len(), 7);
    for w in &display.widgets {
        let form = CardLayout::measured(
            "n",
            &spec,
            std::slice::from_ref(w),
            &HashSet::new(),
            "",
            &width,
        );
        let (Widget::Integer(c) | Widget::Number(c)) = w.content() else {
            panic!("expected a numeric field")
        };
        let text = c.formatted.as_deref().unwrap();
        let mut room = form.widgets[0].value_width() - px(2. * (VALUE_PAD + 1.));
        let font = if c.standalone {
            assert!(form.widgets[0].bounds.size.height >= px(43. + CONTROL_HEIGHT));
            Type::Encoder(ENCODER_SMALL)
        } else {
            let button = if c.compact { COMPACT_STEP } else { STEP_WIDTH };
            room -= px(2. * (KEY_INSET + button + KEY_GAP));
            Type::Digits
        };
        if !c.unit.is_empty() {
            room -= px(UNIT_GAP) + width(&c.unit, Type::Unit);
        }
        assert!(width(text, font) <= room, "{text} {} loses digits", c.unit);
    }
}

#[test]
fn changing_a_sample_or_a_key_color_keeps_the_card_but_changing_a_caption_remeasures_it() {
    let widget = |v: Value| serde_json::from_value::<Widget>(v).unwrap();
    let clock = |unit: &str, formatted: &str| {
        widget(json!({
            "type":"number","binding":"t","label":"Time","profile":"duration","unit":unit,"formatted":formatted
        }))
    };
    assert!(clock("s", "1.2").same_layout(&clock("min", "47")));
    let selector = bank(&["Short", "Longer"], "Mode", 212);
    let mut current = selector.clone();
    current["root"]["children"][1]["text"] = json!("selected");
    let original = widget(selector);
    assert!(original.same_layout(&widget(current.clone())));
    current["label"] = json!("Operation");
    assert!(!original.same_layout(&widget(current.clone())));
    current["label"] = json!("Mode");
    current["keys"]["labels"][0] = json!("Different");
    assert!(!original.same_layout(&widget(current)));
    let text =
        |name: &str, legend: bool| widget(json!({"type":"text","legend":legend,"text":name}));
    assert!(text("A", false).same_layout(&text("BBBB", false)));
    assert!(!text("A", true).same_layout(&text("BBBB", true)));
}

#[tokio::test]
async fn a_missing_sample_cannot_move_a_wired_field_or_its_neighbor() {
    let mut engine =
        gemma::Engine::for_editor(include_str!("../../prelude.js"), catalog::BUDGET).unwrap();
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
            r#"export default {
        inputs:{v:input(number(),1)}, config:{threshold:2},
        display:[ui.number("v",{unit:"centimeters per second"}), ui.number("threshold")],
    }"#,
        )
        .await
        .unwrap();
    let graph = serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"source"},{"id":"n","kind":"meter"}],
        "connections":[{"from":{"node":"s","port":"v"},"to":{"node":"n","port":"v"}}]
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let ids = ["s".to_owned(), "n".to_owned()];
    let mut sample = |time| {
        live.refresh_at(&ids, std::time::Duration::from_secs(time))
            .unwrap();
        let mut data = live.displays(&ids).unwrap();
        let d: Display = serde_json::from_value(data.remove("n").unwrap()).unwrap();
        assert_eq!(d.error, None);
        let card = CardLayout::measured(
            "n",
            &live.interfaces()["n"],
            &d.widgets,
            &HashSet::new(),
            "",
            &width,
        );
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
fn wrapped_captions_use_the_second_line_without_stranding_the_last_word() {
    let label = "Time before the next sample is accepted";
    let form = card(
        "",
        json!([{"type":"number","binding":"hold","label":label}]),
    );
    let field = &form.widgets[0];
    let caption = field.caption.as_ref().unwrap();
    let (first, second) = caption.split_once('\n').unwrap();
    assert_eq!(format!("{first} {second}"), label);
    assert!(!second.contains('\n'));
    let a = width(first, Type::Legend);
    let b = width(second, Type::Legend);
    assert!(a.max(b) <= field.bounds.size.width);
    assert!((a - b).abs() <= width("accepted", Type::Legend));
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
    let form = card(
        &long,
        json!([
            {"type":"text","text":long, "legend":true},
            {"type":"number","binding":"time","label":long},
            {"type":"details","label":long, "children":[]}
        ]),
    );
    for short in [
        form.short_title.as_ref(),
        form.widgets[0].short_label.as_ref(),
        form.widgets[1].caption.as_ref(),
        form.widgets[2].short_label.as_ref(),
    ] {
        assert!(short.unwrap().ends_with('…'));
    }
    assert_eq!(form.widgets[1].caption.as_ref().unwrap().lines().count(), 3);
    assert!(form.widgets.iter().all(|item| item.clipped_label));
}

#[tokio::test]
async fn a_diagrams_painted_leads_meet_jacks_even_with_unequal_input_heights() {
    use crate::editor::surface::Command;
    use svgtypes::SimplePathSegment::MoveTo;
    let mut engine =
        gemma::Engine::for_editor(include_str!("../../prelude.js"), catalog::BUDGET).unwrap();
    engine
        .register(
            "contacts",
            r#"
        export default {
          inputs:{a:number(),b:number(),c:number()}, outputs:{x:number(),y:number()},
          display:()=>[
            instruments.circuit([
              [ui.legend("Positive"),ui.ports(ui.fixed(37,41,gp.div()),{input:"a"})],
              [ui.legend("Negative"),ui.ports(ui.fixed(29,68,gp.div()),{input:"b"})],
            ], ({height,centers})=>ui.ports(instruments.plate(height,p=>{
              for (const y of centers) p.line(0,y,21,y,instruments.ink);
              const y=p.output(height*0.4);
              p.line(21,y,40,y,instruments.ink);
            },40),{output:"x"})),
            ui.ports(instruments.plate(97,p=>{
              p.line(0,p.input(27),26,p.output(79),instruments.ink);
            }),{input:"c",output:"y"})
          ]
        }
    "#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&Default::default()).unwrap();
    let (spec, display) = live.template("contacts").unwrap();
    let display: Display = serde_json::from_value(display).unwrap();
    assert_eq!(display.error, None);
    let card = CardLayout::measured(
        "diagram",
        &spec,
        &display.widgets,
        &HashSet::new(),
        "",
        &width,
    );
    let Widget::Row { children, .. } = &display.widgets[0] else {
        panic!()
    };
    let Widget::Surface(s) = children[1].content() else {
        panic!()
    };
    let face = &card.widgets[0].children[1];
    let top = card.widgets[0].bounds.top() + face.bounds.top();
    let commands = &s.root.canvas.as_ref().unwrap().commands;
    assert_eq!(commands.len(), 3);
    for (i, cmd) in commands.iter().enumerate() {
        let Command::Path { d, .. } = &**cmd else {
            panic!()
        };
        let MoveTo { y, .. } = d[0] else { panic!() };
        let jack = card.ports.offset(i != 2, i % 2).y;
        assert!((jack - top - px(y as f32)).abs() < px(0.001));
        if i != 2 {
            let grid = &card.widgets[0].children[0];
            let control = grid.children[2 * i + 1].bounds;
            assert_eq!(
                card.widgets[0].bounds.top() + grid.bounds.top() + control.center().y,
                jack
            );
        }
    }
    let top = card.widgets[1].bounds.top();
    assert!((card.ports.offset(true, 2).y - top - px(27.)).abs() < px(0.001));
    assert!((card.ports.offset(false, 1).y - top - px(79.)).abs() < px(0.001));
}

pub(in crate::editor) fn check_library_card(kind: &str, definition: &catalog::NodeKind) {
    let widgets = &definition.display.widgets;
    let spec = &definition.interface;
    let mut drawers = HashSet::new();
    fn visit<'a>(widgets: &'a [Widget], f: &mut impl FnMut(&'a Widget)) {
        for w in widgets {
            f(w.content());
            match w.content() {
                Widget::Row { children, .. }
                | Widget::Column { children, .. }
                | Widget::Details { children, .. }
                | Widget::Grid { children, .. } => visit(children, f),
                _ => {}
            }
        }
    }
    visit(widgets, &mut |widget| {
        if let Widget::Details { id, label, .. } = widget {
            drawers.insert(details_target(kind, id, label));
        }
    });
    let mut closed_width = None;
    for expanded in [HashSet::new(), drawers] {
        let card = CardLayout::measured(
            kind,
            spec,
            widgets,
            &expanded,
            &definition.metadata.name,
            &width,
        );
        assert!(
            !card.needs_measurement(),
            "{kind}: sample changes require window layout"
        );
        assert_eq!(
            *closed_width.get_or_insert(card.bounds.size.width),
            card.bounds.size.width,
            "{kind} changes width when opened"
        );
        let jack = |input: bool, key: &str, y: Pixels| {
            let index = if input {
                spec.inputs
                    .get_index_of(key)
                    .unwrap_or_else(|| spec.inputs.len() + spec.variadic.get_index_of(key).unwrap())
            } else {
                spec.outputs.get_index_of(key).unwrap()
            };
            let actual = card.ports.offset(input, index).y;
            assert!(
                (actual - y).abs() < px(0.001),
                "{kind} {key} at {actual:?}, requested {y:?}"
            );
        };
        let mut stack: Vec<_> = widgets
            .iter()
            .zip(&card.widgets)
            .map(|(w, item)| (w, item, Pos::default(), card.bounds))
            .collect();
        while let Some((mut w, item, origin, parent)) = stack.pop() {
            let b = Bounds::new(origin + item.bounds.origin, item.bounds.size);
            assert!(
                b.top() >= parent.top() && b.bottom() <= parent.bottom() + px(0.001),
                "{kind} vertical overflow"
            );
            assert!(
                b.left() >= parent.left() && b.right() <= parent.right() + px(0.001),
                "{kind} horizontal overflow"
            );
            let control = match w.content() {
                Widget::ColorEditor { .. } => b.bottom() - px(18.),
                Widget::Integer(_)
                | Widget::Slider(_)
                | Widget::Number(Control {
                    standalone: false, ..
                })
                | Widget::Details { .. } => {
                    let strip = item.tray.unwrap_or_default().lip();
                    b.top() + strip + item.caption_height() + px(CONTROL_HEIGHT * 0.5)
                }
                _ => b.center().y + item.caption_height() * 0.5,
            };
            while let Widget::Ports {
                input,
                output,
                at,
                widget,
                ..
            } = w
            {
                let y = at.map_or(control, |f| b.top() + b.size.height * f);
                if let Some(name) = input {
                    jack(true, name, y);
                }
                if let Some(name) = output {
                    jack(false, name, y);
                }
                w = widget;
            }
            match w {
                Widget::Row { children, .. }
                | Widget::Column { children, .. }
                | Widget::Details { children, .. }
                | Widget::Grid { children, .. } => stack.extend(
                    children
                        .iter()
                        .zip(&item.children)
                        .map(|(w, cell)| (w, cell, b.origin, b)),
                ),
                Widget::VectorEditor { control, channels } => {
                    for (i, pair) in channels.iter().enumerate() {
                        let row = i + usize::from(control.resizable);
                        let y = b.top()
                            + px(row as f32 * (CONTROL_HEIGHT + GAP) + CONTROL_HEIGHT * 0.5);
                        if let Some(name) = &pair.input {
                            jack(true, name, y);
                        }
                        if let Some(name) = &pair.output {
                            jack(false, name, y);
                        }
                    }
                }
                Widget::Weights { inputs, .. } => {
                    for (i, key) in inputs.iter().enumerate() {
                        jack(true, key, b.top() + px((i as f32 + 0.5) * ROW));
                    }
                }
                _ => {}
            }
        }
    }
}

#[test]
fn a_long_choice_cannot_make_a_card_unbounded_or_hide_a_distinguishing_suffix() {
    let start = "group ".repeat(40);
    let labels = [format!("{start}north"), format!("{start}south")];
    let result = card("", json!([bank(&[&labels[0], &labels[1]], "Mode", 212)]));
    let item = &result.widgets[0];
    assert!(item.value_width() <= px(MAX_CAPTION));
    let keys = item.key_rows.as_ref().unwrap();
    for (label, end) in labels.iter().zip(["north", "south"]) {
        let short = &keys.short_labels[label];
        assert!(short.starts_with("group"));
        assert!(short.contains('…'));
        assert!(short.ends_with(end));
        assert!(width(short, Type::Key) + px(20.) <= item.value_width());
    }
    let wide = card("", json!([bank(&[&labels[0], &labels[1]], "", 5000)]));
    assert!(wide.widgets[0].key_rows.is_none());
}

#[test]
fn a_choice_keeps_the_part_that_distinguishes_it_from_its_neighbors() {
    let labels = ["North", "South", "West"].map(|place| format!(
        "Shared library of filters and signal processors in rack {place} connected to the same output bus for every channel"
    ));
    let layout = card(
        "",
        json!([bank(&labels.each_ref().map(String::as_str), "", 212)]),
    );
    let keys = layout.widgets[0].key_rows.as_ref().unwrap();
    for (label, place) in labels.iter().zip(["North", "South", "West"]) {
        let caption = &keys.short_labels[label];
        assert!(caption.contains(place), "{caption}");
        assert!(width(caption, Type::Key) + px(20.) <= layout.widgets[0].value_width());
    }
}

#[test]
fn a_larger_bank_never_gets_taller_when_it_gains_space() {
    let min = 32;
    for count in 1..=20 {
        let keys = vec!["i"; count];
        let mut last = f32::INFINITY;
        for n in 1..=count {
            let threshold = 4 + (min + 1) * n - 1;
            for available in [threshold - 1, threshold, threshold + 1] {
                let group = card("", json!([bank(&keys, "", available)]));
                let item = &group.widgets[0];
                let h = f32::from(item.bounds.size.height);
                assert!(
                    h <= last,
                    "{count} keys, {available}px increased from {last} to {h}"
                );
                last = h;
                if let Some(layout) = &item.key_rows {
                    for bed in layout.beds() {
                        assert!(
                            (bed.columns * min + bed.columns - 1 + 4) as f32
                                <= f32::from(bed.width) + 0.001
                        );
                    }
                }
            }
        }
    }
}
