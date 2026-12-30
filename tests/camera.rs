use crate::common::{graph, library_node};
use crate::fixture::Fixture;
use crate::hand::Hand;
use gemma::{Engine, Values};
use serde_json::{Value, json};
use std::time::Duration;

const ROOT: &str = env!("GEMMA_TEST_ROOT");

async fn library(kind: &str) -> Engine {
    let mut engine = Engine::new().unwrap();
    engine.register(kind, library_node(kind)).await.unwrap();
    engine
}

fn values(value: Value) -> Values {
    serde_json::from_value(value).unwrap()
}

fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b))
        }
        (Value::Number(a), Value::Number(b)) => {
            let [a, b] = [a, b].map(|n| n.as_f64().unwrap());
            (a - b).abs() <= 1e-9 * b.abs().max(1.)
        }
        _ => a == b,
    }
}

#[tokio::test]
async fn a_camera_takes_over_what_is_wired_and_knows_what_is_up() {
    let mut engine = library("camera").await;
    let mut made = |settings: Value, inputs: Value| {
        let made = engine.execute("camera", &values(settings), &values(inputs));
        made.map(|made| made["camera"][0].clone())
    };
    let lens = json!({"lens":"Orthographic","angle":40,"height":11,"frame":[8, 9],"clip":[1, 2],"shift":[0.5, 0]});
    let camera = made(json!({}), json!({"position":[1, 2, 3],"lens":lens})).unwrap();
    assert_eq!(camera["position"], json!([1, 2, 3]));
    for (name, value) in lens.as_object().unwrap() {
        assert_eq!(camera[name], *value, "{name}");
    }
    for input in ["position", "target", "lens"] {
        let missing = made(json!({}), json!({input: null})).unwrap();
        assert!(missing.is_null(), "{input}");
    }
    for (height, up) in [(5, [0, 0, -1]), (-5, [0, 0, 1])] {
        let camera = made(json!({"position":[0, height, 0]}), json!({})).unwrap();
        assert!(close(&camera["up"], &json!(up)), "{height}: {camera}");
    }
    let on_target = json!({"position":[1, 2, 3],"target":[1, 2, 3]});
    let refused = made(on_target, json!({})).unwrap_err();
    assert!(refused.to_string().contains("the same point"), "{refused}");
}

#[tokio::test]
async fn landmarks_fall_where_the_lens_puts_them() {
    let mut engine = library("project-point").await;
    let mut project = |camera: &Value, point: Value| {
        let inputs = values(json!({"camera": camera, "place": point}));
        let made = engine.execute("project-point", &Values::new(), &inputs);
        let made = made.unwrap();
        json!([made["position"][0], made["depth"][0], made["visible"][0]])
    };
    let shared = [
        ([0., 0., 0.], [0., 0.], 10., true),
        ([10., 5., 0.], [50., 25.], 10., true),
        ([20., 10., 0.], [100., 50.], 10., true),
        ([-20., -10., 0.], [-100., -50.], 10., true),
        ([20.001, 0., 0.], [100.005, 0.], 10., false),
        ([0., 0., 9.], [0., 0.], 1., true),
        ([0., 0., 9.001], [0., 0.], 0.999, false),
        ([0., 0., -90.], [0., 0.], 100., true),
        ([0., 0., -90.001], [0., 0.], 100.001, false),
    ];
    let perspective = [
        ([10., 5., -10.], [25., 12.5], 20., true),
        ([30., 0., -20.], [50., 0.], 30., true),
        ([3., 0., 10.], [100_000., 0.], 0., false),
        ([3., 0., 12.], [100_000., 0.], -2., false),
        ([-3., 0., 12.], [-100_000., 0.], -2., false),
        ([0., 0., 10.], [0., -100_000.], 0., false),
    ];
    let orthographic = [
        ([10., 5., -50.], [50., 25.], 60., true),
        ([10., 5., 12.], [50., 25.], -2., false),
        ([0., 0., 10.], [0., 0.], 0., false),
    ];
    for (lens, own) in [
        ("Perspective", &perspective[..]),
        ("Orthographic", &orthographic),
    ] {
        let camera = json!({
            "position": [0, 0, 10], "target": [0, 0, 0], "lens": lens, "angle": 90, "height": 20,
            "frame": [200, 100], "clip": [1, 100], "up": [0, 1, 0], "shift": [0, 0],
        });
        for &(point, position, depth, visible) in shared.iter().chain(own) {
            let found = project(&camera, json!(point));
            let expected = json!([position, depth, visible]);
            assert!(close(&found, &expected), "{lens} {point:?}: {found}");
        }
    }
    let camera = json!({
        "position":[0, 0, 10],"target":[0, 0, 0], "up": [0, 1, 0], "lens": "Perspective",
        "angle": 40, "height": 600, "frame": [1920, 1080], "clip": [1, 100_000], "shift": [0, 0],
    });
    assert_eq!(
        project(&camera, json!([0, 0, 0])),
        json!([[0, 0], 10, true])
    );
    for (camera, point) in [(camera, Value::Null), (Value::Null, json!([0, 0, 0]))] {
        assert_eq!(project(&camera, point), json!([null, null, null]));
    }
}

