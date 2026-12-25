use crate::common::library_node;
use crate::hand::Hand;
use crate::shown::look;
use gemma::{Engine, Graph, LiveGraph, Values};
use serde_json::{Value, json};
use std::time::Duration;

const PAPER: f64 = 364.;
const SPAN: f64 = 308.;
fn place(at: f64, value: f64) -> (f64, f64) {
    ((PAPER - SPAN) / 2. + SPAN * at, 136. - 84. * value)
}

async fn engine(kind: &str) -> Engine {
    let mut engine =
        Engine::for_editor(include_str!("../src/prelude.js"), Duration::from_secs(2)).unwrap();
    for kind in ["fixed", kind] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    engine
}

fn sample(engine: &mut Engine, keys: &Value, position: f64) -> Option<f64> {
    let config = Values::from([("keys".into(), keys.clone()), ("selected".into(), json!(0))]);
    let inputs = Values::from([("progress".into(), json!(position))]);
    engine.execute("curve", &config, &inputs).unwrap()["value"].as_f64()
}

fn samples(engine: &mut Engine, keys: &Value) -> Vec<f64> {
    (0..=200)
        .map(|i| sample(engine, keys, f64::from(i) / 200.).unwrap())
        .collect()
}

fn far(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f64::max)
}

fn mixed() -> Value {
    json!([
        {"at":0,"value":0},
        {"at":0.3,"value":1.1,"in":[-0.12,-0.2],"out":[0.12,0.2]},
        {"at":0.6,"value":0.6,"shape":"Hold"},
        {"at":0.8,"value":0.2,"shape":"Linear"},
        {"at":1,"value":1}
    ])
}

struct Bench {
    graph: Graph,
    live: LiveGraph,
}

impl Bench {
    async fn new(keys: Value, selected: usize) -> Self {
        let graph: Graph = serde_json::from_value(json!({
            "nodes":[
                {"id":"n","kind":"fixed","config":{"value":0.45}},
                {"id":"k","kind":"curve","config":{"keys":keys,"selected":selected}}
            ],
            "connections":[{"from":{"node":"n","port":"value"},"to":{"node":"k","port":"progress"}}]
        }))
        .unwrap();
        let engine = engine("curve").await;
        let live = engine.live(&graph).unwrap();
        Self { graph, live }
    }

    fn act(&mut self, name: &str, event: Value) -> Value {
        let patch = self.live.ui_action("k", name, &event).unwrap();
        self.graph.nodes[1].config.extend(patch.clone());
        self.live.update(&self.graph).unwrap();
        json!(patch)
    }

    fn move_to(&mut self, (x, y): (f64, f64), (dx, dy): (f64, f64), begin: bool) -> Value {
        let event = json!({"gesture":"drag","begin":begin,"x":x + dx,"y":y + dy,"dx":dx,"dy":dy});
        self.act("edit", event)
    }

    fn press(&mut self, at: f64, value: f64) -> Value {
        self.move_to(place(at, value), (0., 0.), true)
    }

    fn right_press(&mut self, at: f64, value: f64) -> Value {
        let display = self.display();
        let action = &display["widgets"][0]["children"][1]["root"]["rightPress"]["name"];
        let (x, y) = place(at, value);
        let event = json!({"gesture":"press","begin":true,"x":x,"y":y});
        self.act(action.as_str().unwrap(), event)
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        let (a, b) = (place(from.0, from.1), place(to.0, to.1));
        self.move_to(a, (0., 0.), true);
        for part in [0.3, 1.] {
            self.move_to(a, (part * (b.0 - a.0), part * (b.1 - a.1)), false);
        }
    }

    fn keys(&self) -> Value {
        self.graph.nodes[1].config["keys"].clone()
    }

    fn selected(&self) -> u64 {
        self.graph.nodes[1].config["selected"].as_u64().unwrap()
    }

    fn display(&mut self) -> Value {
        self.live.refresh(&["k".into()]).unwrap();
        let display = look(&mut self.live, &["k".into()], None).displays["k"].clone();
        assert!(display["error"].is_null(), "{display}");
        json!(display)
    }
}

