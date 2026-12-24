mod common;
use common::library_node;
use gemma::{Engine, Graph, LiveGraph, MediaBuffer, Values};
use serde_json::{Value, json};
use std::time::Duration;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

async fn prepare(mut engine: Engine) -> Engine {
    for name in [
        "distribute",
        "instance",
        "stagger",
        "falloff",
        "shape",
        "path",
        "paint",
        "cel",
        "mesh",
    ] {
        engine.register(name, library_node(name)).await.unwrap();
    }
    let given = "export default { config: { value: 0, shape: 0 }, validate: { value: () => true, shape: () => true },
        outputs: ({ config }) => ({ value: config.shape || array(vector()) }), execute: ({ config: { value } }) => ({ value }) }";
    engine.register("given", given).await.unwrap();
    engine
}

async fn library() -> Engine {
    prepare(Engine::new().unwrap()).await
}

fn values(value: Value) -> Values {
    serde_json::from_value(value).unwrap()
}

async fn probe(code: &str) -> Value {
    let mut engine = Engine::new().unwrap();
    let source = format!(
        r#"
        import * as types from "@gemma/core";
        import * as layouts from "{ROOT}/libraries/scene/layouts.js";
        import * as copies from "{ROOT}/libraries/scene/copies.js";
        import * as g from "{ROOT}/libraries/graphics/index.js";
        import distribute from "{ROOT}/libraries/scene/distribute.js";
        import instance from "{ROOT}/libraries/scene/instance.js";
        import mesh from "{ROOT}/libraries/scene/mesh.js";
        const {{ createMesh, readBuffer, transforms }} = types, {{ abs, hypot, max, min, round }} = Math;
        const fresh = node => ({{ ...node.config, ...Object.fromEntries(Object.entries(node.inputs).map(([key, port]) => [key, port.value])) }});
        const make = values => layouts.arrange({{ ...fresh(distribute), ...values }}).elements;
        const spread = values => {{
            const all = {{ ...fresh(instance), ...values }}, {{ fault }} = copies.arrangeCopies(all, all);
            return fault ?? copies.makeCopies(all, all);
        }};
        const area = (...points) => ({{ layers: [{{ path: {{ contours: [g.polyline(points, true)] }}, fill: [0, 0, 0, 1] }}] }});
        const knots = ({{ path }}) => path.contours[0].knots.map(knot => knot.slice(0, 2));
        const solid = ({{ divisions = 1, shape = "Box", ...sizes }} = {{}}) => mesh.execute({{
            inputs: {{ shape, width: 1, height: 1, depth: 1, ...sizes }}, config: {{ shape, equal: false, divisions }},
        }}).mesh;
        const columns = handle => Object.fromEntries(Object.keys(handle.mesh).map(key => [key, readBuffer(handle, key)]));
        const row = (column, i, size = 3) => [...column.subarray(size * i, size * i + size)];
        const turned = (rotation, v) => transforms.direction(transforms.from({{ rotation }}), v);
        const distance = (a, b) => hypot(...a.map((n, i) => n - b[i]));
        const dot = (a, b) => a.reduce((sum, n, i) => sum + n * b[i], 0);
        const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        const minus = (a, b) => a.map((n, i) => n - b[i]);
        const list = value => ArrayBuffer.isView(value) ? [...value] : [value].flat();
        const near = (a, b, tolerance = 1e-9) => list(a).length === list(b).length && list(a).every((n, i) => abs(n - list(b)[i]) <= tolerance);
        const expect = (condition, ...about) => {{ if (!condition) throw Error("unexpected: " + JSON.stringify(about)); }};
        export default {{
            outputs: {{ result: any() }},
            execute: () => ({{ result: (() => {{ {code} }})() ?? true }}),
        }};"#
    );
    engine.register("probe", source).await.unwrap();
    let none = Values::new();
    engine.execute("probe", &none, &none).unwrap()["result"].clone()
}

fn graph(nodes: Value, wires: &[(&str, &str)]) -> Graph {
    let end = |text: &str| {
        let (node, port) = text.split_once(':').unwrap();
        json!({"node":node,"port":port})
    };
    let wires: Vec<_> = wires
        .iter()
        .map(|&(from, to)| json!({"from":end(from),"to":end(to)}))
        .collect();
    serde_json::from_value(json!({"nodes":nodes,"connections":wires})).unwrap()
}

fn spans(live: &mut LiveGraph, id: &str, axis: usize) -> Vec<[f64; 2]> {
    let mut column = |name: &str| match live.read_buffer(id, "copies", Some(name)) {
        Ok(MediaBuffer::F32(numbers)) => numbers,
        other => panic!("{name}: {other:?}"),
    };
    let (position, copy) = (column("position"), column("copy"));
    let mut spans: Vec<[f64; 2]> = Vec::new();
    for (at, copy) in position.chunks(3).zip(copy) {
        let (n, k) = (f64::from(at[axis]), copy as usize);
        if k == spans.len() {
            spans.push([n, n]);
        }
        spans[k] = [spans[k][0].min(n), spans[k][1].max(n)];
    }
    spans
}

fn outlines(copies: &Value, axis: usize) -> Vec<[f64; 2]> {
    let layers = copies["layers"].as_array().expect("a drawing").iter();
    let knots = layers.map(|layer| layer["path"]["contours"][0]["knots"].as_array().unwrap());
    let along = knots.map(|knots| knots.iter().map(|knot| knot[axis].as_f64().unwrap()));
    let range = |start: [f64; 2], n: f64| [start[0].min(n), start[1].max(n)];
    along
        .map(|numbers| numbers.fold([f64::INFINITY, f64::NEG_INFINITY], range))
        .collect()
}

fn agree(found: &[[f64; 2]], expected: &[[f64; 2]]) {
    let same = |a: &[f64; 2], b: &[f64; 2]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
    let all = found.len() == expected.len() && found.iter().zip(expected).all(|(a, b)| same(a, b));
    assert!(all, "{found:?} is not {expected:?}");
}