async fn probe(code: &str) -> Values {
    let mut engine = Engine::new().unwrap();
    let source = format!(
        "import {{ cameras, covered, depthMatrix, mapSize, project, projectLine, unproject, viewOf }} from '{ROOT}/libraries/scene/view.ts';
        let seed = 1;
        const random = (from, to) => from + (to - from) * ((seed = seed * 48271 % 2147483647) / 2147483647);
        export default class {{ static test = 'out found:unknown'; execute() {{ return [(() => {{ {code} }})()]; }} }};"
    );
    engine.fixture("probe", source).unwrap();
    let nothing = Values::new();
    let result = engine.execute("probe", &nothing, &nothing);
    result.unwrap()
}

#[tokio::test]
async fn the_matrix_the_inverse_and_the_projection_are_one_camera() {
    let result = probe(
        "const point = () => [0, 1, 2].map(() => random(-10, 10));
        const far = (a, b) => Math.max(...a.map((n, i) => Math.abs(n - b[i]) / Math.max(1, Math.abs(b[i]))));
        let checked = 0, worst = 0;
        for (let i = 0; i < 4000; i++) {
          const camera = viewOf({
            position: point(), target: point(), up: point(), lens: ['Perspective', 'Orthographic'][i % 2], angle: random(5, 165), height: random(1, 30),
            frame: [random(1, 3000), random(1, 3000)], clip: [0.1, random(5, 100)], shift: [random(-2, 2), random(-2, 2)],
          });
          const { frame: [width, height], shift: [across, rise], eye, forward, right, up, near, far: end } = camera, m = depthMatrix(camera, [0, 0, 0], near, end);
          const at = point(), { position, depth, state } = project(camera, at);
          const [x, y, z, w] = [0, 1, 2, 3].map(row => m[row] * at[0] + m[4 + row] * at[1] + m[8 + row] * at[2] + m[12 + row]);
          const axes = [right, up, forward].flatMap((a, i, all) => all.map(b => a.reduce((sum, n, k) => sum + n * b[k], 0)));
          const center = eye.map((n, k) => n + forward[k] * camera.distance);
          const errors = [far(axes, [1, 0, 0, 0, 1, 0, 0, 0, 1]), far(project(camera, center).position, [width * (0.5 - across), height * (0.5 + rise)])];
          if (depth > 0.1 && position.every(n => Math.abs(n) < 1e5)) {
            const inside = [x / w, y / w].every(n => Math.abs(n) <= 1) && z / w >= 0 && z / w <= 1;
            if (inside !== (state === 'visible')) throw Error('clip space disagrees about ' + JSON.stringify([camera, at]));
            errors.push(far([(x / w + 1) / 2 * width, (1 - y / w) / 2 * height], position));
            errors.push(far(unproject(camera, position, depth), at));
            checked++;
          }
          worst = Math.max(worst, ...errors);
          const line = projectLine(camera, at, point());
          if (line && !line.flat().every(Number.isFinite)) throw Error('unbounded line');
        }
        const sizes = [[1.5, 1], [333, 1000], [81.4, 44.6], [0.1, 0.4], [4096, 3]].map(frame => Object.values(mapSize({ frame })));
        return { found: { checked, worst, sizes } };",
    )
    .await;
    let found = &result["found"][0];
    assert!(found["checked"].as_f64().unwrap() > 1000., "{found}");
    assert!(found["worst"].as_f64().unwrap() < 1e-7, "{found}");
    let sizes = json!([[2, 1], [333, 1000], [82, 45], [1, 4], [4096, 3]]);
    assert_eq!(found["sizes"], sizes);
}

#[tokio::test]
async fn a_surface_hides_what_lies_behind_it_and_never_itself() {
    let result = probe(
        "const found = [];
        for (const [lens, position] of [['Perspective', [500, 400, 700]], ['Perspective', [400, 40, 900]], ['Orthographic', [500, 400, 700]], ['Orthographic', [0, 900, 200]]]) {
          const camera = viewOf(cameras.from({ position, target: [0, 0, 0], lens })), { frame, far } = camera, width = 160, height = 90;
          const depths = Float32Array.from({ length: width * height }, (_, i) => {
            const spot = [(i % width + 0.5) / width * frame[0], (Math.floor(i / width) + 0.5) / height * frame[1]];
            const [from, to] = [0, 1].map(depth => unproject(camera, spot, depth)[1]), depth = from / (from - to);
            return depth > 0 && depth < far ? depth : far;
          });
          const hidden = (lift, margin) => Array.from({ length: 400 }, (_, i) => project(camera, [i % 20 * 37 - 150, lift, Math.floor(i / 20) * 19 + 120]))
            .filter(({ state }) => state === 'visible').map(seen => covered(camera, { width, height }, depths, seen, margin));
          const [on, below, near] = [hidden(0), hidden(-60), hidden(-60, 2000)];
          found.push([on.length > 100, on.some(Boolean), below.length > 100, below.every(Boolean), near.some(Boolean)]);
        }
        return { found };",
    )
    .await;
    let right = json!([true, false, true, true, false]);
    assert_eq!(result["found"][0], json!(vec![right; 4]));
}