#[tokio::test]
async fn a_curve_passes_through_its_keys_and_holds_its_ends() {
    let mut engine = engine("curve").await;
    let keys = mixed();
    for (position, value) in [
        (-1e300, 0.),
        (-0.1, 0.),
        (0., 0.),
        (0.3, 1.1),
        (0.6, 0.6),
        (0.7999999999999999, 0.6),
        (0.8, 0.2),
        (0.9, 0.6),
        (1., 1.),
        (7., 1.),
    ] {
        let got = sample(&mut engine, &keys, position).unwrap();
        assert!((got - value).abs() < 1e-12, "{position}: {got}");
    }
    let curve = samples(&mut engine, &keys);
    assert!(
        curve.iter().any(|&v| v > 1.1),
        "the arms carry it past its key"
    );
    assert!(curve.windows(2).all(|w| (w[0] - w[1]).abs() < 0.41));

    for (out, into, at, value) in [
        ([0.25, 0.1], [-0.75, 0.], 0.5, 0.8024033877399112),
        ([0.68, -0.5], [-0.68, 0.5], 0.5, 0.5),
    ] {
        let keys = json!([{"at":0,"value":0,"out":out},{"at":1,"value":1,"in":into}]);
        let got = sample(&mut engine, &keys, at).unwrap();
        assert!((got - value).abs() < 1e-9, "{got}");
    }
    let steep = json!([{"at":0,"value":0,"out":[1,0]},{"at":1,"value":1,"in":[-1,0]}]);
    let curve = samples(&mut engine, &steep);
    assert!(curve.windows(2).all(|w| w[0] <= w[1]), "{curve:?}");
    assert!((curve[100] - 0.5).abs() < 1e-9);

    let nothing = engine.execute("curve", &Values::new(), &Values::new());
    assert!(nothing.unwrap()["value"].is_null());
}

#[tokio::test]
async fn keyframes_reject_broken_settings_with_a_reason() {
    let mut engine = engine("curve").await;
    for (keys, selected, reason) in [
        (json!([]), 0, "two keys"),
        (json!([{"at":0,"value":0}]), 0, "two keys"),
        (
            json!([{"at":0.5,"value":0},{"at":0.5,"value":1}]),
            0,
            "in order",
        ),
        (
            json!([{"at":0,"value":0},{"at":1.5,"value":1}]),
            0,
            "between 0 and 1",
        ),
        (
            json!([{"at":0,"value":0},{"at":1,"value":4}]),
            0,
            "between -0.5 and 1.5",
        ),
        (
            json!([{"at":0,"value":0,"out":[-0.1,0]},{"at":1,"value":1}]),
            0,
            "arms",
        ),
        (
            json!([{"at":0,"value":0,"shape":"wavy"},{"at":1,"value":1}]),
            0,
            "shape",
        ),
        (
            json!([{"at":0,"value":0},{"at":1,"value":1}]),
            2,
            "one of the keys",
        ),
    ] {
        let config = Values::from([
            ("keys".into(), keys.clone()),
            ("selected".into(), json!(selected)),
        ]);
        let error = engine.resolve("curve", &config).unwrap_err().to_string();
        assert!(error.contains(reason), "{keys}: {error}");
    }
}