fn each(elements: &Value, key: &str) -> Value {
    let elements = elements.as_array().expect("a list of elements");
    elements
        .iter()
        .map(|element| element[key].clone())
        .collect()
}

fn distribute(engine: &mut Engine, config: Value, inputs: Value) -> Value {
    let out = engine.execute("distribute", &values(config), &values(inputs));
    out.unwrap()["elements"].clone()
}

#[tokio::test]
async fn every_layout_is_exact_and_centered_on_its_position() {
    let mut engine = library().await;
    let mut make = |config: Value| distribute(&mut engine, config, json!({}));

    let line = make(json!({"layout":"Line"}));
    assert_eq!(
        line[1],
        json!({"id":"1","order":1,"index":0.25,"position":[-100, 0, 0],"rotation":[0, 0, 0]})
    );
    let across = json!([
        [-200, 0, 0],
        [-100, 0, 0],
        [0, 0, 0],
        [100, 0, 0],
        [200, 0, 0]
    ]);
    assert_eq!(each(&line, "position"), across);
    assert_eq!(each(&line, "index"), json!([0, 0.25, 0.5, 0.75, 1]));
    let even = make(json!({"layout":"Line","count":4,"spacing":[30, 7],"position":[10, 20, 30]}));
    let expected = json!([[-35, 20, 30], [-5, 20, 30], [25, 20, 30], [55, 20, 30]]);
    assert_eq!(each(&even, "position"), expected);
    let up = make(json!({"layout":"Line","count":3,"angle":90}));
    assert_eq!(
        each(&up, "position"),
        json!([[0, -100, 0], [0, 0, 0], [0, 100, 0]])
    );
    assert_eq!(
        each(&up, "rotation"),
        json!([[0, 0, 90], [0, 0, 90], [0, 0, 90]])
    );
    let back = make(json!({"layout":"Line","count":3,"spacing":[-100, 0]}));
    assert_eq!(
        each(&back, "position"),
        json!([[100, 0, 0], [0, 0, 0], [-100, 0, 0]])
    );

    let ring = make(json!({"layout":"Ring","count":4}));
    let corners = json!([[200, 0, 0], [0, 200, 0], [-200, 0, 0], [0, -200, 0]]);
    assert_eq!(each(&ring, "position"), corners);
    let outward = json!([[0, 0, -90], [0, 0, 0], [0, 0, 90], [0, 0, 180]]);
    assert_eq!(each(&ring, "rotation"), outward);
    assert_eq!(each(&ring, "index"), json!([0, 1. / 3., 2. / 3., 1]));

    let grid = make(json!({"count":3,"rows":2,"spacing":[10, 40]}));
    let reading = json!([
        [-10, 20, 0],
        [0, 20, 0],
        [10, 20, 0],
        [-10, -20, 0],
        [0, -20, 0],
        [10, -20, 0]
    ]);
    assert_eq!(each(&grid, "position"), reading);
    assert_eq!(
        each(&grid, "id"),
        json!(["0,0", "1,0", "2,0", "0,1", "1,1", "2,1"])
    );
    assert_eq!(each(&grid, "order"), json!([0, 1, 2, 3, 4, 5]));
    let turned = make(json!({"count":2,"rows":2,"spacing":[10, 40],"angle":-90}));
    let clockwise = json!([[20, 5, 0], [20, -5, 0], [-20, 5, 0], [-20, -5, 0]]);
    assert_eq!(each(&turned, "position"), clockwise);
    let upright = make(json!({"layout":"Ring","count":3,"turn":"Upright"}));
    assert_eq!(
        each(&upright, "rotation"),
        json!([[0, 0, 0], [0, 0, 0], [0, 0, 0]])
    );
}

#[tokio::test]
async fn a_floor_is_the_wall_laid_on_its_back() {
    let result = probe(
        r#"
        for (const layout of layouts.layouts) for (const angle of [0, 33, 90, -120]) {
            const values = { layout, angle, count: 5, rows: 3, spacing: [2, 3], radius: 4 };
            const wall = make(values), floor = make({ ...values, plane: "Floor", position: [1, 7, -2] });
            floor.forEach(({ id, order, index, position, rotation }, i) => {
                const [x, y] = wall[i].position;
                expect(near(position, [x + 1, 7, -y - 2]), layout, angle, i, position);
                expect(id === wall[i].id && order === i && index === wall[i].index, layout, i);
                expect(near(turned(rotation, [0, 1, 0]), [0, 1, 0]), layout, rotation);
                const right = turned(wall[i].rotation, [1, 0, 0]);
                if (layout !== "Ring") expect(near(turned(rotation, [1, 0, 0]), [right[0], 0, -right[1]]), layout, rotation);
            });
        }
        for (const count of [1, 2, 3, 7, 24]) for (const angle of [0, 45, 100]) for (const [plane, side] of [["Wall", [0, 1, 0]], ["Floor", [0, 0, 1]]])
            for (const { position, rotation } of make({ layout: "Ring", count, angle, plane, radius: 5 }))
                expect(near(turned(rotation, side), position.map(n => n / 5)), plane, count, angle, position);
        "#,
    )
    .await;
    assert_eq!(result, true);
}

