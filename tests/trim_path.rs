use crate::common::{library_node, shipped};
use gemma::{Engine, Graph, Values};
use serde_json::{Value, json};

async fn library(code: &str) -> Value {
    let mut engine = Engine::new().unwrap();
    let source = format!(
        r#"
        import * as index from "{0}/libraries/graphics/index.ts";
        import * as knots from "{0}/libraries/graphics/knots.ts";
        import {{ trim }} from "{0}/libraries/graphics/measure.ts";
        const {{ abs, hypot, max, min }} = Math;
        const d = {{ ...knots, ...index }}, path = (...contours) => ({{ contours }}), alone = path => path.contours[0];
        const box = options => alone(d.rectangle({{ width: 100, height: 100, ...options }}));
        const dot = ([ax, ay], [bx, by]) => ax * bx + ay * by, apart = ([ax, ay], [bx, by]) => hypot(ax - bx, ay - by);
        const lengths = path => path.contours.map(contour => d.ruler(contour).length);
        const ends = path => path.contours.map(({{ knots }}) => [knots[0].slice(0, 2), knots.at(-1).slice(0, 2)]);
        let seed = 7;
        const random = (from, to) => from + (to - from) * ((seed = seed * 48271 % 2147483647) / 2147483647);
        const pick = list => list[Math.floor(random(0, list.length))];
        const place = () => [random(-300, 300), random(-200, 200)], places = () => Array.from({{ length: pick([2, 3, 5, 9]) }}, place);
        const contour = () => pick([
            () => d.corners(places(), pick([true, false])), () => alone(d.through(places(), pick([true, false]))),
            () => ({{ closed: pick([true, false]), knots: places().map(point => d.knot(point, place(), place())) }}),
            () => alone(d.ellipse({{ position: place(), width: random(1, 300), height: random(0.1, 9) }})),
            () => d.corners([place()]), () => d.corners([]),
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
async fn one_measure_runs_through_every_contour() {
    let result = library(
        r#"
        const read = found => found && [found.position, found.tangent, found.normal, found.distance];
        const along = (path, ...places) => places.map(n => read(d.measure(path).at(n)));
        const line = d.corners([[0, 0], [100, 0]]), speck = d.corners([[7, 8]]);
        const word = path(line, speck, d.corners([]), box()), ring = path(box());
        return {
            sizes: [d.measure(word).length, d.measure(word).ring, d.measure(ring).length, d.measure(ring).ring, d.measure(path(line)).ring],
            word: along(word, -20, 0, 50, 100, 150, 200, 500, 900),
            ring: along(ring, 0, 100, 400, 450, -350, 800),
            none: along(path(), 0, 50).concat(along(path(d.corners([])), 0)),
            dots: along(path(speck, speck), 0, 50),
            still: [d.measure(path({ ...speck, closed: true })).ring, ...along(path({ ...speck, closed: true }), 3)],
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
        const line = path(d.corners([[0, 0], [100, 0]])), ring = path(box()), speck = d.corners([[7, 8]]);
        const word = path(...line.contours, speck, ...ring.contours);
        const cut = (path, start, end, offset, together) => trim(path, { start, end, offset, together });
        const along = (...section) => ends(cut(line, ...section)).map(([a, b]) => [a[0], b[0]]);
        const round = cut(ring, 0, 0.5, 0.75).contours[0], part = cut(word, 0, 0.5);
        const keeps = (path, ...section) => cut(path, ...section) === path;
        return {
            plain: [along(0.25, 0.75), along(0.75, 0.25), along(0.25)],
            moved: [along(0, 0.5, 0.75), along(0, 0.5, -0.25), along(-3, 0.5), along(0, 1, 1), along(0, 1, -1)],
            empty: [cut(line, 0.4, 0.4), cut(ring, 0.4, 0.4), cut(path(), 0, 0.5), cut(path(speck), 0.3, 0.3)],
            whole: [keeps(line), keeps(line, -1, 2), keeps(ring, 0, 1, 0.3), keeps(ring, 0.5, 1.5), keeps(word), keeps(path())],
            broken: [keeps(ring, 0, 0.999), keeps(line, 0, 1, 0.1)],
            round: [round.closed, round.knots.map(knot => knot.slice(0, 2)), d.ruler(round).length],
            turn: [lengths(part), part.contours[0] === line.contours[0], part.contours[1] === speck],
            later: [lengths(cut(word, 0.3, 1)), cut(word, 0.2, 1).contours.includes(speck), cut(word, 0, 0.19).contours.includes(speck)],
            last: cut(word, 0.2, 1).contours.at(-1) === ring.contours[0],
            together: [lengths(cut(word, 0, 0.5, 0, true)), ends(cut(word, 0.5, 1, 0.25, true))],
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
}

#[tokio::test]
async fn a_drawn_end_and_the_place_at_the_same_fraction_never_part() {
    let result = library(
        r#"
        const wrong = [], note = (name, off, limit, ...rest) => !(off <= limit) && wrong.push([name, off, ...rest]);
        let checked = 0;
        for (let round = 0; round < 1500; round++) {
            const whole = path(...Array.from({ length: pick([1, 1, 2, 4]) }, contour)), ruler = d.measure(whole);
            if (!ruler.length) continue;
            const [start, end, offset] = [random(-0.3, 1.3), random(-0.3, 1.3), pick([0, 0, random(-1.5, 1.5)])];
            const low = min(start, end) + offset, high = max(start, end) + offset, held = n => ruler.ring ? n : max(0, min(1, n));
            const lines = trim(whole, { start, end, offset }).contours.filter(contour => d.ruler(contour).length > 0);
            const kept = ruler.ring ? min(1, high - low) : held(high) - held(low), drawn = lengths(path(...lines)).reduce((a, b) => a + b, 0);
            note("length", abs(drawn - kept * ruler.length), 0.002 * ruler.length, kept, drawn, ruler.length);
            if (kept < 1e-6) continue;
            const from = ruler.at(low * ruler.length), to = ruler.at(high * ruler.length);
            for (const { tangent, normal } of [from, to]) {
                note("unit", abs(hypot(...tangent) - 1), 1e-12);
                note("left", apart(normal, [-tangent[1], tangent[0]]), 0);
            }
            if (ruler.ring && kept === 1) continue;
            const first = lines[0], last = lines.at(-1), sides = d.segments(last).filter(side => side.some((n, i) => n !== side[i % 2]));
            const tip = last.closed ? last.knots[0] : last.knots.at(-1);
            note("tip", apart(tip, to.position), 1e-9 * ruler.length, round, high);
            note("tail", apart(first.knots[0], from.position), 1e-9 * ruler.length, round, low);
            const side = sides.at(-1), size = d.ruler({ closed: false, knots: d.contourOf([side]).knots }).length;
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
            const ruler = d.measure(path(contour)), places = Array.from({ length: n + 1 }, (_, i) => ruler.at(i / n * ruler.length));
            return min(...["tangent", "normal"].map(way => places.slice(1).reduce((least, p, i) => min(least, dot(p[way], places[i][way])), 1)));
        };
        const hairpin = { closed: false, knots: [d.knot([0, 0], [0, 0], [300, 0]), d.knot([0, 40], [300, 0])] };
        const wave = alone(d.through([[-300, -100], [-100, 100], [100, -100], [300, 100]]));
        const bare = { closed: false, knots: [d.knot([0, 0]), d.knot([100, 50], [-80, 20], [0, 0]), d.knot([200, 0])] };
        const at = (contour, share) => { const ruler = d.measure(path(contour)), { tangent, normal } = ruler.at(share * ruler.length); return [tangent, normal]; };
        return {
            steady: [steady(wave), steady(hairpin), steady(alone(d.ellipse({ width: 400, height: 40 })))],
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

async fn node(kind: &str) -> impl FnMut(Value, Value) -> Value {
    let mut engine = Engine::new().unwrap();
    engine.register("node", library_node(kind)).await.unwrap();
    move |config, inputs| {
        let results = engine.execute("node", &values(config), &values(inputs));
        results.map_or_else(|error| json!(error.to_string()), |results| json!(results))
    }
}

#[tokio::test]
async fn a_point_on_a_path_is_found_and_never_made_up() {
    let mut run = node("point-on-path").await;
    let slope = line(&[[0., 0.], [300., 400.]]);
    let place = |x: f64, y: f64| {
        json!({"position":[x,y],"tangent":[0.6,0.8],"normal":[-0.8,0.6],"distance":x.hypot(y),"length":500,
            "transform":{"x":[0.6,0.8],"y":[-0.8,0.6],"origin":[x,y]}})
    };
    let found = run(json!({}), json!({"path":slope}));
    close(&found, &place(150., 200.), 1e-9);
    for (at, x, y) in [
        (0., 0., 0.),
        (0.2, 60., 80.),
        (1., 300., 400.),
        (7.5, 300., 400.),
        (-2., 0., 0.),
    ] {
        let found = run(json!({}), json!({"path":slope,"progress":at}));
        close(&found, &place(x, y), 1e-9);
    }

    let empty = json!({"contours":[]});
    let speck = line(&[[7., 8.]]);
    let huge = line(&[[-1e308, 0.], [1e308, 0.]]);
    for (inputs, position, distance, length) in [
        (json!({"path":null}), Value::Null, Value::Null, Value::Null),
        (
            json!({"path":slope,"progress":null}),
            Value::Null,
            Value::Null,
            json!(500),
        ),
        (json!({"path":empty}), Value::Null, Value::Null, json!(0)),
        (json!({"path":speck}), json!([7, 8]), json!(0), json!(0)),
    ] {
        let found = run(json!({}), inputs.clone());
        assert_eq!(
            found,
            json!({"position":position,"distance":distance,"length":length,"tangent":null,"normal":null,"transform":null}),
            "{inputs}"
        );
    }
    let found = run(json!({}), json!({"path":huge}));
    assert_eq!(found, "The path is too large");
}

#[tokio::test]
async fn a_path_is_trimmed_and_never_made_up() {
    let mut run = node("trim-path").await;
    let slope = line(&[[0., 0.], [300., 400.]]);
    let empty = json!({"contours":[]});
    let huge = line(&[[-1e308, 0.], [1e308, 0.]]);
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
    ] {
        let kept = run(config.clone(), inputs.clone());
        close(&kept["path"], &expected, 1e-9);
    }
    for contours in ["In turn", "Together"] {
        let kept = run(json!({"contours":contours}), json!({"path":huge}));
        assert_eq!(kept, "The path is too large", "{contours}");
    }
    let mut two = line(&[[0., 0.], [100., 0.]]);
    let below = line(&[[0., -50.], [100., -50.]]);
    two["contours"]
        .as_array_mut()
        .unwrap()
        .push(below["contours"][0].clone());
    let count = |kept: Value| kept["path"]["contours"].as_array().unwrap().len();
    assert_eq!(count(run(json!({"end":0.4}), json!({"path":two}))), 1);
    let both = json!({"end":0.4,"contours":"Together"});
    let both = run(both, json!({"path":two}));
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

fn point(value: &Value) -> [f64; 2] {
    [0, 1].map(|axis| value[axis].as_f64().unwrap())
}

#[test]
fn a_node_can_place_beads_at_regular_distances_on_a_path() {
    let graph = wired(
        &[
            (
                "curve",
                "fixed",
                json!({"value":line(&[[0., 0.], [100., 0.]])}),
            ),
            ("beads", "beads", json!({"gap":30})),
        ],
        &["curve.value beads.path"],
    );
    let mut engine = shipped().engine(&Graph::default()).unwrap();
    engine
        .register_at("fixed", &library_node("fixed"), None)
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