#[tokio::test]
async fn a_press_on_the_wire_adds_a_key_that_changes_nothing_until_it_moves() {
    let mut engine = engine("curve").await;
    for at in [0.12, 0.3 + 0.1, 0.7, 0.9] {
        let mut bench = Bench::new(mixed(), 0).await;
        let before = samples(&mut engine, &bench.keys());
        let value = sample(&mut engine, &bench.keys(), at).unwrap();
        bench.press(at, value);
        let keys = bench.keys();
        assert_eq!(keys.as_array().unwrap().len(), 6, "{at}");
        let held = &keys[bench.selected() as usize];
        assert!((held["at"].as_f64().unwrap() - at).abs() < 0.02, "{held}");
        assert!(far(&before, &samples(&mut engine, &keys)) < 1e-9, "{at}");
        let up = bench.move_to(place(at, value), (0., -21.), false);
        let moved = &up["keys"][bench.selected() as usize];
        assert!(
            (moved["value"].as_f64().unwrap() - value - 0.25).abs() < 0.0051,
            "{moved}"
        );
    }
    let short = json!([{"at":0.4,"value":0.2},{"at":0.9,"value":0.8}]);
    let mut bench = Bench::new(short.clone(), 1).await;
    bench.press(0.1, 0.2);
    assert_eq!(
        (bench.selected(), bench.keys().as_array().unwrap().len()),
        (0, 3)
    );
    assert!(
        far(
            &samples(&mut engine, &short),
            &samples(&mut engine, &bench.keys())
        ) < 1e-9
    );
    assert_eq!(bench.press(0.5, -0.4), json!({}));
}

#[tokio::test]
async fn keys_follow_the_hand_and_stop_at_their_neighbors_and_the_paper() {
    let mut bench = Bench::new(mixed(), 0).await;
    assert_eq!(bench.press(0.3, 1.1), json!({"selected":1}));
    assert_eq!(
        bench.press(0.3, 1.1),
        json!({}),
        "a press alone moves nothing"
    );
    bench.drag((0.3, 1.1), (0.4, 0.7));
    assert_eq!(bench.keys()[1]["at"], 0.4);
    assert_eq!(bench.keys()[1]["value"], 0.7);
    bench.drag((0.4, 0.7), (3., 9.));
    assert_eq!(bench.keys()[1]["at"], 0.599);
    assert_eq!(bench.keys()[1]["value"], 1.5);
    bench.drag((0.599, 1.5), (-3., -9.));
    assert_eq!(bench.keys()[1]["at"], 0.001);
    assert_eq!(bench.keys()[1]["value"], -0.5);

    let mut bench = Bench::new(mixed(), 1).await;
    let a = place(0.3, 1.1);
    bench.move_to(a, (0., 0.), true);
    bench.move_to(a, (90., 60.), false);
    assert_ne!(bench.keys(), mixed());
    bench.move_to(a, (0., 0.), false);
    assert_eq!(bench.keys(), mixed());

    bench.drag((0.3, 1.1), (0.3, 1.02));
    assert_eq!(bench.keys()[1]["value"], 1);
}

#[tokio::test]
async fn a_handle_bends_alone_and_a_right_press_lines_it_up_with_the_other() {
    let line = |key: &Value| {
        let arm = |side: &str| [0, 1].map(|i| key[side][i].as_f64().unwrap());
        let ([a, b], [c, d]) = (arm("in"), arm("out"));
        (a * d - b * c).abs() / (a.hypot(b) * c.hypot(d))
    };
    let keys = json!([{"at":0,"value":0},{"at":0.5,"value":0.5},{"at":1,"value":1}]);
    let mut bench = Bench::new(keys, 1).await;
    bench.drag((0.5 + 0.21, 0.5), (0.6, 0.9));
    let key = bench.keys()[1].clone();
    assert_eq!(
        (&key["out"], &key["in"]),
        (&json!([0.1, 0.4]), &Value::Null)
    );
    bench.right_press(0.5 - 0.21, 0.5);
    let key = bench.keys()[1].clone();
    assert_eq!(key["out"], json!([0.1, 0.4]));
    assert!(line(&key) < 1e-9, "{key}");
    let [x, y] = [0, 1].map(|i| key["in"][i].as_f64().unwrap());
    assert!(
        ((x * SPAN).hypot(y * 84.) - 0.21 * SPAN).abs() < 0.1,
        "{key}"
    );
    assert_eq!(bench.selected(), 1);

    let before = bench.keys()[1]["in"].clone();
    bench.drag((0.6, 0.9), (0.7, 0.2));
    let key = bench.keys()[1].clone();
    assert_eq!(key["in"], before);
    assert!(line(&key) > 0.1, "{key}");

    let out = bench.keys()[1]["out"].clone();
    let tip = (
        0.5 + out[0].as_f64().unwrap(),
        0.5 + out[1].as_f64().unwrap(),
    );
    bench.drag(tip, (-2., 0.5));
    let [x, y] = [0, 1].map(|i| bench.keys()[1]["out"][i].as_f64().unwrap());
    assert!(x >= 0. && (x * SPAN).hypot(y * 84.) > 14.9, "{x} {y}");
    bench.drag((0.5 + x, 0.5 + y), (4., 9.));
    assert_eq!(bench.keys()[1]["out"], json!([0.5, 1]));
    bench.drag((1. - 0.21, 1.), (0.8, 0.6));
    assert_eq!(bench.selected(), 1);
    assert!((bench.keys()[2]["in"][1].as_f64().unwrap() + 0.4).abs() < 0.001);
}