#[tokio::test]
async fn copies_on_a_path_take_equal_steps_and_face_forward() {
    let result = probe(
        r#"
        const contour = (points, closed) => ({ contours: [g.polyline(points, closed)] });
        const open = make({ guide: contour([[0, 0], [300, 0], [300, 100]]), count: 5 });
        expect(near(open.flatMap(e => e.position), [0, 0, 0, 100, 0, 0, 200, 0, 0, 300, 0, 0, 300, 100, 0]), open);
        expect(near(open.map(e => e.rotation[2]).slice(0, 3), [0, 0, 0]) && near(open[4].rotation, [0, 0, 90]), open);
        const closed = make({ guide: contour([[0, 0], [100, 0], [100, 100], [0, 100]], true), count: 8 });
        expect(near(closed.flatMap(e => e.position.slice(0, 2)), [0, 0, 50, 0, 100, 0, 100, 50, 100, 100, 50, 100, 0, 100, 0, 50]), closed);

        const s = { contours: [{ closed: false, knots: [g.knot([-200, -50], [0, 0], [0, 260]), g.knot([200, 50], [0, -260], [0, 0])] }] };
        const fine = g.flatten(s, 1e-7)[0].points, lengths = [0];
        for (let i = 1; i < fine.length; i++) lengths.push(lengths[i - 1] + distance(fine[i], fine[i - 1]));
        const total = lengths.at(-1), count = 23, places = make({ guide: s, count });
        expect(places.length === count);
        places.forEach(({ position, rotation, id }, k) => {
            let i = lengths.findIndex(n => n >= total * k / (count - 1) - 1e-9);
            i = max(1, i < 0 ? lengths.length - 1 : i);
            const share = (total * k / (count - 1) - lengths[i - 1]) / (lengths[i] - lengths[i - 1]), [a, b] = [fine[i - 1], fine[i]];
            expect(distance(position.slice(0, 2), a.map((n, axis) => n + (b[axis] - n) * share)) < 0.02, k, position);
            const ahead = turned(rotation, [1, 0, 0]), step = distance(a, b);
            expect(near(ahead.slice(0, 2), b.map((n, axis) => (n - a[axis]) / step), 0.01), k, ahead);
            expect(id === "0," + k, id);
        });
        const r = 200, h = r * 4 / 3 * Math.tan(Math.PI / 8);
        const circle = { contours: [{ closed: true, knots: [
            g.knot([r, 0], [0, -h], [0, h]), g.knot([0, r], [h, 0], [-h, 0]), g.knot([-r, 0], [0, h], [0, -h]), g.knot([0, -r], [-h, 0], [h, 0])] }] };
        const along = make({ guide: circle, count: 12 }), ring = make({ layout: "Ring", count: 12, radius: r });
        along.forEach(({ position, rotation }, i) => {
            expect(distance(position, ring[i].position) < 0.15, i, position, ring[i].position);
            const [ahead, out] = [[1, 0, 0], [0, 1, 0]].map(v => turned(rotation, v)), top = turned(ring[i].rotation, [0, 1, 0]);
            expect(near(out, top.map(n => -n), 0.01) && near(ahead[0] * out[1] - ahead[1] * out[0], 1), i);
        });
        const flat = make({ guide: s, count: 4, plane: "Floor", position: [9, 9, 9], angle: 77, radius: 3 }), wall = make({ guide: s, count: 4 });
        flat.forEach(({ position }, i) => expect(near(position, [wall[i].position[0], 0, -wall[i].position[1]])));
        "#,
    )
    .await;
    assert_eq!(result, true);
}

#[tokio::test]
async fn one_more_copy_never_leaves_another_contour_short() {
    let shares = probe(
        r#"
        const line = (y, length) => g.polyline([[0, y], [length, y]]);
        const square = g.polyline([[0, 0], [50, 0], [50, 50], [0, 50]], true);
        const guide = { contours: [line(0, 300), square, line(9, 100), g.polyline([[7, 7]]), g.polyline([])] };
        let before = guide.contours.map(() => 0);
        for (let count = 1; count <= 60; count++) {
            const places = make({ guide, count }), names = places.map(({ id }) => id);
            const now = guide.contours.map((_, i) => names.filter(name => name.startsWith(i + ",")).length);
            expect(places.length === count && new Set(names).size === count, count);
            expect(now.reduce((sum, n, i) => sum + (n - before[i]), 0) === 1 && now.every((n, i) => n >= before[i]), before, now);
            before = now;
        }
        return before;"#,
    )
    .await;
    assert_eq!(shares, json!([30, 19, 11, 0, 0]));
}

#[tokio::test]
async fn an_id_belongs_to_a_place_in_the_layout() {
    probe(
        r#"
        const idsOf = values => new Map(make(values).map(element => [element.id, element]));
        for (const [few, many] of [
            [{ count: 3, rows: 2 }, { count: 5, rows: 4 }],
            [{ layout: "Line", count: 3 }, { layout: "Line", count: 4 }],
            [{ layout: "Ring", count: 3 }, { layout: "Ring", count: 9 }],
        ]) {
            const [old, now] = [idsOf(few), idsOf(many)];
            for (const [id, { order }] of old) expect(now.has(id) && (few.rows || now.get(id).order === order), id);
            expect(now.size === (many.rows ?? 1) * many.count, now.size);
        }
        const [a, b] = [idsOf({ count: 4, rows: 4 }), idsOf({ count: 9, rows: 6, angle: 30, spacing: 12 })];
        for (const grid of [a, b]) expect(grid.get("2,3").order === grid.get("1,3").order + 1);
        expect([...idsOf({ count: 4 }).keys()].join() === [...idsOf({ count: 4, angle: 9, position: [1, 2, 3], plane: "Floor" }).keys()].join());
        "#,
    )
    .await;
}

#[tokio::test]
async fn points_keep_what_they_bring_along() {
    let mut engine = library().await;
    let mut run = |guide: Value, config: Value| {
        let inputs = json!({ "guide": guide });
        distribute(&mut engine, config, inputs)
    };
    let brought = json!([
        {"id":"b","order":2,"position":[1, 2],"rotation":30,"name":"x"},
        {"id":"a","order":0.5,"position":[3, 4, 5],"rotation":[10, 20, 30]},
        {"id":7,"order":2,"position":6},
    ]);
    let wall = run(brought.clone(), json!({}));
    assert_eq!(
        wall,
        json!([
            {"id":"b","order":2,"index":0,"position":[1, 2, 0],"rotation":[0, 0, 30]},
            {"id":"a","order":0.5,"index":0.5,"position":[3, 4, 5],"rotation":[10, 20, 30]},
            {"id":"7","order":2,"index":1,"position":[6, 0, 0],"rotation":[0, 0, 0]},
        ])
    );
    let floor = run(brought, json!({"plane":"Floor"}));
    let laid = json!([[1, 0, -2], [3, 4, 5], [6, 0, 0]]);
    assert_eq!(each(&floor, "position"), laid);
    assert_eq!(
        each(&floor, "rotation"),
        json!([[0, 30, 0], [10, 20, 30], [0, 0, 0]])
    );
    let plain = run(json!([5, [1, 2]]), json!({}));
    assert_eq!(each(&plain, "id"), json!(["0", "1"]));
    assert_eq!(each(&plain, "position"), json!([[5, 0, 0], [1, 2, 0]]));
    let ring = run(json!([]), json!({}));
    assert_eq!(ring, json!([]));
    let first = distribute(
        &mut engine,
        json!({"layout":"Ring","count":7,"angle":13}),
        json!({}),
    );
    let again = distribute(&mut engine, json!({}), json!({"guide":first}));
    assert_eq!(again, first);
}

