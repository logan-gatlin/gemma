mod common;

use common::library_node;
use gemma::{Engine, Graph, LiveGraph, Project, Values};
use serde_json::{Value, json};
use std::collections::BTreeSet;

async fn library(code: &str) -> Value {
    let mut engine = Engine::new().unwrap();
    let source = format!(
        r#"
        import * as d from "{}/libraries/graphics/index.js";
        const {{ abs, hypot, max, min }} = Math;
        const path = (...contours) => ({{ contours }});
        const box = options => d.rectangle({{ width: 100, height: 100, ...options }});
        const dot = ([ax, ay], [bx, by]) => ax * bx + ay * by, apart = ([ax, ay], [bx, by]) => hypot(ax - bx, ay - by);
        const lengths = path => path.contours.map(contour => d.measure(contour).length);
        const ends = path => path.contours.map(({{ knots }}) => [knots[0].slice(0, 2), knots.at(-1).slice(0, 2)]);
        let seed = 7;
        const random = (from, to) => from + (to - from) * ((seed = seed * 48271 % 2147483647) / 2147483647);
        const pick = list => list[Math.floor(random(0, list.length))];
        const place = () => [random(-300, 300), random(-200, 200)], places = () => Array.from({{ length: pick([2, 3, 5, 9]) }}, place);
        const contour = () => pick([
            () => d.polyline(places(), pick([true, false])), () => d.through(places(), pick([true, false])),
            () => ({{ closed: pick([true, false]), knots: places().map(point => d.knot(point, place(), place())) }}),
            () => d.ellipse({{ position: place(), width: random(1, 300), height: random(0.1, 9) }}),
            () => d.polyline([place()]), () => d.polyline([]),
        ])();
        export default {{
            outputs: {{ result: any() }},
            execute: () => ({{ result: (() => {{ {code} }})() }}),
        }};"#,
        env!("CARGO_MANIFEST_DIR")
    );
    engine.register("probe", source).await.unwrap();
    let none = Values::new();
    engine.execute("probe", &none, &none).unwrap()["result"].clone()
}

#[track_caller]
fn close(actual: &Value, expected: &Value, tolerance: f64) {
    fn same(a: &Value, b: &Value, tolerance: f64) -> bool {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => {
                (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() <= tolerance
            }
            (Value::Array(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b, tolerance))
            }
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b, tolerance)))
            }
            _ => a == b,
        }
    }
    assert!(
        same(actual, expected, tolerance),
        "got      {actual}\nexpected {expected}"
    );
}

#[tokio::test]
async fn one_tape_runs_through_every_contour() {
    let result = library(
        r#"
        const read = found => found && [found.position, found.tangent, found.normal, found.distance];
        const along = (path, ...places) => places.map(n => read(d.tape(path).at(n)));
        const line = d.polyline([[0, 0], [100, 0]]), speck = d.polyline([[7, 8]]);
        const word = path(line, speck, d.polyline([]), box()), ring = path(box());
        return {
            sizes: [d.tape(word).length, d.tape(word).ring, d.tape(ring).length, d.tape(ring).ring, d.tape(path(line)).ring],
            word: along(word, -20, 0, 50, 100, 150, 200, 500, 900),
            ring: along(ring, 0, 100, 400, 450, -350, 800),
            none: along(path(), 0, 50).concat(along(path(d.polyline([])), 0)),
            dots: along(path(speck, speck), 0, 50),
            still: [d.tape(path({ ...speck, closed: true })).ring, ...along(path({ ...speck, closed: true }), 3)],
        };"#,
    )
    .await;
    assert_eq!(result["sizes"], json!([500, false, 400, true, false]));
    let end = json!([[50, 50], [0, 1], [-1, 0], 500]);
    close(
        &result["word"],
        &json!([
            [[0, 0], [1, 0], [0, 1], 0],
            [[0, 0], [1, 0], [0, 1], 0],
            [[50, 0], [1, 0], [0, 1], 50],
            [[100, 0], [1, 0], [0, 1], 100],
            [[0, 50], [-1, 0], [0, -1], 150],
            [[-50, 50], [0, -1], [1, 0], 200],
            end.clone(),
            end
        ]),
        1e-9,
    );
    close(
        &result["ring"],
        &json!([
            [[50, 50], [-1, 0], [0, -1], 0],
            [[-50, 50], [0, -1], [1, 0], 100],
            [[50, 50], [0, 1], [-1, 0], 400],
            [[0, 50], [-1, 0], [0, -1], 50],
            [[0, 50], [-1, 0], [0, -1], 50],
            [[50, 50], [0, 1], [-1, 0], 400]
        ]),
        1e-9,
    );
    assert_eq!(result["none"], json!([null, null, null]));
    let speck = json!([[7, 8], null, null, 0]);
    assert_eq!(result["dots"], json!([speck, speck]));
    assert_eq!(result["still"], json!([false, speck]));
}