#[tokio::test]
async fn the_strips_and_keys_serve_the_chosen_key() {
    let mut engine = engine("curve").await;
    let mut bench = Bench::new(mixed(), 1).await;
    for (form, shape, middle) in [
        ("Hold", "Hold", 1.1),
        ("Linear", "Linear", 0.85),
        ("Smooth", "Bezier", 0.85),
        ("Settle", "Bezier", 0.6625),
        ("Overshoot", "Bezier", 0.56875),
    ] {
        bench.act("shape", json!({"data":form}));
        assert_eq!(bench.keys()[1]["shape"], shape);
        let found = sample(&mut engine, &bench.keys(), 0.45).unwrap();
        assert!((found - middle).abs() < 1e-9, "{form}: {found}");
    }
    assert_eq!(bench.act("shape", json!({"data":"Overshoot"})), json!({}));
    bench.act("shape", json!({"data":"Smooth"}));
    bench.press(1., 1.);
    bench.act("shape", json!({"data":"Hold"}));
    assert_eq!(bench.keys()[3]["shape"], "Hold");
    bench.press(0.6, 0.6);
    bench.drag((0.474, 0.6), (0.474, 0.85));
    assert_eq!(bench.keys()[2]["in"], json!([-0.126, 0.25]));
    assert!(bench.keys()[2].get("out").is_none());

    let mut bench = Bench::new(mixed(), 1).await;
    let before = samples(&mut engine, &bench.keys());
    bench.act("add", json!({}));
    assert_eq!(bench.selected(), 2);
    assert_eq!(bench.keys()[2]["at"], 0.45);
    assert!(far(&before, &samples(&mut engine, &bench.keys())) < 1e-9);
    for left in [5, 4, 3, 2] {
        bench.act("remove", json!({}));
        assert_eq!(bench.keys().as_array().unwrap().len(), left);
    }
    assert_eq!(bench.act("remove", json!({})), json!({}), "two keys stay");
}

