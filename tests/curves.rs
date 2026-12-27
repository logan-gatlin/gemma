use crate::common::{library_node, refused};
use crate::hand::Hand;
use gemma::{Engine, Values};
use serde_json::{Value, json};
use std::time::Duration;

const PAPER: f64 = 364.;
const SPAN: f64 = 308.;
fn place(at: f64, value: f64) -> (f64, f64) {
    ((PAPER - SPAN) / 2. + SPAN * at, 172. - 84. * value)
}

async fn engine(kind: &str) -> Engine {
    let mut engine =
        Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(2)).unwrap();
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

struct Bench(Hand);

impl Bench {
    async fn new(keys: Value, selected: usize) -> Self {
        let node = json!({"kind":"curve","settings":{"keys":keys,"selected":selected}});
        let graph = serde_json::from_value(json!({"nodes":{"k":node}})).unwrap();
        Self(Hand::new(engine("curve").await, graph))
    }

    fn under(&mut self, way: &str, (x, y): (f64, f64)) -> String {
        let grips = self.0.grips(way);
        let near = |(_, at): &&(String, [f64; 2])| (at[0] - x).hypot(at[1] - y) < 9.;
        let grip = grips.iter().rev().find(near).unwrap_or(&grips[0]);
        grip.0.clone()
    }

    fn pull(&mut self, from: (f64, f64), ways: &[[f64; 2]]) -> Value {
        let grip = self.under("drag", from);
        self.0.drag(&grip, from.into(), ways)
    }

    fn press(&mut self, at: f64, value: f64) -> Value {
        self.pull(place(at, value), &[])
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        let (a, b) = (place(from.0, from.1), place(to.0, to.1));
        let way = [b.0 - a.0, b.1 - a.1];
        self.pull(a, &[way.map(|n| 0.3 * n), way]);
    }

    fn right_press(&mut self, at: f64, value: f64) -> Value {
        let grip = self.under("rightPress", place(at, value));
        self.0.act(&grip, json!({}))
    }

    fn keys(&self) -> Value {
        self.0.setting("keys").clone()
    }

    fn selected(&self) -> u64 {
        self.0.setting("selected").as_u64().unwrap()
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
    for (keys, reason) in [
        (json!([]), "two keys"),
        (json!([{"at":0,"value":0}]), "two keys"),
        (
            json!([{"at":0.5,"value":0},{"at":0.5,"value":1}]),
            "in order",
        ),
        (
            json!([{"at":0,"value":0},{"at":1.5,"value":1}]),
            "between 0 and 1",
        ),
        (
            json!([{"at":0,"value":0},{"at":1,"value":4}]),
            "between -0.5 and 1.5",
        ),
        (
            json!([{"at":0,"value":0,"out":[-0.1,0]},{"at":1,"value":1}]),
            "Arms must not",
        ),
        (
            json!([{"at":0,"value":0,"shape":"wavy"},{"at":1,"value":1}]),
            "shape",
        ),
    ] {
        let error = refused(&mut engine, "curve", &json!({"keys": keys}));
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
        let held = keys[bench.selected() as usize]["at"].as_f64().unwrap();
        bench.pull(place(held, value), &[[0., -21.]]);
        let moved = &bench.keys()[bench.selected() as usize];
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
    let changed = bench.pull(place(0.3, 1.1), &[[90., 60.], [0., 0.]]);
    assert_eq!(changed["keys"], mixed());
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
async fn the_keys_below_the_curve_serve_the_chosen_point() {
    let mut engine = engine("curve").await;
    let mut bench = Bench::new(mixed(), 1).await;
    let press = |bench: &mut Bench, i: usize| {
        let keys = bench.0.grips("press");
        bench.0.act(&keys[i].0, json!({}));
        keys.len()
    };
    for (i, middle) in [1.1, 0.85, 0.85, 0.6625, 0.56875].into_iter().enumerate() {
        press(&mut bench, i);
        let found = sample(&mut engine, &bench.keys(), 0.45).unwrap();
        assert!((found - middle).abs() < 1e-9, "{i}: {found}");
    }
    let before = samples(&mut engine, &bench.keys());
    press(&mut bench, 5);
    assert_eq!(
        (bench.selected(), &bench.keys()[2]["at"]),
        (2, &json!(0.45))
    );
    assert!(far(&before, &samples(&mut engine, &bench.keys())) < 1e-9);
    for left in [5, 4, 3, 2] {
        press(&mut bench, 6);
        assert_eq!(bench.keys().as_array().unwrap().len(), left);
    }

    let close = json!([{"at":0,"value":0},{"at":0.995,"value":1.49999},{"at":1,"value":1}]);
    let mut bench = Bench::new(close, 1).await;
    let free = press(&mut bench, 7);
    assert_eq!(press(&mut bench, 7), free - 1);
    assert_eq!(bench.0.grips("press").len(), free - 3);
    assert_eq!(bench.keys()[1], json!({"at":0.999,"value":1.5}));
}

#[tokio::test]
async fn a_right_press_removes_a_dot_until_two_are_left() {
    let mut bench = Bench::new(mixed(), 1).await;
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
    let card =
        json!({"nodes":{"card":{"kind":"curves","settings":{"channel":"Red","selected":0}}}});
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
    let card = json!({"nodes":{"card":{"kind":"color-wheels"}}});
    let mut hand = Hand::new(engine, serde_json::from_value(card).unwrap());
    let (wheel, [x, y]) = &hand.grips("drag")[0];
    hand.drag(wheel, [x + 47., *y], &[]);
    assert_eq!(*hand.setting("shadows"), json!([1, 0, 0]));
    let wheel = &hand.grips("drag")[0].0;
    hand.drag(wheel, [x + 2., *y], &[]);
    assert_eq!(*hand.setting("shadows"), json!([1, 1, 1]));
    for fine in [1., 0.1] {
        let (grip, [x, y]) = &hand.grips("drag")[1];
        for dx in [0., 2.] {
            let event = json!({"gesture":"drag","begin":dx == 0.,"x":x + 4. + dx,"y":y,"dx":dx,"dy":0,"fine":fine});
            hand.act(grip, event);
            assert_eq!(hand.setting("shadows")[1] == 1, dx == 0. || fine == 1.);
        }
    }
    hand.set(json!({"shadows":[1,1,1,0.25]}));
    let (grip, at) = &hand.grips("drag")[1];
    hand.drag(grip, *at, &[[50., 0.]]);
    assert_eq!(*hand.setting("shadows"), json!([1, 0, 0, 0.25]));
    for (x, level) in [(103.5, 0.5), (74., 0.)] {
        let slider = &hand.grips("drag")[6].0;
        hand.drag(slider, [x, 15.], &[]);
        assert_eq!(*hand.setting("middleLevel"), level);
    }
}