#[tokio::test]
async fn a_section_keeps_what_lies_between_its_ends() {
    let result = library(
        r#"
        const line = path(d.polyline([[0, 0], [100, 0]])), ring = path(box()), speck = d.polyline([[7, 8]]);
        const word = path(...line.contours, speck, ...ring.contours);
        const cut = (path, start, end, offset, together) => d.trim(path, { start, end, offset, together });
        const along = (...section) => ends(cut(line, ...section)).map(([a, b]) => [a[0], b[0]]);
        const round = cut(ring, 0, 0.5, 0.75).contours[0], part = cut(word, 0, 0.5);
        const keeps = (path, ...section) => cut(path, ...section) === path;
        return {
            plain: [along(0.25, 0.75), along(0.75, 0.25), along(0.25)],
            moved: [along(0, 0.5, 0.75), along(0, 0.5, -0.25), along(-3, 0.5), along(0, 1, 1), along(0, 1, -1)],
            empty: [cut(line, 0.4, 0.4), cut(ring, 0.4, 0.4), cut(path(), 0, 0.5), cut(path(speck), 0.3, 0.3)],
            whole: [keeps(line), keeps(line, -1, 2), keeps(ring, 0, 1, 0.3), keeps(ring, 0.5, 1.5), keeps(word), keeps(path())],
            broken: [keeps(ring, 0, 0.999), keeps(line, 0, 1, 0.1)],
            round: [round.closed, round.knots.map(knot => knot.slice(0, 2)), d.measure(round).length],
            turn: [lengths(part), part.contours[0] === line.contours[0], part.contours[1] === speck],
            later: [lengths(cut(word, 0.3, 1)), cut(word, 0.2, 1).contours.includes(speck), cut(word, 0, 0.19).contours.includes(speck)],
            last: cut(word, 0.2, 1).contours.at(-1) === ring.contours[0],
            together: [lengths(cut(word, 0, 0.5, 0, true)), ends(cut(word, 0.5, 1, 0.25, true))],
            huge: cut(path(d.polyline([[-1e308, 0], [1e308, 0]])), 0, 0.5) ?? null,
        };"#,
    )
    .await;
    close(
        &result["plain"],
        &json!([[[25, 75]], [[25, 75]], [[25, 100]]]),
        1e-9,
    );
    close(
        &result["moved"],
        &json!([[[75, 100]], [[0, 25]], [[0, 50]], [], []]),
        1e-9,
    );
    let empty = json!({"contours":[]});
    assert_eq!(result["empty"], json!([empty, empty, empty, empty]));
    assert_eq!(result["whole"], json!([true, true, true, true, true, true]));
    assert_eq!(result["broken"], json!([false, false]));
    close(
        &result["round"],
        &json!([false, [[50, -50], [50, 50], [-50, 50]], 200]),
        1e-9,
    );
    close(&result["turn"], &json!([[100, 0, 150], true, true]), 1e-9);
    close(&result["later"], &json!([[350], true, false]), 1e-9);
    assert_eq!(result["last"], true);
    close(
        &result["together"],
        &json!([
            [50, 0, 200],
            [
                [[75, 0], [100, 0]],
                [[7, 8], [7, 8]],
                [[50, -50], [-50, 50]]
            ]
        ]),
        1e-9,
    );
    assert_eq!(result["huge"], Value::Null);
}