#[tokio::test]
async fn a_right_press_removes_only_the_dot_under_the_pointer() {
    let mut bench = Bench::new(mixed(), 1).await;
    for (x, y) in [(0.5, -0.4), (0.7, 0.6), (0.42, 1.3)] {
        assert_eq!(bench.right_press(x, y), json!({}));
    }
    bench.right_press(0.8, 0.2);
    assert_eq!(bench.selected(), 1);
    assert_eq!(bench.keys()[3]["at"], 1);
    bench.right_press(0., 0.);
    assert_eq!(bench.selected(), 0);
    assert_eq!(bench.keys()[0]["at"], 0.3);
    bench.right_press(0.3, 1.1);
    assert_eq!(bench.keys()[0]["at"], 0.6);
    assert_eq!(bench.right_press(1., 1.), json!({}));
    assert_eq!(bench.keys().as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn the_pad_moves_only_the_selected_dot_one_axis_at_a_time() {
    let mut bench = Bench::new(mixed(), 0).await;
    bench.press(0.3, 1.1);
    let mut expected = mixed();
    for (dx, dy, shift, x, y) in [
        (1, 0, false, 0.31, 1.1),
        (0, -1, false, 0.31, 1.09),
        (-1, 0, true, 0.309, 1.09),
        (0, 1, true, 0.309, 1.091),
    ] {
        bench.act("nudge", json!({"data":{"dx":dx,"dy":dy},"shift":shift}));
        expected[1]["at"] = json!(x);
        expected[1]["value"] = json!(y);
        assert_eq!(bench.keys(), expected);
        assert_eq!(bench.selected(), 1);
    }
    let keys = json!([{"at":0,"value":0},{"at":0.995,"value":1.49999},{"at":1,"value":1}]);
    let mut bench = Bench::new(keys, 1).await;
    let right = json!({"data":{"dx":1,"dy":0}});
    bench.act("nudge", right.clone());
    assert_eq!(bench.keys()[1], json!({"at":0.999,"value":1.49999}));
    assert_eq!(bench.act("nudge", right), json!({}));
    bench.act("nudge", json!({"data":{"dx":0,"dy":1}}));
    assert_eq!(bench.keys()[1]["value"], 1.5);
}

#[tokio::test]
async fn number_fields_edit_the_chosen_key_inside_the_list() {
    let mut bench = Bench::new(mixed(), 2).await;
    let display = bench.display();
    let [_, x, y] = display["widgets"][1]["children"]
        .as_array()
        .unwrap()
        .as_slice()
    else {
        panic!("{display}")
    };
    let fields = [x, y].map(|field| &field["root"]["edit"]);
    assert_eq!(
        (&fields[0]["path"], &fields[0]["text"]),
        (&json!("/2/at"), &json!("0.6"))
    );
    let rules = &fields[0]["rules"];
    assert_eq!(
        (&rules["min"], &rules["max"]),
        (&json!(0.301), &json!(0.799))
    );
    let mut edit = |field: &Value, gesture: Value| {
        let mut event = gesture;
        event["begin"] = true.into();
        for key in ["binding", "path", "rules"] {
            event[key] = field[key].clone();
        }
        bench.act("$gemma.edit", event);
        bench.keys()
    };
    let mut expected = mixed();
    for (field, text, key, value) in [
        (0, "0.5", "at", 0.5),
        (0, "2", "at", 0.799),
        (1, "-0.25", "value", -0.25),
    ] {
        expected[2][key] = json!(value);
        assert_eq!(edit(fields[field], json!({"text":text})), expected);
    }
    let pulled = edit(fields[1], json!({"pixels":40,"room":100,"fine":1}));
    assert!(pulled[2]["value"].as_f64().unwrap() > -0.25, "{pulled}");
}

#[tokio::test]
async fn guide_numbers_stay_put_as_the_end_keys_cross_them() {
    let keys = json!([{"at":0,"value":0},{"at":1,"value":1}]);
    let mut bench = Bench::new(keys, 1).await;
    let guides = |display: Value| {
        let plot = &display["widgets"][0]["children"][1]["root"]["children"][0];
        plot["canvas"]["commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|cmd| cmd["op"] == "text")
            .map(|cmd| json!([cmd["text"], cmd["x"], cmd["y"]]))
            .collect::<Vec<_>>()
    };
    let initial = guides(bench.display());
    assert_eq!(initial.len(), 3);
    for (at, from, to) in [(0., 0., 0.12), (0., 0.12, 1.12), (1., 1., -0.14)] {
        bench.drag((at, from), (at, to));
        assert_eq!(bench.keys()[at as usize]["value"], to);
        assert_eq!(guides(bench.display()), initial);
    }
}

#[tokio::test]
async fn the_bead_stands_on_the_wire_and_no_state_moves_the_card() {
    fn layout_of(widget: &Value) -> Value {
        if let Some(children) = widget["children"].as_array() {
            return json!([
                widget["gap"],
                children.iter().map(layout_of).collect::<Vec<_>>()
            ]);
        }
        let slot = widget
            .get("widget")
            .or_else(|| widget.get("face"))
            .unwrap_or(widget);
        json!([widget["ends"], slot["width"], slot["height"]])
    }
    let mut layout = None;
    let mut bench = Bench::new(mixed(), 0).await;
    let whole = bench.graph.clone();
    for selected in 0..5 {
        bench.graph = whole.clone();
        let config = &mut bench.graph.nodes[1].config;
        config.insert("selected".into(), json!(selected));
        for position in [
            Some(0.2),
            Some(0.45),
            Some(0.7),
            Some(0.95),
            Some(-3.),
            None,
        ] {
            if let Some(position) = position {
                bench.graph.nodes[0]
                    .config
                    .insert("value".into(), json!(position));
            } else {
                bench.graph.connections.clear();
            }
            bench.live.update(&bench.graph).unwrap();
            let display = bench.display();
            let value = bench.live.results()["k"]["value"].as_f64();
            let found: Vec<_> = display["widgets"]
                .as_array()
                .unwrap()
                .iter()
                .map(layout_of)
                .collect();
            assert_eq!(
                *layout.get_or_insert(found.clone()),
                found,
                "{selected} {position:?}"
            );
            let works = display["widgets"][0]["children"][1]["root"]["children"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|part| part["children"][0]["canvas"]["commands"].as_array())
                .next_back()
                .unwrap();
            let bead = works.iter().find(|part| part["fill"] == "#6d1509");
            let Some(position) = position else {
                assert!(bead.is_none());
                continue;
            };
            let value = value.unwrap();
            let bead = bead.unwrap();
            let radius = bead["radius"].as_f64().unwrap();
            let x = bead["x"].as_f64().unwrap() + radius;
            let y = bead["y"].as_f64().unwrap() + radius;
            let (at, height) = place(position, value);
            assert!((y - height).abs() < 1e-9, "{position}");
            if (0.0..=1.0).contains(&position) {
                assert!((x - at).abs() < 1e-9, "{position}");
            } else {
                assert!(x < place(0., value).0);
            }
        }
    }
}

#[tokio::test]
async fn an_edited_curve_survives_saving_and_reopening() {
    let mut bench = Bench::new(mixed(), 0).await;
    bench.drag((0.3, 1.1), (0.25, 0.9));
    bench.press(0.9, 0.6);
    bench.act("shape", json!({"data":"Overshoot"}));
    let text = serde_json::to_string(&bench.graph).unwrap();
    let graph: Graph = serde_json::from_str(&text).unwrap();
    let engine = engine("curve").await;
    let mut live = engine.live(&graph).unwrap();
    live.refresh(&["k".into()]).unwrap();
    let again = json!(look(&mut live, &["k".into()], None).displays["k"]);
    let before = bench.display();
    for part in ["widgets", "output", "input"] {
        assert_eq!(again[part], before[part], "{part}");
    }
    assert_eq!(json!(graph.nodes[1].config["keys"]), bench.keys());
}

#[tokio::test]
async fn remap_scales_a_unit_input_and_preserves_overshoot() {
    let mut engine = engine("linear-interpolate").await;
    for (value, low, high, expected) in [
        (0., -90., 90., -90.),
        (1., 0.1, 0.7, 0.7),
        (0.25, 0., 360., 90.),
        (0.25, 1., -1., 0.5),
        (0.7, 3., 3., 3.),
        (1.5, 0., 100., 150.),
        (-0.5, 0., 100., -50.),
    ] {
        let config = Values::from([("toLow".into(), json!(low)), ("toHigh".into(), json!(high))]);
        let inputs = Values::from([("progress".into(), json!(value))]);
        let output = engine
            .execute("linear-interpolate", &config, &inputs)
            .unwrap();
        assert_eq!(output["result"].as_f64(), Some(expected));
    }
    for name in ["progress", "toLow", "toHigh"] {
        let mut inputs = Values::from([("progress".into(), json!(0.5))]);
        inputs.insert(name.into(), Value::Null);
        let output = engine
            .execute("linear-interpolate", &Values::new(), &inputs)
            .unwrap();
        assert!(output["result"].is_null());
    }
}

#[tokio::test]
async fn range_places_a_value_between_two_ends() {
    let mut engine = engine("range").await;
    for (value, low, high, expected) in [
        (-90., -90., 90., Some(0.)),
        (0.7, 0.1, 0.7, Some(1.)),
        (0.5, 1., -1., Some(0.25)),
        (150., 0., 100., Some(1.5)),
        (0., -1.7e308, 1.7e308, Some(0.5)),
        (1., 1., 1., Some(0.)),
    ] {
        let config = Values::from([("low".into(), json!(low)), ("high".into(), json!(high))]);
        let inputs = Values::from([("value".into(), json!(value))]);
        let output = engine.execute("range", &config, &inputs).unwrap();
        assert_eq!(output["progress"].as_f64(), expected);
    }
}

#[tokio::test]
async fn points_of_a_tone_curve_come_with_a_pull_on_the_line_and_go_with_a_right_press() {
    let engine = engine("curves").await;
    let card = json!({"nodes":[{"id":"card","kind":"curves","config":{"channel":"Red","selected":0}}],"connections":[]});
    let mut hand = Hand::new(engine, serde_json::from_value(card).unwrap());
    let close = |points: &Value, wanted: [[f64; 2]; 3]| {
        let found: Vec<[f64; 2]> = serde_json::from_value(points.clone()).unwrap();
        let near = |(a, b): (&[f64; 2], &[f64; 2])| (0..2).all(|i| (a[i] - b[i]).abs() < 0.01);
        assert!(found.iter().zip(&wanted).all(near), "{found:?}");
    };
    let pull = |action, i, [dx, dy]: [f64; 2]| {
        (
            action,
            json!({"gesture":"drag","begin":i,"data":{"at":0.5,"i":1},"x":6,"y":6,"dx":dx,"dy":dy}),
        )
    };
    for way in [[0., 0.], [17.4, -42.6]] {
        let (action, event) = pull("add", way == [0., 0.], way);
        hand.act(action, event);
    }
    close(hand.setting("red"), [[0., 0.], [0.6, 0.7], [1., 1.]]);
    for way in [[0., 0.], [900., -900.]] {
        let (action, event) = pull("pull", way == [0., 0.], way);
        hand.act(action, event);
    }
    close(hand.setting("red"), [[0., 0.], [0.996, 1.], [1., 1.]]);
    assert_eq!(hand.setting("selected"), 1);
    for left in [2, 2] {
        hand.act("remove", json!({"data":{"i":0}}));
        assert_eq!(hand.setting("red").as_array().unwrap().len(), left);
    }
    assert_eq!(hand.setting("selected"), 0);
}

#[tokio::test]
async fn a_color_wheel_leans_toward_the_pointer_and_rests_in_its_middle() {
    let engine = engine("color-wheels").await;
    let card = json!({"nodes":[{"id":"card","kind":"color-wheels","config":{}}],"connections":[]});
    let mut hand = Hand::new(engine, serde_json::from_value(card).unwrap());
    let pull = |key, x, dx, shift| json!({"gesture":"drag","begin":dx == 0.,"data":{"key":key},"x":x,"y":56,"dx":dx,"dy":0,"shift":shift});
    hand.act("turn", pull("shadows", 103., 0., false));
    assert_eq!(*hand.setting("shadows"), json!([1, 0, 0]));
    hand.act("turn", pull("shadows", 58., 0., false));
    assert_eq!(*hand.setting("shadows"), json!([1, 1, 1]));
    for shift in [false, true] {
        hand.act("turn", pull("shadows", 60., 0., shift));
        assert_eq!(*hand.setting("shadows"), json!([1, 1, 1]));
        hand.act("turn", pull("shadows", 60., 2., shift));
        assert_eq!(hand.setting("shadows")[1] == 1, !shift);
    }
    hand.act("slide", pull("middleLevel", 102.5, 0., false));
    assert_eq!(*hand.setting("middleLevel"), 0.5);
    hand.act("slide", pull("middleLevel", 74., 0., false));
    assert_eq!(*hand.setting("middleLevel"), 0);
}