#[tokio::test]
async fn a_layout_without_an_answer_says_why() {
    let mut engine = library().await;
    let dot = json!({"contours":[{"closed":false,"knots":[[5, 5, 0, 0, 0, 0]]}]});
    for (config, inputs, count) in [
        (json!({"count":0}), json!({}), 0),
        (json!({"count":-3}), json!({}), 0),
        (json!({"count":2.9,"rows":1.99}), json!({}), 2),
        (json!({"layout":"Line","count":0.5}), json!({}), 0),
        (json!({}), json!({"guide":{"contours":[]}}), 0),
        (json!({}), json!({"guide":dot}), 0),
        (json!({}), json!({"guide":[]}), 0),
        (json!({"count":100,"rows":100}), json!({}), 10_000),
    ] {
        let elements = distribute(&mut engine, config.clone(), inputs);
        assert_eq!(elements.as_array().unwrap().len(), count, "{config}");
    }
    let one = distribute(&mut engine, json!({"count":1,"rows":1}), json!({}));
    let expected =
        json!([{"id":"0,0","order":0,"index":0,"position":[0, 0, 0],"rotation":[0, 0, 0]}]);
    assert_eq!(one, expected);

    let line = |extra: Value| {
        let mut config = values(json!({"layout":"Line"}));
        config.extend(values(extra));
        json!(config)
    };
    let twice = json!([{"id":"a","position":1}, {"id":"a","position":2}]);
    let mut faults = Vec::new();
    for (config, inputs) in [
        (json!({"count":101,"rows":100}), json!({})),
        (json!({}), json!({ "guide": twice })),
        (
            json!({}),
            json!({"guide":[{"id":"a","position":1}, {"position":2}]}),
        ),
        (
            json!({}),
            json!({"guide":[{"order":1,"position":1}, {"position":2}]}),
        ),
        (json!({}), json!({"guide":[[1, 2, 3, 4]]})),
        (
            json!({}),
            json!({"guide":[{"position":1,"rotation":[1, 2]}]}),
        ),
        (line(json!({"spacing":[1e40, 0]})), json!({})),
        (json!({}), json!({"guide":null})),
        (json!({}), json!({"count":null})),
        (json!({}), json!({"position":null})),
    ] {
        let out = engine.execute("distribute", &values(config), &values(inputs));
        let out = out.unwrap();
        assert_eq!(
            [&out["elements"], &out["index"]],
            [&Value::Null, &Value::Null]
        );
        faults.push(out);
    }
    assert_eq!(faults.len(), 10);
    for (layout, key) in [
        ("Line", "radius"),
        ("Line", "rows"),
        ("Ring", "spacing"),
        ("Grid", "radius"),
    ] {
        let out = distribute(&mut engine, json!({"layout":layout}), json!({(key):null}));
        assert!(out.is_array(), "{layout} {key}");
    }
}

#[tokio::test]
async fn a_copy_is_scaled_then_turned_then_moved_on_its_place() {
    probe(
        r#"
        const corner = values => knots(spread({
            original: area([0, 0], [20, 0], [20, 10]), elements: [[100, 50]], move: [10, 5, 0], turn: [0, 0, 90], scale: [2, 3, 1], ...values,
        }).layers[0])[2];
        for (const [values, place] of [
            [{}, [80, 95]],
            [{ held: "Middle" }, [95, 75]],
            [{ held: "Base" }, [80, 75]],
            [{ elements: [{ position: [100, 50], rotation: 90 }] }, [55, 30]],
            [{ elements: [{ position: [100, 50, 7], rotation: [0, 0, 90] }] }, [55, 30]],
            [{ amount: 0 }, [120, 60]],
            [{ amount: 0, held: "Middle" }, [110, 55]],
            [{ amount: 0, held: "Base" }, [110, 60]],
            [{ move: [10, 5], turn: 90, scale: [2, 3] }, [80, 95]],
            [{ move: [0, 0], turn: 0, scale: 2 }, [140, 70]],
        ]) expect(near(corner(values), place), values, corner(values));
        "#,
    )
    .await;
}

#[tokio::test]
async fn an_amount_takes_a_copy_a_part_of_the_way() {
    probe(
        r#"
        const amount = [0, 0.25, 0.5, 1, 1.5, -0.5], elements = amount.map(() => 0);
        const first = values => spread({ original: area([1, 1], [2, 1], [2, 2]), elements, amount, ...values }).layers.map(layer => knots(layer)[0]);
        const moved = values => first({ move: [10, 0, 0], ...values }).map(([x]) => x - 1);
        expect(near(moved({}), [0, 2.5, 5, 10, 15, -5]), moved({}));
        expect(near(moved({ ease: "Smooth" }), [0, 1.5625, 5, 10, 15, -5]), moved({ ease: "Smooth" }));
        expect(near(moved({ pose: "0" }), [10, 7.5, 5, 0, -5, 15]));
        expect(near(moved({ pose: "0", ease: "Smooth" }), [10, 8.4375, 5, 0, -5, 15]));
        expect(near(moved({ amount: 0.3 }), elements.map(() => 3)));
        expect(near(first({ scale: [1, 4, 1] }).map(([, y]) => y), [1, 1.75, 2.5, 4, 5.5, -0.5]));
        expect(near(first({ turn: [0, 0, 90] })[2], [0, Math.SQRT2]) && near(first({ turn: [0, 0, 90] })[4], [-Math.SQRT2, 0]));

        const faulty = (n, amount) => spread({ original: area([0, 0]), elements: Array(n).fill(0), amount });
        expect(faulty(5, [1, 1, 1]) === "3 strengths for 5 places" && faulty(2, [1]) === "1 strength for 2 places" && faulty(1, []) === "0 strengths for 1 place");
        expect(faulty(0, []).layers.length === 0);
        "#,
    )
    .await;
}