#[tokio::test]
async fn a_drawn_end_and_the_place_at_the_same_fraction_never_part() {
    let result = library(
        r#"
        const wrong = [], note = (name, off, limit, ...rest) => !(off <= limit) && wrong.push([name, off, ...rest]);
        let checked = 0;
        for (let round = 0; round < 1500; round++) {
            const whole = path(...Array.from({ length: pick([1, 1, 2, 4]) }, contour)), tape = d.tape(whole);
            if (!tape.length) continue;
            const [start, end, offset] = [random(-0.3, 1.3), random(-0.3, 1.3), pick([0, 0, random(-1.5, 1.5)])];
            const low = min(start, end) + offset, high = max(start, end) + offset, held = n => tape.ring ? n : max(0, min(1, n));
            const lines = d.trim(whole, { start, end, offset }).contours.filter(contour => d.measure(contour).length > 0);
            const kept = tape.ring ? min(1, high - low) : held(high) - held(low), drawn = lengths(path(...lines)).reduce((a, b) => a + b, 0);
            note("length", abs(drawn - kept * tape.length), 0.002 * tape.length, kept, drawn, tape.length);
            if (kept < 1e-6) continue;
            const from = tape.at(low * tape.length), to = tape.at(high * tape.length);
            for (const { tangent, normal } of [from, to]) {
                note("unit", abs(hypot(...tangent) - 1), 1e-12);
                note("left", apart(normal, [-tangent[1], tangent[0]]), 0);
            }
            if (tape.ring && kept === 1) continue;
            const first = lines[0], last = lines.at(-1), sides = d.segments(last).filter(side => side.some((n, i) => n !== side[i % 2]));
            const tip = last.closed ? last.knots[0] : last.knots.at(-1);
            note("tip", apart(tip, to.position), 1e-9 * tape.length, round, high);
            note("tail", apart(first.knots[0], from.position), 1e-9 * tape.length, round, low);
            const side = sides.at(-1), size = d.measure({ closed: false, knots: d.join([side]).knots }).length;
            if (size > 1e-3) note("way", apart(d.tangentAt(side, 1), to.tangent), 1e-4, round, high, size);
            checked++;
        }
        return { checked, count: wrong.length, wrong: wrong.slice(0, 5) };"#,
    )
    .await;
    assert_eq!(result["count"], 0, "{}", result["wrong"]);
    assert!(result["checked"].as_u64().unwrap() > 700, "{result}");
}

#[tokio::test]
async fn the_normal_stays_on_the_left_through_bends_and_ends() {
    let result = library(
        r#"
        const steady = (contour, n = 20000) => {
            const tape = d.tape(path(contour)), places = Array.from({ length: n + 1 }, (_, i) => tape.at(i / n * tape.length));
            return min(...["tangent", "normal"].map(way => places.slice(1).reduce((least, p, i) => min(least, dot(p[way], places[i][way])), 1)));
        };
        const hairpin = { closed: false, knots: [d.knot([0, 0], [0, 0], [300, 0]), d.knot([0, 40], [300, 0])] };
        const wave = d.through([[-300, -100], [-100, 100], [100, -100], [300, 100]]);
        const bare = { closed: false, knots: [d.knot([0, 0]), d.knot([100, 50], [-80, 20], [0, 0]), d.knot([200, 0])] };
        const at = (contour, share) => { const tape = d.tape(path(contour)), { tangent, normal } = tape.at(share * tape.length); return [tangent, normal]; };
        return {
            steady: [steady(wave), steady(hairpin), steady(d.ellipse({ width: 400, height: 40 }))],
            hairpin: [at(hairpin, 0), at(hairpin, 1)],
            bare: [at(bare, 0), at(bare, 1e-9)],
        };"#,
    )
    .await;
    for least in result["steady"].as_array().unwrap() {
        assert!(least.as_f64().unwrap() > 0.999, "{least}");
    }
    close(
        &result["hairpin"],
        &json!([[[1, 0], [0, 1]], [[-1, 0], [0, -1]]]),
        1e-9,
    );
    close(&result["bare"][0], &result["bare"][1], 1e-3);
}