#[tokio::test]
async fn every_lens_can_be_looked_through() {
    let mut engine = library("lens").await;
    for settings in [
        json!({"viewAngle":0}),
        json!({"viewAngle":180}),
        json!({"projection":"Orthographic","viewHeight":-1}),
        json!({"size":[0, 1080]}),
        json!({"clipping":[0, 10]}),
        json!({"clipping":[10, 10]}),
    ] {
        let made = engine.execute("lens", &values(settings.clone()), &Values::new());
        let lens = made.unwrap()["lens"][0].clone();
        let number = |value: &Value| value.as_f64().unwrap();
        let [near, far] = [0, 1].map(|i| number(&lens["clip"][i]));
        assert!(0. < near && near < far, "{settings}: {lens}");
        let sizes = [&lens["height"], &lens["frame"][0], &lens["frame"][1]];
        assert!(sizes.map(number).iter().all(|&n| n > 0.), "{lens}");
        let angle = number(&lens["angle"]);
        assert!(angle > 0. && angle < 180., "{settings}: {lens}");
    }
}

#[tokio::test]
async fn the_controls_follow_the_pointer_and_leave_cables_alone() {
    let still = [0., 0.];
    let nodes = json!({
        "c":{"kind":"camera"},
        "p":{"kind":"points","values":{"value":[[900,200,-300]]}}
    });
    let prelude = include_str!("../src/prelude.ts");
    let mut engine = Engine::for_editor(prelude, Duration::from_secs(5)).unwrap();
    engine
        .register("camera", library_node("camera"))
        .await
        .unwrap();
    let points = "export default class {
        value = [];
        static test = 'fields value:vector3[]; in value; out first:vector3';
        execute(rows) { return rows.map(({ value }) => ({ first: value[0] ?? null })); }
    }";
    engine.fixture("points", points).unwrap();
    let mut hand = Hand::new(engine, graph(nodes));
    let grips = hand.grips("drag");
    assert_eq!(grips.len(), 6);
    for (i, way, near) in [
        (4, [17., -36.], 3.6),
        (1, [-31., 11.], 0.8),
        (5, [0., 20.], 0.8),
        (2, [0., -25.], 0.8),
    ] {
        let (name, from) = &hand.grips("drag")[i];
        hand.drag(name, still, &[way]);
        let to = hand.grips("drag")[i].1;
        for i in [0, 1] {
            let off = to[i] - from[i] - way[i];
            assert!(off.abs() < near, "{name}: {from:?} to {to:?}");
        }
    }
    let pull = |hand: &mut Hand, i: usize, ways: &[[f64; 2]]| {
        let name = &hand.grips("drag")[i].0;
        hand.drag(name, still, ways)
    };
    pull(&mut hand, 4, &[[1120., 1120.]]);
    let shown = hand.grips("drag")[4].1;
    for (axis, side) in [(0, 212.), (2, 168.)] {
        let place = hand.saved("position")[axis].as_f64().unwrap();
        assert!(place > 1000., "{place}");
        assert!((0. ..side).contains(&shown[axis / 2]), "{shown:?}");
    }

    hand.set(json!({"position":[1,2,8],"target":[1,2,3]}));
    pull(&mut hand, 0, &[[28., 16.]]);
    let eye: [f64; 3] = serde_json::from_value(hand.saved("position").clone()).unwrap();
    assert!(eye[0] < 0. && eye[1] > 2.5, "{eye:?}");
    hand.set(json!({"position":[1,2,8]}));
    pull(&mut hand, 0, &[[-142., 0.]]);
    let eye = hand.saved("position");
    assert!(close(eye, &json!([6, 2, 3])), "{eye}");
    pull(&mut hand, 0, &[[0., 4000.]]);
    let eye: [f64; 3] = serde_json::from_value(hand.saved("position").clone()).unwrap();
    assert!(eye[1] > 6.99 && eye[0] > 1., "{eye:?}");

    hand.set(json!({"position":[0,0,3]}));
    assert_eq!(pull(&mut hand, 5, &[]), json!({}));

    hand.wire(&[["p", "first", "c", "position"]]);
    let wired = hand.grips("drag");
    assert_eq!(wired.len(), 2);
    for (name, _) in wired {
        let edit = hand.drag(&name, still, &[[5., 5.]]);
        assert!(edit.get("target").is_some(), "{edit}");
        assert!(edit.get("position").is_none(), "{edit}");
    }
}