#[tokio::test]
async fn color_and_opacity_follow_the_amount_too() {
    probe(
        r#"
        const fade = { gradient: "linear", from: [0, 0], to: [10, 0], stops: [[0, 0, 0, 0, 1], [1, 1, 1, 1, 0.5]] };
        const stroke = { paint: fade, width: 2, offset: 1, dash: [3], cap: "round", join: "miter" };
        const original = { layers: [{ path: { contours: [g.polyline([[0, 0], [10, 0], [10, 10]], true)] }, fill: [0.2, 0.4, 0.6, 0.5], stroke }] };
        const shown = values => spread({ original, elements: [0], color: [1, 0, 0], opacity: 0.2, ...values }).layers;
        expect(JSON.stringify(shown({ amount: 0 })) === JSON.stringify(original.layers), shown({ amount: 0 }));
        const [half] = shown({ amount: 0.5 });
        expect(near(half.fill, [0.6, 0.2, 0.3, 0.3]), half.fill);
        expect(near(half.stroke.paint.stops.flat(), [0, 0.5, 0, 0, 0.6, 1, 1, 0.5, 0.5, 0.3]), half.stroke.paint);
        expect(near(shown({ amount: 1, color: [1, 0, 0, 0.5] })[0].fill, [0.6, 0.2, 0.3, 0.1]));
        expect(near(shown({ amount: 1, color: undefined })[0].fill, [0.2, 0.4, 0.6, 0.1]));
        expect(near(shown({ amount: 3, opacity: 1 })[0].fill, [1, 0, 0, 0.5]) && near(shown({ amount: -1 })[0].fill, [0.2, 0.4, 0.6, 0.5]));
        expect(shown({ elements: [0, 0, 0], amount: [0, 1, 0.5], opacity: 0 }).length === 2);
        const [large] = shown({ scale: [2, 2, 1] });
        expect(near([large.stroke.width, large.stroke.offset, ...large.stroke.dash, ...large.stroke.paint.to], [4, 2, 6, 20, 0]), large.stroke);
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_drawing_turns_in_space_like_a_card() {
    probe(
        r#"
        const card = values => spread({ original: area([0, 0], [10, 0], [10, 4]), elements: [0], ...values }).layers.map(layer => knots(layer).flat());
        const flat = [0, 0, 10, 0, 10, 4];
        expect(near(card({ turn: [0, 60, 0] })[0], [0, 0, 5, 0, 5, 4]) && near(card({ turn: [60, 0, 0] })[0], [0, 0, 10, 0, 10, 2]));
        expect(near(card({ turn: [0, 180, 0] })[0], [0, 0, -10, 0, -10, 4]));
        expect(!card({ turn: [0, 90, 0] }).length && !card({ turn: [90, 0, 0] }).length && !card({ scale: [0, 1, 1] }).length);
        expect(near(card({ move: [0, 0, 70], scale: [1, 1, 9] })[0], flat) && near(card({ elements: [[0, 0, -30]] })[0], flat));
        "#,
    )
    .await;
}

#[tokio::test]
async fn blocks_grow_from_the_ground_they_stand_on() {
    probe(
        r#"
        const amount = [0, 0.2, 0.4, 0.6, 0.8, 1], elements = make({ plane: "Floor", count: 3, rows: 2, spacing: 1.5, position: [1, 2, 3] });
        const original = solid({ divisions: 2 }), count = original.vertices, plain = columns(original);
        const blocks = spread({ original, elements, amount, scale: [1, 4, 1], held: "Base" }), { position, normal, uv, face, copy, color } = columns(blocks);
        expect(blocks.vertices === 6 * count && Object.keys(blocks.mesh).join() === "position,normal,uv,face,copy,color", blocks);
        elements.forEach(({ position: [x, y, z] }, k) => {
            const at = Array.from({ length: count }, (_, i) => row(position, count * k + i)), range = axis => [min(...at.map(p => p[axis])), max(...at.map(p => p[axis]))];
            expect(near([range(0), range(2)].flat(), [x - 0.5, x + 0.5, z - 0.5, z + 0.5], 1e-6), k);
            expect(near(range(1), [y, y + 1 + 3 * amount[k]], 1e-6), k, range(1));
            for (let i = 0; i < count; i++) {
                const own = count * k + i;
                expect(copy[own] === k && face[own] === plain.face[i] && near(row(uv, own, 2), row(plain.uv, i, 2), 0) && near(row(normal, own), row(plain.normal, i), 0), k, i);
                expect(near(row(color, own, 4), [1, 1, 1, 1], 0));
            }
        });
        let volume = 0;
        for (let i = 0; i < blocks.vertices; i += 3) volume += dot(row(position, i), cross(row(position, i + 1), row(position, i + 2))) / 6;
        expect(near(volume, 6 + 3 * 3, 1e-5), volume);
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_turn_of_the_view_makes_no_other_copies() {
    probe(
        r#"
        const inputs = { ...fresh(instance), original: solid(), elements: [[0, 0, 0], [2, 0, 0]] };
        const run = (values = {}, config = {}) => instance.execute({
            inputs: { ...inputs, ...values }, config: { ...instance.config, ...config }, connected: ["original", "elements"],
        }).copies;
        const first = run();
        expect(run({}, { view: [10, 20] }) === first);
        for (const other of [run({ scale: [1, 2, 1] }), run({ elements: [[0, 0, 0], [3, 0, 0]] }), run({}, { held: "Base" }), run({ original: solid() })])
            expect(other !== first && other.resourceId !== first.resourceId);
        const tall = columns(run({ scale: [1, 2, 1] })).position;
        expect(max(...tall.filter((_, i) => i % 3 === 1)) === 1);
        "#,
    )
    .await;
}

#[tokio::test]
async fn the_outside_of_a_copied_mesh_stays_outside() {
    probe(
        r#"
        const same = (a, b) => near(a, b, 1e-5);
        for (const shape of ["Box", "Sphere"]) for (const [scale, turn] of [
            [[1, 3, 0.5], [20, 30, 40]], [[-1, 1, 1], [0, 0, 0]], [[2, -1, -3], [50, 0, 0]], [[-1, -2, -3], [0, 70, 10]],
        ]) {
            const original = solid({ shape, divisions: 4 }), plain = columns(original);
            const values = { ...fresh(instance), original, elements: [{ position: [4, 5, 6], rotation: [0, 45, 0] }], scale, turn, held: "Middle" };
            const { places: [{ transform }] } = copies.arrangeCopies(values, values), { position, normal, uv, face } = columns(spread(values));
            const inward = scale.reduce((sign, n) => sign * n, 1) < 0;
            for (let i = 0; i < original.vertices; i += 3) {
                const [a, b, c] = [0, 1, 2].map(k => row(position, i + k)), out = cross(minus(b, a), minus(c, a)), center = minus(a, [4, 5, 6]);
                expect(dot(out, center) > 0, shape, scale, i);
                for (let k = 0; k < 3; k++) {
                    const from = i + (inward ? [0, 2, 1][k] : k), p = row(plain.position, from), n = row(normal, i + k);
                    expect(same(row(position, i + k), transforms.point(transform, p)), shape, scale, i, k);
                    expect(same(row(uv, i + k, 2), row(plain.uv, from, 2)) && face[i + k] === plain.face[from]);
                    expect(near(hypot(...n), 1, 1e-6) && dot(n, minus(row(position, i + k), [4, 5, 6])) > 0, shape, scale, n);
                    const own = row(plain.normal, from), one = cross(own, abs(own[0]) < 0.6 ? [1, 0, 0] : [0, 1, 0]);
                    for (const along of [one, cross(own, one)]) expect(abs(dot(n, transforms.direction(transform, along))) < 1e-5, shape, scale, n);
                }
            }
        }
        const { position, normal } = columns(spread({ original: solid(), elements: [0], scale: [1, 0, 1], turn: [0, 0, 90] }));
        for (let i = 0; i < 36; i++) expect(near(position[3 * i], 0, 1e-6) && near(hypot(...row(normal, i)), 1, 1e-6), i, row(normal, i));

        const ring = make({ layout: "Ring", plane: "Floor", count: 7, radius: 5, angle: 20 }), original = solid(), { face } = columns(original);
        const around = columns(spread({ original, elements: ring }));
        ring.forEach(({ position }, k) => {
            const front = 36 * k + face.indexOf(0);
            expect(near(row(around.normal, front), position.map(n => n / 5), 1e-6), k);
        });
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_copied_mesh_keeps_its_columns_and_takes_a_tint() {
    probe(
        r#"
        const { vector, number } = types, corners = [0, 0, 0, 1, 0, 0, 0, 1, 0];
        const colored = (size, color) => createMesh({ position: vector(3), color: vector(size), copy: number(), heat: number() },
            { position: corners, color, copy: [9, 9, 9], heat: [0.5, 1, 2] });
        const tinted = values => columns(spread({ elements: [0, 0, 0], amount: [0, 0.5, 1], color: [1, 0, 0, 0.5], opacity: 0.5, ...values }));
        const white = tinted({ original: solid() }).color;
        expect(near([0, 36, 72].flatMap(i => row(white, i, 4)), [1, 1, 1, 1, 1, 0.75, 0.75, 0.75, 1, 0.5, 0.5, 0.5]), [0, 36, 72].map(i => row(white, i, 4)));
        const own = tinted({ original: colored(4, [0, 0, 1, 0.5, 0, 1, 0, 1, 0, 0, 0, 0]) });
        expect(near(own.color, [
            0, 0, 1, 0.5, 0, 1, 0, 1, 0, 0, 0, 0,
            0.25, 0, 0.75, 0.375, 0.25, 0.75, 0, 0.75, 0.25, 0, 0, 0,
            0.5, 0, 0.5, 0.25, 0.5, 0.5, 0, 0.5, 0.5, 0, 0, 0,
        ]), own.color);
        const three = tinted({ original: colored(3, [0, 0, 1, 0, 1, 0, 0, 0, 0]) });
        expect(near(row(three.color, 0, 4), [0, 0, 1, 1]) && near(row(three.color, 6, 4), [0.5, 0, 0.5, 0.5]));
        expect(near(own.heat, [0.5, 1, 2, 0.5, 1, 2, 0.5, 1, 2]) && near(own.copy, [0, 0, 0, 1, 1, 1, 2, 2, 2]));
        for (const original of [solid(), colored(4, [0, 0, 1, 0.5, 0, 1, 0, 1, 0, 0, 0, 0]), colored(3, [0, 0, 1, 0, 1, 0, 0, 0, 0])]) {
            const values = { ...fresh(instance), original, elements: [0, 0, 0], amount: [0, 0.3, 1], color: [1, 0.5, 0, 0.5], opacity: 0.25 };
            const paint = copies.painter(original, values.color), { color } = columns(copies.makeCopies(values, values));
            copies.arrangeCopies(values, values).places.forEach((place, k) => {
                for (let i = 0; i < original.vertices; i++)
                    expect(near(paint(place, i), row(color, original.vertices * k + i, 4), 1e-6), k, i);
            });
        }

        const none = spread({ original: solid(), elements: [] });
        expect(none.vertices === 0 && Object.keys(none.mesh).length === 6);
        const triangles = n => createMesh({ position: vector(3) }, { position: new Float32Array(9 * n) });
        expect(spread({ original: triangles(3000), elements: Array(100).fill(0) }).vertices === 900_000);
        expect(spread({ original: triangles(3001), elements: Array(100).fill(0) }) === "Too many triangles");
        expect(spread({ original: area(), elements: Array(10_001).fill(0) }) === "At most 10,000");
        expect(spread({ original: area(), elements: ["A"] }) === "Position missing");
        expect(spread({ original: solid(), elements: [0], scale: 1e31 }) === "Too large");
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_wave_builds_only_the_meshes_that_someone_reads() {
    probe(
        r#"
        let read = 0;
        const { vector } = types, corners = [0, 0, 0, 1, 0, 0, 0, 1, 0];
        const original = createMesh({ position: vector(3) }, () => { read++; return { position: corners }; }, 3);
        const values = { ...fresh(instance), original, elements: make({ count: 100, rows: 100 }), held: "Middle", scale: [1, 4, 1] };
        const amount = tick => values.elements.map(({ index }) => index * tick / 50);
        const ticks = Array.from({ length: 50 }, (_, tick) => copies.makeCopies({ ...values, amount: amount(tick) }, values));
        expect(read === 0 && ticks.every(copies => copies.vertices === 30_000), read);
        const height = copies => max(...columns(copies).position.filter((_, i) => i % 3 === 1)), top = make({ count: 100, rows: 100 })[0].position[1];
        expect(near(height(ticks[0]), top + 0.5, 1e-3) && read === 1, height(ticks[0]), top);
        const { position } = columns(ticks[49]), last = values.elements.at(-1).position;
        expect(near(row(position, 29_999), [last[0] - 0.5, last[1] + 0.5 * (1 + 3 * 49 / 50), 0], 1e-3) && read === 1, row(position, 29_999), last);
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_copied_mesh_crosses_to_an_async_node_and_back() {
    let mut engine = library().await;
    let beside = format!(
        r#"import instance from "{ROOT}/libraries/scene/instance.js";
        export default {{ ...instance, execute: async context => instance.execute(context) }};"#
    );
    engine.register("beside", beside).await.unwrap();
    let copies_of = |width: f64| {
        let pose = json!({"move":[0, 2, 0],"turn":[0, 30, 0],"scale":[1, -2, 1],"opacity":0.5});
        let nodes = json!([
            {"id":"box","kind":"mesh","config":{"divisions":1,"width":width}},
            {"id":"row","kind":"distribute","config":{"layout":"Line","count":3,"spacing":[5, 5]}},
            {"id":"blocks","kind":"instance","config":pose},
            {"id":"here","kind":"instance","config":pose},
            {"id":"there","kind":"beside","config":pose},
        ]);
        let wires = [
            ("box:mesh", "blocks:original"),
            ("row:elements", "blocks:elements"),
            ("blocks:copies", "here:original"),
            ("row:elements", "here:elements"),
            ("blocks:copies", "there:original"),
            ("row:elements", "there:elements"),
        ];
        graph(nodes, &wires)
    };
    let columns = ["position", "normal", "uv", "face", "copy", "color"];
    {
        let mut compiled = engine.compile(&copies_of(1.)).unwrap();
        let copies = compiled.run().unwrap()["there"]["copies"].clone();
        assert_eq!(copies["vertices"], 3 * 3 * 36);
        for column in columns {
            let mut read = |id| compiled.read_buffer(id, "copies", Some(column)).unwrap();
            assert!(read("here") == read("there"), "{column}, compiled");
        }
    }
    let mut live = engine.live(&copies_of(1.)).unwrap();
    for width in [1., 3.] {
        live.update(&copies_of(width)).unwrap();
        live.step().unwrap();
        assert!(live.settle(Duration::from_secs(10)).unwrap());
        let time = Duration::from_secs_f64(live.step().unwrap().time);
        let both = ["here", "there"].map(String::from);
        live.refresh_at(&both, time).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        for column in columns {
            let mut read = |id| live.read_buffer(id, "copies", Some(column)).unwrap();
            assert!(read("here") == read("there"), "{column}, {width} wide");
        }
    }
}

#[tokio::test]
async fn one_edit_to_the_original_changes_every_copy() {
    let mut engine = library().await;
    let scene = "export default {
        inputs: { mesh: mesh({ position: vector(3), copy: number() }) }, outputs: { vertices: number() },
        execute: ({ inputs: { mesh } }) => ({ vertices: mesh ? mesh.vertices : -1 }) }";
    engine.register("scene", scene).await.unwrap();
    let made = |block: Value, original: &str, scene: bool| {
        let nodes = json!([
            {"id":"box","kind":"mesh","config":block},
            {"id":"ball","kind":"mesh","config":{"shape":"Sphere","width":3,"height":3,"depth":3,"divisions":2}},
            {"id":"outline","kind":"shape","config":{"width":4,"height":1}},
            {"id":"card","kind":"paint","config":{"width":0}},
            {"id":"places","kind":"distribute","config":{"layout":"Line","count":3,"spacing":[5, 5]}},
            {"id":"show","kind":"instance"},
            {"id":"scene","kind":"scene"},
        ]);
        let mut wires = vec![
            ("places:elements", "show:elements"),
            ("outline:path", "card:path"),
        ];
        if !original.is_empty() {
            wires.push((original, "show:original"));
        }
        if scene {
            wires.push(("show:copies", "scene:mesh"));
        }
        graph(nodes, &wires)
    };
    let ids = ["show", "scene", "places"].map(String::from);
    let plain = json!({"divisions":1});
    let mut live = engine.live(&made(plain.clone(), "box:mesh", true)).unwrap();
    live.refresh(&ids).unwrap();
    agree(
        &spans(&mut live, "show", 0),
        &[[-5.5, -4.5], [-0.5, 0.5], [4.5, 5.5]],
    );
    let places = live.results()["places"]["elements"].clone();
    let vertices = |live: &LiveGraph| live.results()["scene"]["vertices"].as_u64().unwrap();
    assert_eq!(vertices(&live), 3 * 36);

    for (config, half, count) in [
        (json!({"divisions":1,"width":2}), 1., 3 * 36),
        (json!({"divisions":3,"width":2}), 1., 3 * 36 * 9),
        (
            json!({"divisions":1,"shape":"Plane","width":0.5}),
            0.25,
            3 * 6,
        ),
    ] {
        live.update(&made(config, "box:mesh", true)).unwrap();
        live.refresh(&ids).unwrap();
        agree(
            &spans(&mut live, "show", 0),
            &[-5., 0., 5.].map(|x| [x - half, x + half]),
        );
        assert_eq!(vertices(&live), count);
        assert_eq!(live.results()["places"]["elements"], places);
    }
    live.update(&made(plain.clone(), "ball:mesh", true))
        .unwrap();
    live.refresh(&ids).unwrap();
    agree(&spans(&mut live, "show", 1), &[[-1.5, 1.5]; 3]);
    assert_eq!(vertices(&live), 3 * 144);

    let error = live
        .update(&made(plain.clone(), "card:drawing", true))
        .unwrap_err();
    let error = error.to_string();
    assert!(
        error.contains("show.copies") && error.contains("scene.mesh"),
        "{error}"
    );
    live.refresh(&ids).unwrap();
    assert_eq!(vertices(&live), 3 * 144);
    live.update(&made(plain.clone(), "card:drawing", false))
        .unwrap();
    live.refresh(&ids).unwrap();
    let copies = &live.results()["show"]["copies"];
    agree(&outlines(copies, 0), &[[-7., -3.], [-2., 2.], [3., 7.]]);
    agree(&outlines(copies, 1), &[[-0.5, 0.5]; 3]);
    live.update(&made(plain, "", false)).unwrap();
    live.refresh(&ids).unwrap();
    assert!(live.results()["show"]["copies"].is_null());
}

#[tokio::test]
async fn a_missing_value_leaves_no_copies() {
    let mut engine = library().await;
    let drawing = json!({"layers":[{"path":{"contours":[{"closed":true,"knots":[[0, 0, 0, 0, 0, 0], [1, 1, 0, 0, 0, 0]]}]},"fill":[1, 1, 1, 1]}]});
    let all = json!({"original":drawing,"elements":[[1, 2], [3, 4]],"amount":[0, 1],"move":[1, 2],"turn":30,
        "scale":2,"color":[1, 0, 0],"opacity":0.5});
    let mut copies = |inputs: &Value| {
        let out = engine.execute("instance", &Values::new(), &values(inputs.clone()));
        out.unwrap()["copies"].clone()
    };
    assert_eq!(copies(&all)["layers"].as_array().unwrap().len(), 2);
    for key in all.as_object().unwrap().keys() {
        let mut inputs = all.clone();
        inputs[key] = Value::Null;
        assert!(copies(&inputs).is_null(), "{key}");
    }
    let mut inputs = all.clone();
    inputs["amount"] = json!([0, 0.5, 1]);
    assert!(copies(&inputs).is_null());

    for (kind, config) in [
        ("instance", json!({"held":"Top"})),
        ("instance", json!({"pose":2})),
        ("instance", json!({"ease":"Bounce"})),
        ("instance", json!({"view":[0, 91]})),
        ("instance", json!({"move":[1, 2]})),
        ("instance", json!({"amount":[1]})),
        ("distribute", json!({"layout":"Spiral"})),
        ("distribute", json!({"plane":"Side"})),
        ("distribute", json!({"square":0})),
        ("distribute", json!({"position":[1, 2]})),
    ] {
        let wrong = graph(json!([{"id":"n","kind":kind,"config":config}]), &[]);
        assert!(engine.compile(&wrong).is_err(), "{kind} {config}");
    }
}

#[tokio::test]
async fn equal_instances_do_not_share_their_faults() {
    for busy in ["a", "b"] {
        let limit = Duration::from_millis(1500);
        let engine = Engine::for_editor(include_str!("../src/prelude.js"), limit).unwrap();
        let mut engine = prepare(engine).await;
        let heavy = format!(
            r#"import {{ drawing, polyline }} from "{ROOT}/libraries/graphics/index.js";
            const path = {{ contours: [polyline([[0, 0], [1, 0], [0, 1]], true)] }};
            export default {{ outputs: {{ drawing: drawing() }},
                execute: () => ({{ drawing: {{ layers: Array.from({{ length: 5000 }}, () => ({{ path, fill: [0, 0, 0, 1] }})) }} }}) }};"#
        );
        engine.register("heavy", heavy).await.unwrap();
        let scene = |overload: bool| {
            let nodes = json!([
                {"id":"box","kind":"mesh","config":{"divisions":1}},
                {"id":"heavy","kind":"heavy"},
                {"id":"row","kind":"distribute","config":{"layout":"Line","count":3,"spacing":[5, 5]}},
                {"id":"all","kind":"distribute","config":{"count":100,"rows":100}},
                {"id":"a","kind":"instance"},
                {"id":"b","kind":"instance"},
            ]);
            let mut wires = vec![];
            for (original, elements) in [("a:original", "a:elements"), ("b:original", "b:elements")]
            {
                let more = overload && original.starts_with(busy);
                wires.push((if more { "heavy:drawing" } else { "box:mesh" }, original));
                wires.push((if more { "all:elements" } else { "row:elements" }, elements));
            }
            graph(nodes, &wires)
        };
        let ids = ["a", "b"].map(String::from);
        let mut live = engine.live(&scene(false)).unwrap();
        live.refresh(&ids).unwrap();
        live.update(&scene(true)).unwrap();
        live.refresh(&ids).unwrap();
        assert!(
            live.errors()[busy].contains("timed out"),
            "{:?}",
            live.errors()
        );
        let other = if busy == "a" { "b" } else { "a" };
        assert_eq!(spans(&mut live, other, 0).len(), 3, "beside {busy}");
    }
}