fn values(value: Value) -> Values {
    serde_json::from_value(value).unwrap()
}

fn line(points: &[[f64; 2]]) -> Value {
    let knots: Vec<_> = points
        .iter()
        .map(|[x, y]| [*x, *y, 0., 0., 0., 0.])
        .collect();
    json!({"contours":[{"closed":false,"knots":knots}]})
}

#[tokio::test]
async fn the_nodes_find_places_and_make_nothing_up() {
    let mut engine = Engine::new().unwrap();
    for kind in ["trim-path", "sample-path"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let mut run = |kind: &str, config: Value, inputs: Value| {
        let results = engine.execute(kind, &values(config), &values(inputs));
        serde_json::to_value(results.unwrap()).unwrap()
    };
    let slope = line(&[[0., 0.], [300., 400.]]);
    let place = |x: f64, y: f64| {
        json!({"position":[x,y],"tangent":[0.6,0.8],"normal":[-0.8,0.6],"distance":x.hypot(y),"length":500,
            "transform":{"x":[0.6,0.8],"y":[-0.8,0.6],"origin":[x,y]}})
    };
    let found = run("sample-path", json!({}), json!({"path":slope}));
    close(&found, &place(150., 200.), 1e-9);
    for (at, x, y) in [
        (0., 0., 0.),
        (0.2, 60., 80.),
        (1., 300., 400.),
        (7.5, 300., 400.),
        (-2., 0., 0.),
    ] {
        let found = run("sample-path", json!({}), json!({"path":slope,"at":at}));
        close(&found, &place(x, y), 1e-9);
    }
    let many = run("sample-path", json!({}), json!({"path":slope,"at":[0,0.2]}));
    for (port, results) in many.as_object().unwrap() {
        let [a, b] = [place(0., 0.), place(60., 80.)].map(|place| place[port].clone());
        let expected = if port == "length" { a } else { json!([a, b]) };
        close(results, &expected, 1e-9);
    }
    let none = run("sample-path", json!({}), json!({"path":slope,"at":[]}));
    assert_eq!(none["position"], json!([]));
    assert_eq!(none["length"], 500);

    let empty = json!({"contours":[]});
    let speck = line(&[[7., 8.]]);
    let huge = line(&[[-1e308, 0.], [1e308, 0.]]);
    for (inputs, position, distance, length) in [
        (json!({"path":null}), Value::Null, Value::Null, Value::Null),
        (
            json!({"path":slope,"at":null}),
            Value::Null,
            Value::Null,
            json!(500),
        ),
        (json!({"path":empty}), Value::Null, Value::Null, json!(0)),
        (
            json!({"path":empty,"at":[0.5]}),
            Value::Null,
            Value::Null,
            json!(0),
        ),
        (json!({"path":speck}), json!([7, 8]), json!(0), json!(0)),
        (json!({"path":huge}), Value::Null, Value::Null, Value::Null),
    ] {
        let found = run("sample-path", json!({}), inputs.clone());
        assert_eq!(
            found,
            json!({"position":position,"distance":distance,"length":length,"tangent":null,"normal":null,"transform":null}),
            "{inputs}"
        );
    }

    for (config, inputs, expected) in [
        (json!({}), json!({"path":slope}), slope.clone()),
        (
            json!({"start":0.2,"end":0.6}),
            json!({"path":slope}),
            line(&[[60., 80.], [180., 240.]]),
        ),
        (
            json!({"start":0.2}),
            json!({"path":slope,"end":0.6,"offset":0.3}),
            line(&[[150., 200.], [270., 360.]]),
        ),
        (json!({"end":0}), json!({"path":slope}), empty.clone()),
        (json!({}), json!({"path":empty}), empty.clone()),
        (json!({}), json!({"path":null}), Value::Null),
        (json!({}), json!({"path":slope,"start":null}), Value::Null),
        (json!({}), json!({"path":slope,"offset":null}), Value::Null),
        (json!({}), json!({"path":huge}), Value::Null),
    ] {
        let kept = run("trim-path", config.clone(), inputs.clone());
        close(&kept["path"], &expected, 1e-9);
    }
    let mut two = line(&[[0., 0.], [100., 0.]]);
    let below = line(&[[0., -50.], [100., -50.]]);
    two["contours"]
        .as_array_mut()
        .unwrap()
        .push(below["contours"][0].clone());
    let count = |kept: Value| kept["path"]["contours"].as_array().unwrap().len();
    assert_eq!(
        count(run("trim-path", json!({"end":0.4}), json!({"path":two}))),
        1
    );
    let both = json!({"end":0.4,"contours":"together"});
    let both = run("trim-path", both, json!({"path":two}));
    close(
        &both["path"]["contours"][1]["knots"][1],
        &json!([40, -50, 0, 0, 0, 0]),
        1e-9,
    );
    assert_eq!(count(both), 2);
}

fn wired(nodes: &[(&str, &str, Value)], wires: &[&str]) -> Graph {
    let nodes: Vec<_> = nodes
        .iter()
        .map(|(id, kind, config)| json!({"id":id,"kind":kind,"config":config}))
        .collect();
    let end = |text: &str| {
        let (node, port) = text.split_once('.').unwrap();
        json!({"node":node,"port":port})
    };
    let wires: Vec<_> = wires
        .iter()
        .map(|wire| {
            let (from, to) = wire.split_once(' ').unwrap();
            json!({"from":end(from),"to":end(to)})
        })
        .collect();
    serde_json::from_value(json!({"nodes":nodes,"connections":wires})).unwrap()
}

fn shipped() -> Project {
    Project::open(env!("CARGO_MANIFEST_DIR")).unwrap()
}

#[test]
fn places_go_on_into_the_nodes_that_use_them() {
    let none = json!({});
    let graph = wired(
        &[
            ("curve", "@gemma/graphics#path", none.clone()),
            (
                "wave",
                "@gemma/motion#stagger",
                json!({"elements":3,"elapsed":170}),
            ),
            ("many", "@gemma/graphics#sample-path", none.clone()),
            ("chord", "@gemma/graphics#path", none.clone()),
            ("near", "@gemma/motion#falloff", none.clone()),
            ("one", "@gemma/graphics#sample-path", none.clone()),
            ("part", "@gemma/graphics#trim-path", json!({"end":0.5})),
            ("again", "@gemma/graphics#trim-path", json!({"start":0.5})),
            (
                "rider",
                "@gemma/scene#transform",
                json!({"position":[0,30]}),
            ),
            ("both", "@gemma/scene#parent", none.clone()),
            (
                "corner",
                "@gemma/scene#apply-transform",
                json!({"points":[-90,45,0]}),
            ),
        ],
        &[
            "curve.path many.path",
            "wave.progress many.at",
            "many.position chord.points",
            "many.position near.elements",
            "curve.path one.path",
            "curve.path part.path",
            "part.path again.path",
            "one.transform rider.parent",
            "one.transform both.parent",
            "rider.transform both.child",
            "one.transform corner.transform",
        ],
    );
    let mut engine = shipped().engine(&graph).unwrap();
    let interfaces = engine.check(&graph).unwrap();
    let shape =
        |node: &str, port: &str| serde_json::to_value(&interfaces[node].outputs[port]).unwrap();
    let vector = json!({"items":"number","length":2});
    let one = json!({"position":shape("one", "position"),"distance":shape("one", "distance")});
    assert_eq!(one, json!({"position":vector,"distance":"number"}));
    let many = json!({"position":shape("many", "position"),"distance":shape("many", "distance"),"length":shape("many", "length")});
    assert_eq!(
        many,
        json!({"position":{"items":vector,"length":3},"distance":{"items":"number","length":3},"length":"number"})
    );

    let results = engine.compile(&graph).unwrap().run().unwrap();
    let found = &results["many"];
    assert_eq!(found["position"].as_array().unwrap().len(), 3);
    for (i, share) in results["wave"]["progress"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let distance = share.as_f64().unwrap() * found["length"].as_f64().unwrap();
        close(&found["distance"][i], &json!(distance), 1e-9);
    }
    let half = &results["again"]["path"]["contours"][0]["knots"];
    close(
        &json!(half[half.as_array().unwrap().len() - 1].as_array().unwrap()[..2]),
        &json!([0, 0]),
        1e-6,
    );
    let [normal, origin] = [
        &results["one"]["normal"],
        &results["rider"]["transform"]["origin"],
    ];
    close(
        origin,
        &json!([
            30. * normal[0].as_f64().unwrap(),
            30. * normal[1].as_f64().unwrap()
        ]),
        1e-6,
    );
}

struct Hand {
    live: LiveGraph,
    graph: Graph,
}

impl Hand {
    fn new(graph: Graph) -> Self {
        let mut engine = shipped().engine(&Graph::default()).unwrap();
        let two = r#"import { path, polyline } from "@gemma/graphics";
            export default { outputs: { path: path() }, execute: () => ({ path: { contours: [
                polyline([[-50, -100], [50, -100]]), polyline([[-300, 100], [300, 100]]),
            ] } }) };"#;
        let near = concat!(env!("CARGO_MANIFEST_DIR"), "/libraries/graphics/two.js");
        engine.register_at("two", two, Some(near.as_ref())).unwrap();
        let kinds: BTreeSet<_> = graph.nodes.iter().map(|node| &node.kind).collect();
        for kind in kinds.into_iter().filter(|kind| *kind != "two") {
            shipped().register(&mut engine, kind).unwrap();
        }
        let live = engine.live(&graph).unwrap();
        let mut hand = Self { live, graph };
        hand.set(json!({}));
        hand
    }

    fn set(&mut self, patch: Value) {
        let node = self.graph.nodes.iter_mut().find(|node| node.id == "n");
        node.unwrap().config.extend(values(patch));
        self.live.update(&self.graph).unwrap();
        self.live.refresh(&["n".into()]).unwrap();
        assert!(self.live.errors().is_empty(), "{:?}", self.live.errors());
    }

    fn pull(&mut self, action: &str, key: &str, way: &[[f64; 2]], shift: bool) -> Value {
        let size = 24.;
        let mut patch = Value::Null;
        for (i, [x, y]) in [[0., 0.]].iter().chain(way).enumerate() {
            let [dx, dy] = [x * 0.22 / size, -y * 0.22 / size];
            let event = json!({"gesture":"drag","x":0.5+dx,"y":0.5+dy,"dx":dx,"dy":dy,"begin":i == 0,"shift":shift,
                "data":{"key":key,"size":size}});
            patch = json!(self.live.ui_action("n", action, &event).unwrap());
            assert!(i > 0 || patch == json!({}), "a press alone changes nothing");
            self.set(patch.clone());
        }
        patch
    }

    fn face(&mut self) -> Value {
        let face = self.live.render(&["n".into()]).unwrap().displays["n"].clone();
        assert_eq!(face["error"], Value::Null, "{face}");
        face
    }
}

fn track(kind: &str, config: Value, shape: &str) -> Graph {
    let line = json!({"points":[[-300,0],[300,0]],"bends":["sharp","sharp"]});
    let frame = json!({"width":400,"height":200});
    let (from, path) = match shape {
        "line" => ("@gemma/graphics#path", line),
        "ring" => ("@gemma/graphics#shape", frame),
        kind => (kind, json!({})),
    };
    wired(
        &[("from", from, path), ("n", kind, config)],
        &["from.path n.path"],
    )
}

#[test]
fn clamps_slide_along_the_line_and_stop_at_each_other() {
    let trim = "@gemma/graphics#trim-path";
    let mut hand = Hand::new(track(trim, json!({}), "line"));
    assert_eq!(
        hand.pull("pull", "end", &[[-150., 0.]], false),
        json!({"end":0.75})
    );
    assert_eq!(
        hand.pull("pull", "start", &[[120., 90.]], false),
        json!({"start":0.2})
    );
    assert_eq!(
        hand.pull("pull", "end", &[[900., 0.]], false),
        json!({"end":1})
    );
    assert_eq!(
        hand.pull("pull", "end", &[[-900., 0.]], false),
        json!({"end":0.2})
    );
    assert_eq!(
        hand.pull("pull", "end", &[[470., 0.]], false),
        json!({"end":1})
    );
    assert_eq!(
        hand.pull("pull", "end", &[[-105., 0.]], true),
        json!({"end":0.9825})
    );
    hand.set(json!({"start":0.2,"end":0.5}));
    assert_eq!(
        hand.pull("pull", "offset", &[[60., 0.]], false),
        json!({"offset":0.1})
    );
    assert_eq!(
        hand.pull("pull", "start", &[[-30., 0.]], false),
        json!({"start":0.15})
    );
    assert_eq!(
        hand.pull("pull", "offset", &[[900., 0.]], false),
        json!({"offset":0.675})
    );
    let kept = &hand.live.results()["n"]["path"];
    close(kept, &line(&[[195., 0.], [300., 0.]]), 1e-9);

    let config = json!({"start":0.2,"end":0.9});
    let mut hand = Hand::new(track(trim, config, "ring"));
    let around = [[0., 60.], [0., 120.], [-60., 120.], [-120., 120.]];
    assert_eq!(hand.pull("pull", "end", &around, false), json!({"end":1.1}));
    assert_eq!(
        hand.pull("pull", "end", &[[-60., 0.], [-150., 0.]], false),
        json!({"end":1.2})
    );
    let kept = &hand.live.results()["n"]["path"]["contours"][0];
    assert_eq!(kept["closed"], true);
    hand.set(json!({"start":0,"end":0.5}));
    let around = [
        [-60., 0.],
        [-100., 0.],
        [-100., -60.],
        [-100., -200.],
        [0., -200.],
    ];
    assert_eq!(
        hand.pull("pull", "offset", &around, false),
        json!({"offset":0.333})
    );

    let config = json!({"contours":"together"});
    let mut hand = Hand::new(track(trim, config, "two"));
    assert_eq!(
        hand.pull("pull", "end", &[[-300., 0.]], false),
        json!({"end":0.5})
    );
    let kept = &hand.live.results()["n"]["path"]["contours"];
    close(
        &json!([kept[0]["knots"][1], kept[1]["knots"][1]]),
        &json!([[0, -100, 0, 0, 0, 0], [0, 100, 0, 0, 0, 0]]),
        1e-9,
    );
    hand.set(json!({"contours":"turn","end":1}));
    assert_eq!(
        hand.pull("pull", "end", &[[-250., 0.]], false),
        json!({"end":0.643})
    );

    let mut graph = serde_json::to_value(track(trim, json!({}), "line")).unwrap();
    let number = json!({"id":"k","kind":"@gemma/basics#number","config":{"value":0.5}});
    graph["nodes"].as_array_mut().unwrap().push(number);
    let cable = json!({"from":{"node":"k","port":"value"},"to":{"node":"n","port":"end"}});
    graph["connections"].as_array_mut().unwrap().push(cable);
    let mut hand = Hand::new(serde_json::from_value(graph).unwrap());
    assert_eq!(hand.pull("pull", "end", &[[60., 0.]], false), json!({}));
    assert_eq!(
        hand.pull("pull", "start", &[[480., 0.]], false),
        json!({"start":0.8})
    );
    close(
        &hand.live.results()["n"]["path"],
        &line(&[[0., 0.], [180., 0.]]),
        1e-9,
    );
}

#[test]
fn the_carriage_rides_along_the_line_and_round_an_outline() {
    let sample = "@gemma/graphics#sample-path";
    let mut hand = Hand::new(track(sample, json!({}), "line"));
    assert_eq!(
        hand.pull("ride", "", &[[60., -80.]], false),
        json!({"at":0.6})
    );
    assert_eq!(hand.live.results()["n"]["position"], json!([60, 0]));
    assert_eq!(
        hand.pull("ride", "", &[[60., 0.]], true),
        json!({"at":0.61})
    );
    assert_eq!(
        hand.pull("ride", "", &[[-900., 0.]], false),
        json!({"at":0})
    );
    assert_eq!(hand.pull("ride", "", &[[900., 0.]], false), json!({"at":1}));

    let mut hand = Hand::new(track(sample, json!({"at":0.9}), "ring"));
    let around = [[0., 60.], [0., 120.], [-60., 120.], [-120., 120.]];
    assert_eq!(hand.pull("ride", "", &around, false), json!({"at":0.1}));
    let back = [[60., 0.], [120., 0.], [120., -60.], [120., -120.]];
    assert_eq!(hand.pull("ride", "", &back, false), json!({"at":0.9}));
}

#[test]
fn the_faces_say_what_they_have_and_what_is_missing() {
    let [trim, sample] = ["trim-path", "sample-path"].map(|id| format!("@gemma/graphics#{id}"));
    let far = json!({"points":[[-1e308,0],[1e308,0]],"bends":["sharp","sharp"]});
    let far = |kind: &str| {
        let nodes = [
            ("from", "@gemma/graphics#path", far.clone()),
            ("n", kind, json!({})),
        ];
        wired(&nodes, &["from.path n.path"])
    };
    let alone = |kind: &str| wired(&[("n", kind, json!({}))], &[]);
    let null = |kind: &str| {
        let nodes = [("from", trim.as_str(), json!({})), ("n", kind, json!({}))];
        wired(&nodes, &["from.path n.path"])
    };
    for (graph, shown, hidden) in [
        (alone(&trim), "PREVIEW", "No path"),
        (alone(&sample), "PREVIEW", "No path"),
        (null(&trim), "No path", "PREVIEW"),
        (null(&sample), "No path", "PREVIEW"),
    ] {
        let mut hand = Hand::new(graph);
        let face = hand.face().to_string();
        assert!(face.contains(shown), "no {shown} in {face}");
        assert!(!face.contains(hidden), "{hidden} in {face}");
        let results = &hand.live.results()["n"];
        assert!(!results.is_empty() && results.values().all(Value::is_null));
    }
    for (graph, shown, hidden) in [
        (null(&trim), "No path", "In turn"),
        (null(&sample), "No path", "Too large"),
        (track(&trim, json!({}), "line"), "Offset", "In turn"),
        (track(&trim, json!({"end":0}), "ring"), "Offset", "No path"),
        (track(&trim, json!({}), "two"), "In turn", "No path"),
        (
            track(&trim, json!({"contours":"together"}), "two"),
            "Together",
            "No path",
        ),
        (track(&sample, json!({"at":0.25}), "ring"), "300", "No path"),
        (track(&sample, json!({"at":1}), "two"), "700", "No path"),
        (far(&trim), "Offset", "No path"),
        (far(&sample), "Too large", "No path"),
    ] {
        let face = Hand::new(graph).face().to_string();
        assert!(face.contains(shown), "no {shown} in {face}");
        assert!(!face.contains(hidden), "{hidden} in {face}");
    }
}

fn point(value: &Value) -> [f64; 2] {
    [0, 1].map(|axis| value[axis].as_f64().unwrap())
}

#[test]
fn a_node_can_place_beads_at_regular_distances_on_a_path() {
    let graph = wired(
        &[
            (
                "curve",
                "@gemma/graphics#path",
                json!({"points":[[0,0],[100,0]],"bends":["sharp","sharp"]}),
            ),
            ("beads", "beads", json!({"gap":30})),
        ],
        &["curve.path beads.path"],
    );
    let project = shipped();
    let mut engine = project.engine(&Graph::default()).unwrap();
    project
        .register(&mut engine, "@gemma/graphics#path")
        .unwrap();
    let near = concat!(env!("CARGO_MANIFEST_DIR"), "/libraries/graphics/beads.js");
    let source = include_str!("fixtures/beads.js");
    engine
        .register_at("beads", source, Some(near.as_ref()))
        .unwrap();
    let results = engine.compile(&graph).unwrap().run().unwrap();
    let dots = results["beads"]["path"]["contours"].as_array().unwrap();
    let places: Vec<_> = dots.iter().map(|dot| point(&dot["knots"][0])).collect();
    assert_eq!(places, [[0., 0.], [30., 0.], [60., 0.], [90., 0.]]);
}
