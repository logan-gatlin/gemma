use crate::common::{close, graph, graphics, library_node, node_file, refused};
use crate::patience::until;
use gemma::{Engine, LiveGraph, MediaBuffer, Values};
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

async fn probe(kind: &str, code: &str) -> Value {
    probe_fed(kind, json!({}), code).await
}

async fn probe_fed(kind: &str, inputs: Value, code: &str) -> Value {
    let mut engine = Engine::new().unwrap();
    let node = match kind {
        "" => String::new(),
        kind => format!(
            "import * as used from {:?}; const {kind} = used.default;",
            node_file(kind)
        ),
    };
    let source = format!(
        r#"
        import * as types from "@gemma/core";
        import * as layouts from "{ROOT}/libraries/scene/layouts.ts";
        import * as copies from "{ROOT}/libraries/scene/copies.ts";
        import * as g from "{ROOT}/libraries/graphics/index.ts";
        {node}
        import {{ surfaceOf }} from "{ROOT}/libraries/scene/primitives.ts";
        import {{ isClosed }} from "{ROOT}/libraries/scene/surface.ts";
        import {{ bare, trailed }} from "{ROOT}/libraries/scene/tails.ts";
        import * as settling from "{ROOT}/libraries/scene/places.ts";
        import {{ posed }} from "{ROOT}/libraries/scene/posed.ts";
        import {{ directionOf }} from "{ROOT}/libraries/motion/radar.ts";
        import {{ weigh }} from "{ROOT}/libraries/motion/weights.ts";
        import {{ between }} from "{ROOT}/libraries/scene/between.ts";
        import {{ carried }} from "{ROOT}/libraries/scene/carried.ts";
        import {{ middlesOf, snugOf, tableOf, told }} from "{ROOT}/libraries/scene/dots.ts";
        import {{ pushed }} from "{ROOT}/libraries/scene/pushes.ts";
        import {{ spaces }} from "@gemma/core/internal.ts";
        import {{ columnOf }} from "{ROOT}/libraries/graphics/internal.ts";
        import {{ about, compute, computeColumns, fromRecord }} from "{ROOT}/libraries/graphics/pass.ts";
        const {{ seatsOf, withoutGaps }} = settling;
        const {{ transforms }} = types, {{ abs, hypot, max, min, round }} = Math;
        const fresh = ports => Object.fromEntries(Object.entries(ports).map(([key, {{ input, value }}]) => [key, value ?? (input?.optional ? undefined : null)]));
        const standard = {{ layout: "Grid", plane: "Wall", turn: "Follow", count: 5, rows: 5, radius: 200, rotation: 0, spacing: [120, 120], position: [0, 0, 0], seed: 0 }};
        const items = places => Array.from({{ length: places.length }}, (_, i) => Object.fromEntries(Object.entries(about(places).points).map(([name, {{ length, items }}]) =>
            [name, items ? row(places[name], i, length) : places[name][i]])));
        const make = values => items(layouts.arrange({{ ...standard, ...values }}));
        const spread = ({{ original, elements, held = "Origin" }}) => copies.copied(original, elements, held).copies;
        const area = (...points) => ({{ layers: [{{ path: g.polyline(points, true), fill: [0, 0, 0, 1] }}] }});
        const knots = layer => g.layersOf({{ layers: [layer] }})[0].path.contours[0].knots.map(knot => knot.slice(0, 2));
        const solid = ({{ divisions = 1, shape = "Box", width = 1 }} = {{}}) => surfaceOf(shape, [width, 1, 1], divisions);
        const columns = handle => Object.fromEntries(Object.keys(about(handle).mesh).map(key => [key, handle[key]]));
        const row = (column, i, size = 3) => [...column.subarray(size * i, size * i + size)];
        const turned = (rotation, v) => spaces.direction(transforms.from({{ rotation }}), v);
        const distance = (a, b) => hypot(...a.map((n, i) => n - b[i]));
        const dot = (a, b) => a.reduce((sum, n, i) => sum + n * b[i], 0);
        const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        const minus = (a, b) => a.map((n, i) => n - b[i]);
        const list = value => ArrayBuffer.isView(value) ? [...value] : [value].flat();
        const near = (a, b, tolerance = 1e-9) => {{
            const [one, two] = [list(a), list(b)];
            return one.length === two.length && one.every((n, i) => abs(n - two[i]) <= tolerance);
        }};
        const expect = (condition, ...about) => {{ if (!condition) throw Error("unexpected: " + JSON.stringify(about)); }};
        export default {{
            inputs: {{ items: optional(union(any(), array(any()))) }},
            outputs: {{ result: any() }},
            execute: () => ({{ result: (() => {{ {code} }})() ?? true }}),
        }};"#
    );
    engine.register("probe", source).await.unwrap();
    let found = engine.execute("probe", &Values::new(), &values(inputs));
    found.unwrap()["result"].clone()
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

fn each(elements: &Value, key: &str) -> Value {
    let elements = elements.as_array().expect("a list of elements");
    elements
        .iter()
        .map(|element| element[key].clone())
        .collect()
}

fn distribute(engine: &mut Engine, config: Value, inputs: Value) -> Value {
    let out = engine.execute("distribute", &values(config), &values(inputs));
    out.unwrap()["places"].clone()
}

#[tokio::test]
async fn every_layout_is_exact_and_centered_on_its_position() {
    let mut engine = library("distribute").await;
    let mut make = |config: Value| distribute(&mut engine, config, json!({}));

    let line = make(json!({"layout":"Line","spacing":[100, 100]}));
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
    let up = make(json!({"layout":"Line","count":3,"rotation":90,"spacing":[100, 100]}));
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
    let turned = make(json!({"count":2,"rows":2,"spacing":[10, 40],"rotation":-90}));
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
        "", r#"
        for (const layout of ["Line", "Ring", "Grid"]) for (const angle of [0, 33, 90, -120]) {
            const values = { layout, rotation: angle, count: 5, rows: 3, spacing: [2, 3], radius: 4 };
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
            for (const { position, rotation } of make({ layout: "Ring", count, rotation: angle, plane, radius: 5 }))
                expect(near(turned(rotation, side), position.map(n => n / 5)), plane, count, angle, position);
        "#,
    )
    .await;
    assert_eq!(result, true);
}

#[tokio::test]
async fn copies_on_a_path_take_equal_steps_and_face_forward() {
    let result = probe(
        "", r#"
        const open = make({ layout: "Path", guide: g.polyline([[0, 0], [300, 0], [300, 100]]), count: 5 });
        expect(near(open.flatMap(e => e.position), [0, 0, 0, 100, 0, 0, 200, 0, 0, 300, 0, 0, 300, 100, 0]), open);
        expect(near(open.map(e => e.rotation[2]).slice(0, 3), [0, 0, 0]) && near(open[4].rotation, [0, 0, 90]), open);
        const closed = make({ layout: "Path", guide: g.polyline([[0, 0], [100, 0], [100, 100], [0, 100]], true), count: 8 });
        expect(near(closed.flatMap(e => e.position.slice(0, 2)), [0, 0, 50, 0, 100, 0, 100, 50, 100, 100, 50, 100, 0, 100, 0, 50]), closed);

        const s = { contours: [{ closed: false, knots: [g.knot([-200, -50], [0, 0], [0, 260]), g.knot([200, 50], [0, -260], [0, 0])] }] };
        const fine = g.flatten(s, 1e-7)[0].points, lengths = [0];
        for (let i = 1; i < fine.length; i++) lengths.push(lengths[i - 1] + distance(fine[i], fine[i - 1]));
        const total = lengths.at(-1), count = 23, places = make({ layout: "Path", guide: s, count });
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
        const along = make({ layout: "Path", guide: circle, count: 12 }), ring = make({ layout: "Ring", count: 12, radius: r });
        along.forEach(({ position, rotation }, i) => {
            expect(distance(position, ring[i].position) < 0.15, i, position, ring[i].position);
            const [ahead, out] = [[1, 0, 0], [0, 1, 0]].map(v => turned(rotation, v)), top = turned(ring[i].rotation, [0, 1, 0]);
            expect(near(out, top.map(n => -n), 0.01) && near(ahead[0] * out[1] - ahead[1] * out[0], 1), i);
        });
        const flat = make({ layout: "Path", guide: s, count: 4, plane: "Floor", position: [9, 9, 9], rotation: 77, radius: 3 }), wall = make({ layout: "Path", guide: s, count: 4 });
        flat.forEach(({ position }, i) => expect(near(position, [wall[i].position[0], 0, -wall[i].position[1]])));
        "#,
    )
    .await;
    assert_eq!(result, true);
}

#[tokio::test]
async fn one_more_copy_never_leaves_another_contour_short() {
    let shares = probe(
        "", r#"
        const line = (y, length) => g.polyline([[0, y], [length, y]]);
        const square = g.polyline([[0, 0], [50, 0], [50, 50], [0, 50]], true);
        const guide = g.together([line(0, 300), square, line(9, 100), g.polyline([[7, 7]]), g.polyline([])]);
        let before = guide.contours.map(() => 0);
        for (let count = 1; count <= 60; count++) {
            const places = make({ layout: "Path", guide, count }), names = places.map(({ id }) => id);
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
        "", r#"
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
        const [a, b] = [idsOf({ count: 4, rows: 4 }), idsOf({ count: 9, rows: 6, rotation: 30, spacing: 12 })];
        for (const grid of [a, b]) expect(grid.get("2,3").order === grid.get("1,3").order + 1);
        expect([...idsOf({ count: 4 }).keys()].join() === [...idsOf({ count: 4, rotation: 9, position: [1, 2, 3], plane: "Floor" }).keys()].join());
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_layout_without_an_answer_says_why() {
    let mut engine = library("distribute").await;
    let dot = json!({"contours":[{"closed":false,"knots":[[5, 5, 0, 0, 0, 0]]}]});
    for (config, inputs, count) in [
        (json!({"count":0}), json!({}), 0),
        (json!({"count":-3}), json!({}), 0),
        (json!({}), json!({"count":2.9,"rows":1.99}), 2),
        (json!({"layout":"Line"}), json!({"count":0.5}), 0),
        (
            json!({"layout":"Path"}),
            json!({"guide":{"contours":[]}}),
            0,
        ),
        (json!({"layout":"Path"}), json!({ "guide": dot }), 0),
        (json!({"count":100,"rows":100}), json!({}), 10_000),
        (json!({"count":2}), json!({"items":["a", null, "c"]}), 3),
        (json!({"layout":"Ring"}), json!({"items":[[1], [2, 3]]}), 2),
        (json!({}), json!({"items":[]}), 0),
    ] {
        let elements = distribute(&mut engine, config.clone(), inputs);
        assert_eq!(elements.as_array().unwrap().len(), count, "{config}");
    }
    let short = distribute(
        &mut engine,
        json!({"count":2,"spacing":[100, 100]}),
        json!({"items":[1, 2, 3]}),
    );
    assert_eq!(short[2]["position"], json!([-50, -50, 0]));
    let one = distribute(&mut engine, json!({"count":1,"rows":1}), json!({}));
    let expected =
        json!([{"id":"0,0","order":0,"index":0,"position":[0, 0, 0],"rotation":[0, 0, 0]}]);
    assert_eq!(one, expected);

    for (config, told) in [
        (
            json!({"count":1001,"rows":1000}),
            "At most 1,000,000 places",
        ),
        (json!({"layout":"Line","spacing":[1e40, 0]}), "too large"),
    ] {
        let refused = engine.execute("distribute", &values(config), &Values::new());
        assert!(refused.unwrap_err().to_string().contains(told), "{told}");
    }
    for (config, inputs) in [
        (json!({"layout":"Path"}), json!({"guide":null})),
        (json!({}), json!({"count":null})),
        (json!({}), json!({"items":null})),
        (json!({}), json!({"position":null})),
    ] {
        let elements = distribute(&mut engine, config.clone(), inputs);
        assert_eq!(elements, Value::Null, "{config}");
    }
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
async fn a_guide_decides_a_layout_that_takes_none() {
    let mut engine = Engine::new().unwrap();
    let source = format!(
        r#"import distribute from {:?};
        import {{ polyline }} from "{ROOT}/libraries/graphics/index.ts";
        import {{ surfaceOf }} from "{ROOT}/libraries/scene/primitives.ts";
        export default {{ ...distribute, execute(input) {{
            const guide = input.guide === "line" ? polyline([[0, 5], [20, 5]]) : surfaceOf("Sphere", [2, 2, 2], 16);
            return distribute.execute({{ ...input, guide }});
        }} }};"#,
        node_file("distribute")
    );
    engine.register("distribute", source).await.unwrap();
    let mut places = |guide: &str, count: usize| {
        let config = json!({"count":count});
        let made = distribute(&mut engine, config, json!({"guide":guide}));
        each(&made, "position")
    };
    let along = places("line", 3);
    close(&along, &json!([[0, 5, 0], [10, 5, 0], [20, 5, 0]]), 1e-9);
    let over = places("ball", 40);
    assert_eq!(over.as_array().unwrap().len(), 40);
    for place in over.as_array().unwrap() {
        let far = (0..3)
            .map(|i| place[i].as_f64().unwrap().powi(2))
            .sum::<f64>();
        assert!(far > 0.9 && far < 1.001, "{place}");
    }
}

#[tokio::test]
async fn scattered_places_cover_a_shape_evenly_and_stand_on_it() {
    probe(
        "", r#"
        const square = (left, size) => g.polyline([[left, 0], [left + size, 0], [left + size, size], [left, size]], true);
        const guide = g.together([square(0, 10), square(20, 20), g.polyline([[24, 4], [24, 16], [36, 16], [36, 4]], true)]);
        const flat = make({ layout: "Scatter", guide, count: 4000 }), inside = ([x, y], left, size) => x >= left && x <= left + size && y >= 0 && y <= size;
        const small = flat.filter(({ position }) => inside(position, 0, 10)).length / 4000;
        expect(flat.every(({ position: p }) => inside(p, 0, 10) || inside(p, 20, 20) && !(p[0] > 24.1 && p[0] < 35.9 && p[1] > 4.1 && p[1] < 15.9)));
        expect(abs(small - 100 / 356) < 0.03, small);
        expect(near(make({ layout: "Scatter", guide, count: 3 }).flatMap(place => place.position), flat.slice(0, 3).flatMap(place => place.position)));
        expect(!near(make({ layout: "Scatter", guide, count: 1, seed: 1 })[0].position, flat[0].position));
        for (const [plane, out] of [["Wall", [0, 0, 1]], ["Floor", [0, 1, 0]]]) {
            const placed = make({ layout: "Scatter", guide: solid(), count: 200, plane }), sides = new Set();
            for (const { position, rotation } of placed) {
                const way = turned(rotation, out), side = position.findIndex(n => abs(abs(n) - 0.5) < 1e-6);
                sides.add(side + 3 * (position[side] > 0));
                expect(side >= 0 && near(way, [0, 1, 2].map(k => k === side ? 2 * position[k] : 0), 1e-5), plane, position, way);
            }
            expect(sides.size === 6, plane, [...sides]);
        }
        "#,
    )
    .await;
}

#[tokio::test]
async fn edges_weld_seams_and_keep_borders_when_folds_are_filtered() {
    probe(
        "edges",
        r#"
        const check = (mesh, angle, count, corners) => {
            const { points, links } = used.edgesOf(mesh, angle, 2);
            const { from, to, opacity } = links, pairs = new Set(), ids = new Set();
            for (let i = 0; i < links.length; i++) if (opacity[i]) {
                const a = from[i], b = to[i];
                const key = [row(points.position, a), row(points.position, b)].sort().join("/");
                expect(a !== b && !pairs.has(key), key);
                pairs.add(key);
                ids.add(a);
                ids.add(b);
            }
            expect(pairs.size === count && ids.size === corners, pairs.size, ids.size, angle);
        };
        const box = solid();
        check(box, 0.1, 12, 8);
        check(box, 0, 18, 8);
        check(box, 90, 0, 0);
        check(solid({ shape: "Plane" }), 180, 4, 4);
        const folded = fromRecord(types.mesh({ position: types.vector(3) }), {
            position: [0,0,0, 1,0,0, 0,1,0, 1,0,0, 0,-0,0, 0,-1,1],
        });
        check(folded, 44, 5, 4);
        check(folded, 46, 4, 4);
        const triangles = position => fromRecord(types.mesh({ position: types.vector(3) }), { position });
        check(triangles([0,0,0, 1,0,0, 2,0,0]), 0, 0, 0);
        check(triangles([0,0,0, 1,0,0, 0,1,0, 1,0,0, 0,0,0, 0,-1,0.002]), 0.1, 5, 4);
        check(triangles([0,0,0, 1e-6,0,0, 0,1,0]), 0.1, 3, 3);
        "#,
    )
    .await;
}

#[tokio::test]
async fn near_points_are_joined_once_and_only_within_the_distance() {
    probe("connect", r#"
        const points = make({ layout: "Scatter", guide: solid(), count: 900 }).map(({ position }) => position.map(n => 100 * n)), distance = 7;
        const { links } = used.connected(points, { mode: "Near", distance, thickness: 1 }), [one, two, opacity] = ["from", "to", "opacity"].map(name => links[name]);
        const found = new Map();
        for (let i = 0; i < links.length; i++) if (one[i] !== two[i]) {
            const key = min(one[i], two[i]) + "," + max(one[i], two[i]);
            expect(!found.has(key), key);
            found.set(key, opacity[i]);
        }
        let count = 0;
        for (let i = 0; i < 900; i++) for (let j = i + 1; j < 900; j++) {
            const far = hypot(...minus(points[i], points[j]));
            if (abs(far - distance) < 1e-3) continue;
            expect((far < distance) === found.has(i + "," + j), i, j, far);
            if (far < distance) count++, expect(abs(found.get(i + "," + j) - (1 - far / distance)) < 1e-4, i, j);
        }
        expect(count > 500, count);
        "#,
    )
    .await;
}

#[tokio::test]
async fn particles_meet_all_that_are_within_reach_and_take_the_average() {
    probe(
        "", r#"
        const count = 900, reach = 40, points = make({ layout: "Scatter", guide: solid(), count }).map(({ position }) => position.map(n => 100 * n));
        const speeds = points.map((_, i) => [i % 7, i % 5, i % 3]), motion = Float32Array.from(speeds.flatMap(speed => [...speed, 0, 0]));
        const source = "input reach: f32 = 50;\nfn meet(p: Particle, other: Particle) -> vec3f { return other.velocity - p.velocity + other.position; }";
        const found = pushed(Float32Array.from(points.flat()), motion, [{ push: source, numbers: [reach, 0, 0, 0], images: [], lists: [] }], count, 1).read();
        let met = 0;
        points.forEach((here, i) => {
            const others = points.map((there, j) => [j, hypot(...minus(here, there))]).filter(([j, far]) => j !== i && far < reach);
            if (points.some((there, j) => j !== i && abs(hypot(...minus(here, there)) - reach) < 1e-3)) return;
            met += others.length;
            const push = [0, 1, 2].map(k => others.reduce((sum, [j]) => sum + speeds[j][k] - speeds[i][k] + points[j][k], 0) / max(1, others.length));
            expect(push.every((n, k) => abs(speeds[i][k] + n - found[5 * i + k]) < 1e-2), i, others.length, push);
        });
        expect(met > 50000, met);
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_particle_takes_on_the_speed_of_a_motion_map_and_none_outside_of_it() {
    let setup = include_str!("../libraries/scene/variants/force/Carry by Motion Map/setup.json");
    let setup: Value = serde_json::from_str(setup).unwrap();
    let source = &setup["nodes"]["force"]["settings"]["source"];
    probe(
        "", &format!("const push = {source};{}", r#"
        const code = `@group(0) @binding(0) var map: texture_storage_2d<rg32float, write>;
        @compute @workgroup_size(8, 8)
        fn main(@builtin(global_invocation_id) id: vec3u) { textureStore(map, id.xy, vec4f(-2, 1, 0, 0)); }`;
        const { map } = compute({ width: 64, height: 32, code, targets: { map: "rg32f" } });
        const carried = picture => {
            let motion = Float32Array.of(5, 6, 7, 0, 0, 5, 6, 7, 0, 0);
            for (let i = 0; i < 100; i++) motion = pushed(Float32Array.of(20, -10, 0, 20, -20, 0), motion, [{ push, numbers: [3, 0, 0, 0, 2.99, 0, 0, 0, 10, 0, 0, 0], images: [{ picture }], lists: [] }], 2, 0.01);
            return [0, 1].map(i => row(motion.read(), i, 5).slice(0, 3));
        };
        const [inside, outside] = carried(map);
        expect(near(inside, [200, 100, 0], 0.05) && near(outside, [5, 6, 7], 1e-3), inside, outside);
        expect(carried(null).every(speed => near(speed, [5, 6, 7], 1e-3)), carried(null));
        "#),
    )
    .await;
}

#[tokio::test]
async fn a_trail_follows_the_way_of_its_point_and_runs_out_behind_a_lost_one() {
    probe(
        "", r#"
        const span = 200, way = (id, tick) => [tick * tick / 100, 10 * id, tick];
        let state = bare, lines, now = 0, last = 0, first = 0;
        for (let i = 0; now < 300; i++) {
            const ticks = i && 1 + (i % 3 === 2), ids = [4, 7, 9, 12].filter(id => id !== 7 || now + ticks <= 250).filter(id => id !== 12 || now + ticks >= 280);
            now += ticks;
            if (ids.includes(7)) last = now;
            if (ids.includes(12)) first ||= now;
            const points = fromRecord(types.points({ position: types.vector(3), id: types.number() }), { length: ids.length, position: ids.flatMap(id => way(id, now)), id: ids });
            ({ state, lines } = trailed(points, state, { span, width: 1, time: now, period: 1 }));
        }
        const { points, links } = lines, position = points.position, scale = points.scale;
        const pieces = points.length / 4;
        expect(Number.isInteger(pieces) && pieces > 90, points.length);
        [4, 9, 12, 7].forEach((id, row) => {
            const dead = id === 7 ? now - last : 0;
            for (let k = 0; k < pieces; k++) {
                const at = row * pieces + k, age = max(dead, span * (1 - scale[at])), place = way(id, id === 12 ? max(first, now - age) : now - age);
                expect(k || age === dead, id, age, dead);
                if (age > dead) expect(place.every((n, i) => abs(n - position[3 * at + i]) < 0.02), id, k, age, place, position.slice(3 * at, 3 * at + 3));
            }
        });
        const [one, two] = ["from", "to"].map(name => links[name]);
        expect(one.every((n, i) => two[i] === n + 1 && two[i] % pieces) && one.length === 4 * (pieces - 1));
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_copy_is_scaled_then_turned_then_moved_to_its_place() {
    probe(
        "", r#"
        const corner = (place, held) => knots(spread({ original: area([0, 0], [20, 0], [20, 10]), elements: [place], held }).layers[0])[2];
        const place = { position: [110, 55, 0], rotation: [0, 0, 90], scale: [2, 3, 1] };
        for (const [given, held, at] of [
            [place, "Origin", [80, 95]], [place, "Middle", [95, 75]], [place, "Base", [80, 75]],
            [[100, 50], "Origin", [120, 60]], [[100, 50], "Middle", [110, 55]], [[100, 50], "Base", [110, 60]], [100, "Origin", [120, 10]],
            [{ position: [110, 55], rotation: 90, scale: [2, 3] }, "Origin", [80, 95]], [{ position: [100, 50], scale: 2 }, "Origin", [140, 70]],
        ]) expect(near(corner(given, held), at), given, held, corner(given, held));
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_pose_goes_as_far_as_its_strength() {
    let posed = "const posed = values => pose.execute({ ...fresh(pose.settings), ...fresh(pose.inputs), ...values }, {});";
    let area = json!({"layers":[{"path":{"contours":[{"closed":true,"knots":[[0, 0, 0, 0, 0, 0], [20, 0, 0, 0, 0, 0]]}]},"fill":[0, 0, 0, 1]}]});
    probe_fed(
        "pose", json!({"items": [{"position": [0, 0, 0]}]}), &format!("{posed}{}", r#"
        const way = v => transforms.from({ rotation: v });
        const at = (own, values) => items(posed({ items: [own], strength: [1], ...values }).items)[0];
        const wall = { position: [1, 2, 3], rotation: [0, 90, 0], scale: [2, 3, 4], color: [0, 0, 1, 0.5], opacity: 0.5 };
        const half = at(wall, { strength: [0.5], move: [2, 4, 0], rotation: [0, 0, 90], scale: [3, 1, 0], color: [1, 0, 0, 1], opacity: 0.5 });
        expect(near(half.position, [1, 4, 2]) && near(half.scale, [4, 3, 2]) && half.opacity === 0.375, half);
        expect(near(half.color, [2 / 3, 0, 1 / 3, 0.75]), half.color);
        for (const [own, turn] of [[[20, 30, 40], [50, -60, 70]], [[0, 90, 0], [0, 0, 45]], [[10, 20, 0], [0, 180, 30]], [[0, 0, 0], [5, 6, 7]]]) {
            const whole = way(at({ position: [0, 0, 0], rotation: own }, { rotation: turn }).rotation), both = transforms.join(way(own), way(turn));
            for (const axis of ["x", "y", "z"]) expect(near(whole[axis], both[axis]), own, turn);
        }
        const steps = items(posed({ items: [0, 0, 0, 0], strength: [0, 1, 1.5, -1], move: [10, 0, 0], scale: 0, opacity: 0 }).items);
        expect(near(steps.map(({ position: [x] }) => x), [0, 10, 15, -10]) && near(steps.map(({ scale: [x] }) => x), [1, 0, 0, 2]));
        expect(near(steps.map(({ opacity }) => opacity), [1, 0, 0, 1]));
        "#),
    )
    .await;
    probe_fed(
        "pose", json!({"items": [{"position": [100, 50], "drawing": area, "text": "A"}]}), &format!("{posed}{}", r#"
        const box = area([0, 0], [20, 0], [20, 10]), piece = { position: [100, 50], drawing: box, text: "A" };
        const { items: [turned], drawing } = posed({ items: [piece], strength: 1, move: [5, 6, 0], rotation: 90, scale: 2, color: [1, 1, 1, 1], opacity: 0.5 });
        expect(near(turned.position, [105, 56]) && turned.text === "A" && near(knots(turned.drawing.layers[0])[2], [-20, 40]) && near(knots(drawing.layers[0])[2], [85, 96]), turned);
        expect(near(turned.drawing.layers[0].fill, [1, 1, 1, 0.5]));
        "#),
    )
    .await;
    probe_fed(
        "pose",
        json!({"items": [area]}),
        &format!(
            "{posed}{}",
            r#"
        const box = area([0, 0], [20, 0], [20, 10]);
        const [large] = posed({ items: [box], scale: 3 }).items;
        expect(near(knots(large.layers[0]).flat(), [-20, -10, 40, -10, 40, 20]), large);
        "#
        ),
    )
    .await;
}

#[tokio::test]
async fn places_change_on_the_graphics_card_as_they_do_elsewhere() {
    if !graphics() {
        return;
    }
    probe(
        "falloff", r#"
        const count = 300, any = (i, k) => (i * [0.618034, 0.754878, 0.569840][k % 3] + k / 7) % 1, wide = { position: 3, rotation: 3, scale: 3, color: 4, opacity: 1 };
        const some = turn => Array.from({ length: count }, (_, i) => ({
            position: [0, 1, 2].map(k => 900 * any(i, k + turn) - 450), rotation: i % 4 ? [0, 1, 2].map(k => 800 * any(i, k + 3 + turn) - 400) : [0, 0, 180 * turn],
            scale: [0, 1, 2].map(k => 3 * any(i, k + 6 + turn) - (i % 5 ? 0 : 1.5)), color: (i + turn) % 3 ? [any(i, 9 + turn), any(i, 10), any(i, 11), any(i, 12 + turn)] : undefined, opacity: any(i, 13 + turn),
        }));
        const code = `@group(0) @binding(1) var<storage, read> given: array<f32>;
            @group(0) @binding(2) var<storage, read_write> made: array<f32>;
            @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) { made[id.x] = given[id.x]; }`;
        const lifted = data => computeColumns({ code, groups: Math.ceil(data.length / 64), tables: [Float32Array.from(data)], columns: { made: data.length } }).made;
        const onCard = places => settling.changed(places, { position: told(lifted(places.position), { loose: 1 }) });
        const given = [some(0), some(1)], [low, high] = given.map(settling.placesOf), [plain, bare, leaning] = [given[0].map(({ position, scale }) => ({ position, scale })), given[1].map(({ position }) => position), given[0].map(place => ({ ...place, rotation: place.rotation.map(n => n / 5) }))].map(settling.placesOf);
        const shares = Array.from({ length: count }, (_, i) => Math.fround(i % 6 ? 1.6 * any(i, 2) - 0.3 : i % 12 / 6)), names = ["At 0", "At 1", "Progress"], cases = [];
        const all = { position: [40, -70, 25], rotation: [30, -200, 75], scale: [1.6, 0.4, -2], color: [1, 0.2, 0, 1], opacity: 0.3 };
        for (const own of [low, plain]) for (const change of [...Object.entries(all).map(one => Object.fromEntries([one])), all, { ...all, color: [0.1, 0.2, 0.3, 0.5] }]) {
            const by = settling.placeOf({ position: [0, 0, 0], ...change });
            cases.push([posed(own, by, shares), posed(own, by, lifted(shares)), change]);
            for (const strength of [1, -0.4, shares]) cases.push([posed(own, by, strength), posed(onCard(own), by, strength), change, strength]);
        }
        const many = { ...settling.placeOf(all), colors: Array.from({ length: count }, (_, i) => [any(i, 1), any(i, 2), any(i, 3), any(i, 4)]) };
        cases.push([posed(low, many, 0.7), posed(onCard(low), many, 0.7), "colors"]);
        for (const [from, to] of [[low, high], [high, low], [low, bare], [low, [30, -600, 5]]]) cases.push([between(from, to, shares, names), between(from, to, lifted(shares), names), "between"]);
        for (const own of [leaning, bare]) for (const way of [{ rotation: [30, -20, 75] }, { scale: [1, -1, 1], rotation: [0, 0, 0] }, { scale: [2, 0.5, -1.5], rotation: [10, 40, 100] }, { scale: 3 }, { scale: [4, 0, 1], rotation: [0, 0, 0] }]) {
            const by = transforms.from({ position: [40, -70, 25], ...way });
            cases.push([carried(own, by), carried(onCard(own), by), way]);
        }
        for (const [here, there, ...about] of cases) {
            for (const [name, size] of Object.entries(wide)) {
                const [one, two] = [here, there].map(places => columnOf(places, name)), data = two.read?.() ?? two, turns = name === "rotation";
                expect((name !== "position" || two.read) && data.length === size * count, name, about);
                if (one !== two) for (let i = 0; i < count; i++) {
                    const [a, b] = [one, data].map(data => row(data, i, size)).map(value => turns ? [...spaces.axes(...value)] : value);
                    expect(near(a, b, turns || name === "position" ? 2e-3 : 1e-4), name, i, a, b, about);
                }
            }
            const [box, loose, snug] = [middlesOf(here), middlesOf(there), snugOf(there)], [a, b] = [here, there].map(tableOf);
            expect(box.every(([low, high], k) => loose[k][0] < low + 1e-3 && loose[k][1] > high - 1e-3 && near([low, high], snug[k], 2e-3)), about, box, loose, snug);
            expect(b.faint >= a.faint && b.least < a.least + 1e-6 && b.widest > a.widest - 1e-5, about, a.faint, b.faint, a.least, b.least, a.widest, b.widest);
            const [dots, solids] = [[here, there], [here, there].map(elements => spread({ original: solid(), elements }))].map(pair => pair.map(one => copies.reachOf([one], true)?.flat() ?? []));
            expect(near(...dots, 5e-3) && near(...solids, 5e-3), about, dots, solids);
        }
        for (const wide of [2, 3]) for (const shape of ["Line", "Circle"]) for (const mode of ["Fill", "Edge"]) for (const fadeWidth of [0, 130]) {
            const spots = given[0].map(({ position }) => position.slice(0, wide)), zone = { center: [20, -60, 35], reach: 170, soft: fadeWidth, normal: shape === "Line" ? directionOf(35, 20) : null, edge: mode === "Edge" };
            const here = spots.map(place => falloff.execute({ shape, mode, place, position: zone.center, reach: 170, fadeWidth, rotation: 35, tilt: 20 }).weight), there = weigh(zone, { data: lifted(spots.flat()), width: wide }).read();
            expect(near(here, there, 2e-6) && here.includes(1) === (mode === "Fill") && (!fadeWidth || here.some(n => n > 0 && n < 1)), wide, shape, mode, fadeWidth, here, there);
        }
        let [here, there] = [bare, bare];
        for (let turn = 0; turn < 12; turn++) {
            const by = settling.placeOf({ position: [turn % 2 ? 90 : -90, 0, 0], scale: turn % 2 ? 3 : 1 / 3 }), some = shares.map(n => min(1, max(0, n)));
            [here, there] = [posed(here, by, some), posed(there, by, lifted(some))];
        }
        const [[[from, to]], [[least, most]]] = [here, there].map(places => middlesOf(places)), [one, two] = [here, there].map(places => tableOf(places).widest);
        expect(least < from && most > to && most - least < to - from + 1000 && two > one - 1e-3 && two < 100 * one, from, to, least, most, one, two);
        "#,
    )
    .await;
}

#[tokio::test]
async fn places_go_the_short_way_from_one_end_to_the_other() {
    probe(
        "", r#"
        const names = ["At 0", "At 1", "Progress"], go = (low, high, share) => between(settling.placesOf(low), high.length === 3 && !high[0].position ? high : settling.placesOf(high), share, names);
        const low = [{ position: [0, 0], rotation: 170, color: [1, 0, 0, 1], opacity: 0.5 }, { position: [10, 0], scale: 3 }], high = [{ position: [100, 40], rotation: -170, color: [0, 1, 0, 1] }, { position: [30, 0], scale: 1 }];
        const same = (a, b) => near(a.flat(), b.flat());
        const seen = (share, to = high) => items(go(low, to, share)).map(({ position, rotation, scale, color, opacity }) => [...position, abs(rotation[2]), scale[0], ...color, opacity]);
        expect(near(seen(0).flat(), [0, 0, 0, 170, 1, 1, 0, 0, 1, 0.5, 10, 0, 0, 0, 3, 0, 0, 0, 0, 1]), seen(0));
        expect(near(seen(0.5)[0], [50, 20, 0, 180, 1, 0.5, 0.5, 0, 1, 0.5], 1e-5) && near(seen(0.5)[1], [20, 0, 0, 0, 2, 0, 0, 0, 0, 1]), seen(0.5));
        expect(near(seen(1)[0], [100, 40, 0, 170, 1, 0, 1, 0, 1, 0.5]) && same(seen([0, 1]), [seen(0)[0], seen(1)[1]]), seen([0, 1]));
        expect(near(seen(0.25, [40, 0, 8])[1], [17.5, 0, 2, 0, 3, 0, 0, 0, 0, 1]), seen(0.25, [40, 0, 8]));
        expect(same([...seatsOf(go(low, high, [0.5, null]))], [0]) && same([...seatsOf(go([null, low[1]], high, 1))], [1]));
        let trouble = "";
        try { go(low, [...high, ...high], 0.5); } catch (error) { trouble = error; }
        expect(trouble === "At 0 has 2 items, but At 1 has 4", trouble);
        "#,
    )
    .await;
}

#[tokio::test]
async fn places_go_through_a_transform_and_back_and_into_a_mirror() {
    probe(
        "", r#"
        const own = settling.placesOf([{ position: [10, 20, 30], rotation: [20, 30, 40], scale: [1, 2, 3], color: [1, 0, 0, 1], opacity: 0.5 }, { position: [-5, 0, 0], rotation: 90 }]);
        const by = transforms.from({ position: [100, -50, 7], rotation: [-70, 25, 130], scale: 2 }), solid = ({ position, rotation, scale }) => transforms.from({ position, rotation, scale });
        const there = carried(own, by), back = carried(there, transforms.inverse(by)), flat = way => Object.values(way).flat();
        for (const [i, place] of items(own).entries()) {
            expect(near(flat(solid(items(there)[i])), flat(transforms.join(by, solid(place)))), items(there)[i]);
            expect(near(flat(solid(items(back)[i])), flat(solid(place))) && near([...items(there)[i].color, items(there)[i].opacity], [...place.color, place.opacity]), items(back)[i]);
        }
        const mirror = transforms.from({ rotation: [0, 0, 0], scale: [1, -1, 1] }), [one, two] = items(carried(own, mirror));
        expect(near(flat(solid(one)), flat(transforms.join(mirror, solid(items(own)[0])))) && near(one.scale, [1, -2, 3]) && near(two.position, [-5, 0, 0]), one, two);
        const [plain] = items(carried(settling.placesOf([[3, 4, 5]]), mirror));
        expect(near([...plain.position, ...plain.rotation, ...plain.scale], [3, -4, 5, 0, 0, 0, 1, -1, 1]), plain);
        "#,
    )
    .await;
}

#[tokio::test]
async fn each_drawing_of_a_list_goes_to_its_own_place() {
    probe(
        "", r#"
        const sides = [2, 4, 6].map(side => area([0, 0], [side, 0], [side, side]));
        const dealt = (list, places, held = "Origin") => copies.dealt(copies.drawingsIn(list), places, held).copies.layers.map(layer => knots(layer)[2]);
        expect(near(dealt(sides, [[10, 0], { position: [20, 0], scale: 2 }, [30, 5]]).flat(), [12, 2, 28, 8, 36, 11]));
        expect(near(dealt([sides[0], null, { position: [70, 70], drawing: sides[2] }], [[10, 0], [20, 0], [30, 5]]).flat(), [12, 2, 36, 11]));
        const frames = [transforms.from({ position: [10, 0] }), null, transforms.from({ position: [30, 5], rotation: 90 })];
        for (const places of [[[10, 0], null, { position: [30, 5], rotation: 90 }], frames])
            expect(near(dealt(sides, places, "Middle").flat(), [11, 1, 27, 8]), dealt(sides, places, "Middle"));
        for (const places of [[[0, 0], [1, 0]], [[0, 0]]]) {
            let trouble = "";
            try { dealt(sides, places); } catch (error) { trouble = error; }
            expect(trouble === `Original has 3 items, but Places has ${places.length}`, trouble);
        }
        "#,
    )
    .await;
}

#[tokio::test]
async fn color_and_opacity_of_a_place_change_its_copy() {
    probe(
        "", r#"
        const fade = { gradient: "Linear", from: [0, 0], to: [10, 0], stops: [[0, 0, 0, 0, 1], [1, 1, 1, 1, 0.5]] };
        const stroke = { paint: fade, width: 2, offset: 1, dash: [3], cap: "Round", join: "Sharp" };
        const original = { layers: [{ path: g.polyline([[0, 0], [10, 0], [10, 10]], true), fill: [0.2, 0.4, 0.6, 0.5], stroke }] };
        const shown = (...places) => spread({ original, elements: places.map(place => ({ position: 0, ...place })) }).layers;
        expect(JSON.stringify(shown({})) === JSON.stringify(original.layers), shown({}));
        const [half] = shown({ color: [1, 0, 0, 0.5], opacity: 0.6 });
        expect(near(half.fill, [0.6, 0.2, 0.3, 0.3]), half.fill);
        expect(near(half.stroke.paint.stops.flat(), [0, 0.5, 0, 0, 0.6, 1, 1, 0.5, 0.5, 0.3]), half.stroke.paint);
        expect(near(shown({ color: [1, 0, 0, 1] })[0].fill, [1, 0, 0, 0.5]) && shown({}, { opacity: 0 }, { opacity: 0.5 }).length === 2);
        const [large] = shown({ scale: [2, 2, 1] });
        expect(near([large.stroke.width, large.stroke.offset, ...large.stroke.dash, ...large.stroke.paint.to], [4, 2, 6, 20, 0]), large.stroke);
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_drawing_turns_in_space_like_a_card() {
    probe(
        "", r#"
        const card = place => spread({ original: area([0, 0], [10, 0], [10, 4]), elements: [{ position: 0, ...place }] }).layers.map(layer => knots(layer).flat());
        expect(near(card({ rotation: [0, 60, 0] })[0], [0, 0, 5, 0, 5, 4]) && near(card({ rotation: [60, 0, 0] })[0], [0, 0, 10, 0, 10, 2]));
        expect(near(card({ rotation: [0, 180, 0] })[0], [0, 0, -10, 0, -10, 4]));
        expect(!card({ rotation: [0, 90, 0] }).length && !card({ rotation: [90, 0, 0] }).length && !card({ scale: [0, 1, 1] }).length);
        expect(near(card({ position: [0, 0, 70], scale: [1, 1, 9] })[0], [0, 0, 10, 0, 10, 4]));
        "#,
    )
    .await;
}

#[tokio::test]
async fn blocks_grow_from_the_ground_they_stand_on() {
    probe(
        "", r#"
        const amount = [0, 0.2, 0.4, 0.6, 0.8, 1], elements = make({ plane: "Floor", count: 3, rows: 2, spacing: 1.5, position: [1, 2, 3] });
        const original = solid({ divisions: 2 }), count = about(original).vertices, plain = columns(original);
        const blocks = spread({ original, elements: elements.map((place, i) => ({ ...place, scale: [1, 1 + 3 * amount[i], 1] })), held: "Base" }), { position, normal, uv, face, copy, color } = columns(blocks);
        expect(about(blocks).vertices === 6 * count && Object.keys(about(blocks).mesh).join() === "position,normal,uv,face,copy,color", blocks);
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
        for (let i = 0; i < about(blocks).vertices; i += 3) volume += dot(row(position, i), cross(row(position, i + 1), row(position, i + 2))) / 6;
        expect(near(volume, 6 + 3 * 3, 1e-5), volume);
        "#,
    )
    .await;
}

#[tokio::test]
async fn the_outside_of_a_copied_mesh_stays_outside() {
    probe(
        "", r#"
        const same = (a, b) => near(a, b, 1e-5);
        for (const shape of ["Box", "Sphere"]) for (const [scale, turn] of [
            [[1, 3, 0.5], [20, 30, 40]], [[-1, 1, 1], [0, 0, 0]], [[2, -1, -3], [50, 0, 0]], [[-1, -2, -3], [0, 70, 10]],
        ]) {
            const original = solid({ shape, divisions: 4 }), plain = columns(original);
            const values = { original, elements: [{ position: [4, 5, 6], rotation: turn, scale }], held: "Middle" };
            const transform = transforms.from(values.elements[0]), { position, normal, uv, face } = columns(spread(values));
            const inward = scale.reduce((sign, n) => sign * n, 1) < 0;
            for (let i = 0; i < about(original).vertices; i += 3) {
                const [a, b, c] = [0, 1, 2].map(k => row(position, i + k)), out = cross(minus(b, a), minus(c, a)), center = minus(a, [4, 5, 6]);
                expect(dot(out, center) > 0, shape, scale, i);
                for (let k = 0; k < 3; k++) {
                    const from = i + (inward ? [0, 2, 1][k] : k), p = row(plain.position, from), n = row(normal, i + k);
                    expect(same(row(position, i + k), spaces.point(transform, p)), shape, scale, i, k);
                    expect(same(row(uv, i + k, 2), row(plain.uv, from, 2)) && face[i + k] === plain.face[from]);
                    expect(near(hypot(...n), 1, 1e-6) && dot(n, minus(row(position, i + k), [4, 5, 6])) > 0, shape, scale, n);
                    const own = row(plain.normal, from), one = cross(own, abs(own[0]) < 0.6 ? [1, 0, 0] : [0, 1, 0]);
                    for (const along of [one, cross(own, one)]) expect(abs(dot(n, spaces.direction(transform, along))) < 1e-5, shape, scale, n);
                }
            }
        }
        const { position, normal } = columns(spread({ original: solid(), elements: [{ position: 0, scale: [1, 0, 1], rotation: [0, 0, 90] }] }));
        for (let i = 0; i < 36; i++) expect(near(position[3 * i], 0, 1e-6) && near(hypot(...row(normal, i)), 1, 1e-6), i, row(normal, i));

        const ring = make({ layout: "Ring", plane: "Floor", count: 7, radius: 5, rotation: 20 }), original = solid(), { face } = columns(original);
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
        "", r#"
        const { vector, number } = types, corners = [0, 0, 0, 1, 0, 0, 0, 1, 0];
        const colored = color => fromRecord(types.mesh({ position: vector(3), color: vector(4), copy: number(), heat: number() }), { position: corners, color, copy: [9, 9, 9], heat: [0.5, 1, 2] });
        const elements = [0, 0.5, 1].map(share => ({ position: 0, color: [1, 0, 0, share / 2], opacity: 1 - share / 2 })), tinted = values => columns(spread({ elements, ...values }));
        const white = tinted({ original: solid() }).color;
        expect(near([0, 36, 72].flatMap(i => row(white, i, 4)), [1, 1, 1, 1, 1, 0.75, 0.75, 0.75, 1, 0.5, 0.5, 0.5]), [0, 36, 72].map(i => row(white, i, 4)));
        const own = tinted({ original: colored([0, 0, 1, 0.5, 0, 1, 0, 1, 0, 0, 0, 0]) });
        expect(near(own.color, [
            0, 0, 1, 0.5, 0, 1, 0, 1, 0, 0, 0, 0,
            0.25, 0, 0.75, 0.375, 0.25, 0.75, 0, 0.75, 0.25, 0, 0, 0,
            0.5, 0, 0.5, 0.25, 0.5, 0.5, 0, 0.5, 0.5, 0, 0, 0,
        ]), own.color);
        const opaque = tinted({ original: colored([0, 0, 1, 1, 0, 1, 0, 1, 0, 0, 0, 1]) });
        expect(near(row(opaque.color, 0, 4), [0, 0, 1, 1]) && near(row(opaque.color, 6, 4), [0.5, 0, 0.5, 0.5]));
        expect(near(own.heat, [0.5, 1, 2, 0.5, 1, 2, 0.5, 1, 2]) && near(own.copy, [0, 0, 0, 1, 1, 1, 2, 2, 2]));

        const none = spread({ original: solid(), elements: [] });
        expect(about(none).vertices === 0 && Object.keys(about(none).mesh).length === 6);
        const triangles = n => fromRecord(types.mesh({ position: vector(3) }), { position: new Float32Array(9 * n) });
        const many = spread({ original: triangles(200_000), elements: Array(10_000).fill(0) });
        const refuses = (make, told) => {
            let trouble = "";
            try { make(); } catch (error) { trouble = error; }
            expect(trouble.includes(told), told, trouble);
        };
        expect(about(many).vertices === 6e9);
        refuses(() => many.copy, "2,000,000,000");
        for (const [original, elements, told] of [
            [solid(), Array(1_000_001).fill(0), "At most 1,000,000 copies"], [area(), Array(10_001).fill(0), "At most 10,000 copies of a drawing"],
            [solid(), [{ position: 0, scale: 1e31 }], "The numbers are too large"],
        ]) refuses(() => spread({ original, elements }), told);
        "#,
    )
    .await;
}

#[tokio::test]
async fn empty_places_are_passed_over_and_the_others_keep_their_number() {
    probe(
        "", r#"
        const places = [[0, 0, 0], null, [10, 0, 0]], position = places.flatMap(place => place ?? [NaN, NaN, NaN]);
        for (const elements of [places, fromRecord(types.points({ position: types.vector(3) }), { length: 3, position })])
            expect(near(withoutGaps(elements).position, [0, 0, 0, 10, 0, 0]) && near(seatsOf(elements), [0, 2]));
        "#,
    )
    .await;
}

#[tokio::test]
async fn copies_of_copies_are_like_copies_of_one_mesh() {
    probe(
        "", r#"
        const some = (n, shift) => Array.from({ length: n }, (_, i) => ({
            position: [i * 2 + shift, i % 3, shift], rotation: [20 * i, 31 * shift, 7], scale: [1, i % 2 ? -1.5 : 0.5, 2], color: [i / n, 0.5, 1, i / n], opacity: 1 - i / 9,
        }));
        const [few, more] = [some(3, 1), some(5, -2)], colored = fromRecord(types.mesh({ position: types.vector(3), normal: types.vector(3), color: types.vector(4) }), { position: [0, 0, 0, 1, 0, 0, 0, 1, 0], normal: [0, 0, 1, 0, 1, 0, 1, 0, 0], color: [1, 0, 0, 1, 0, 1, 0, 1, 0, 0, 1, 1] });
        for (const held of ["Origin", "Middle", "Base"]) for (const original of [solid(), colored]) {
            const inner = spread({ original, elements: few, held }), plain = columns(inner), one = fromRecord(types.mesh(about(inner).mesh), plain);
            const [both, single] = [inner, one].map(original => columns(spread({ original, elements: more, held })));
            for (const key in single) expect(near(both[key], single[key], 1e-4), held, key);
        }
        const kinds = { position: types.vector(3), rotation: types.vector(3), scale: types.vector(3), color: types.vector(4), opacity: types.number() };
        const table = fromRecord(types.points(kinds), { length: more.length, ...Object.fromEntries(Object.keys(kinds).map(key => [key, more.flatMap(place => place[key])])) });
        const [listed, tabled] = [more, table].map(elements => columns(spread({ original: solid(), elements, held: "Base" })));
        for (const key in listed) expect(near(listed[key], tabled[key], 0), key);
        "#,
    )
    .await;
}

#[tokio::test]
async fn places_on_the_card_get_their_copies_there_without_being_read() {
    if !graphics() {
        return;
    }
    probe(
        "", r#"
        const code = `@group(0) @binding(1) var<storage, read> given: array<f32>;
            @group(0) @binding(2) var<storage, read_write> position: array<f32>;
            @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) { position[id.x] = given[id.x]; }`;
        const kinds = { position: types.vector(3), rotation: types.vector(3), scale: types.vector(3), color: types.vector(4), opacity: types.number() };
        const places = (count, onCard) => {
            const some = Array.from({ length: count }, (_, i) => ({
                position: [i, 1 - i, 3 * i], rotation: [400 * i, 31, -90], scale: [1, i % 2 ? -1.5 : 0.5, 2], color: [i / 5, 0.5, 1, (i + 1) / 5], opacity: 1 - i / 9,
            }));
            const given = Object.fromEntries(Object.keys(kinds).map(key => [key, some.flatMap(place => place[key])]));
            const { position } = computeColumns({ code, groups: 1, tables: [Float32Array.from(given.position)], columns: { position: 3 * count } });
            return fromRecord(types.points(kinds), { length: count, ...given, ...onCard && { position } });
        };
        const placement = transforms.from({ position: [1, 2, 3], rotation: [0, 40, 0], scale: [2, 1, 1] });
        for (const [one, two] of [[true, null], [true, false], [false, true], [true, true]]) for (const held of ["Origin", "Base"]) {
            const [there, here] = [true, false].map(onCard => {
                const inner = two === null ? solid() : spread({ original: solid(), elements: places(3, two && onCard) });
                return copies.geometryOf(spread({ original: { geometry: inner, placement }, elements: places(5, one && onCard), held: two === null ? held : "Origin" }));
            });
            const [{ laid, places: [first] }, known] = [there, here].map(copies.recipeOf), wide = copies.boxOf(there);
            expect(near(laid.rows, known.laid.rows, 1e-4), one, two, held);
            expect(copies.boxOf(here).every(([low, high], k) => wide[k][0] <= low + 1e-4 && wide[k][1] >= high - 1e-4), one, two, held, wide);
            expect(laid.onCard && !columnOf(first, "position").samples, one, two, held);
        }
        "#,
    )
    .await;
}

#[tokio::test]
async fn objects_are_copied_and_moved_as_one_thing() {
    probe(
        "", r#"
        const placement = transforms.from({ position: [0, 2, 1], rotation: [0, 0, 30], scale: [1, 3, 1] }), material = { tint: [1, 0, 0, 1] };
        const parts = [{ name: "post", geometry: solid(), placement, material }, { name: "foot", geometry: solid({ width: 2 }) }];
        const moved = columns(spread({ original: parts[0].geometry, elements: [placement] })).position, foot = columns(parts[1].geometry).position;
        const both = fromRecord(types.mesh({ position: types.vector(3) }), { position: [...moved, ...foot] }), size = 3 * 36;
        const place = { position: [5, 1, 0], rotation: [10, 20, 30], scale: [2, 1, 1] };
        for (const elements of [[place, { position: [-3, 0, 2] }], [transforms.from(place)]]) for (const held of ["Origin", "Middle", "Base"]) {
            const copies = spread({ original: parts, elements, held }), whole = columns(spread({ original: both, elements, held })).position;
            copies.forEach(({ geometry }, i) => {
                const { position } = columns(geometry);
                for (let k = 0; k < elements.length; k++)
                    expect(near(row(position, k, size), row(whole, 2 * k + i, size), 1e-5), held, i, k);
            });
            expect(copies[0].name === "post" && copies[0].material === material && near(spaces.matrix(copies[0].placement), spaces.matrix(spaces.identity(3))), copies[0]);
        }
        "#,
    )
    .await;
}

#[tokio::test]
async fn copied_dots_and_lines_keep_their_size_and_mix_their_color() {
    if !graphics() {
        return;
    }
    probe(
        "", r#"
        const { number, vector } = types, type = { position: vector(3), scale: vector(3), color: vector(4), opacity: number() };
        const geometry = fromRecord(types.points(type), { length: 2, position: [1, 0, 0, 0, 2, 0], scale: [4, 1, 1, 1, 1, 1], color: [1, 0, 0, 1, 0, 0, 0, 0], opacity: [0.5, 1] });
        const elements = [{ position: [10, 0, 0], rotation: [0, 0, 90], scale: 2, color: [0, 0, 1, 0.5] }, { position: [0, 0, 5], opacity: 0.5 }];
        const copies = spread({ original: { geometry }, elements }).geometry, read = name => [...copies[name]];
        expect(near(read("position"), [10, 2, 0, 6, 0, 0, 1, 0, 5, 0, 2, 5], 1e-5), read("position"));
        expect(near(read("scale"), [4, 2, 2, 1], 1e-5), read("scale"));
        expect(near(read("color"), [0.5, 0, 0.5, 1, 0.5, 0.5, 1, 1, 1, 0, 0, 1, 1, 1, 1, 1], 1e-5), read("color"));
        expect(near(read("opacity"), [0.5, 1, 0.25, 0.5], 1e-5), read("opacity"));
        const links = fromRecord(types.points({ from: number(), to: number() }), { length: 3, from: [0, 1, 0], to: [1, 1, 7] });
        const lines = spread({ original: { points: geometry, links, width: 3 }, elements }), ends = name => [...lines.links[name]];
        expect(lines.width === 3 && near(lines.points.scale, read("scale")), lines.width);
        expect(near(ends("from"), [0, 1, -1, 2, 3, -1]) && near(ends("to"), [1, 1, -1, 3, 3, -1]), ends("from"), ends("to"));
        const original = settling.placesOf([{ position: [0, 0, 0], rotation: [0, 0, 45], splat: [2, 1, 3] }]);
        const places = [{ position: [0, 0, 0] }, { position: [1, 0, 0], scale: [-2, 1, 0.5] }];
        const [copy] = items(settling.rowsAt(spread({ original, elements: places }), [1]));
        expect(copy.splat && copy.rotation, copy);
        const width = v => hypot(...copy.splat.map((r, i) => r * copy.scale * dot(v, turned(copy.rotation, [0, 1, 2].map(k => +(k === i))))));
        expect(near([width([1, 0, 0]), width([0, 1, 0]), width([0, 0, 1]), width([1, 1, 0])],
                    [Math.sqrt(10), Math.sqrt(2.5), 1.5, Math.sqrt(6.5)], 1e-4), copy);
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_wave_builds_only_the_meshes_that_someone_reads() {
    probe(
        "", r#"
        let read = 0;
        const { vector } = types, corners = [0, 0, 0, 1, 0, 0, 0, 1, 0];
        const original = globalThis[Symbol.for('gemma.media')].lateMesh({ position: vector(3) }, () => { read++; return { position: corners }; }, 3);
        const elements = make({ count: 100, rows: 100 }), wave = tick => elements.map(place => ({ ...place, scale: [1, 1 + 3 * place.index * tick / 50, 1] }));
        const ticks = Array.from({ length: 10 }, (_, tick) => spread({ original, elements: wave(tick), held: "Middle" }));
        expect(read === 0 && ticks.every(copies => about(copies).vertices === 30_000), read);
        const height = copies => max(...columns(copies).position.filter((_, i) => i % 3 === 1)), top = elements[0].position[1];
        expect(near(height(ticks[0]), top + 0.5, 1e-3) && read === 1, height(ticks[0]), top);
        const { position } = columns(ticks[9]), last = elements.at(-1).position;
        expect(near(row(position, 29_999), [last[0] - 0.5, last[1] + 0.5 * (1 + 3 * 9 / 50), 0], 1e-3) && read === 1, row(position, 29_999), last);
        "#,
    )
    .await;
}

#[tokio::test]
async fn a_missing_value_leaves_no_copies() {
    let mut engine = library("instance").await;
    let drawing = json!({"layers":[{"path":{"contours":[{"closed":true,"knots":[[0, 0, 0, 0, 0, 0], [1, 1, 0, 0, 0, 0]]}]},"fill":[1, 1, 1, 1]}]});
    let all = json!({"original":drawing,"places":[[1, 2], [3, 4]]});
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

    let config = json!({"held":"Top"});
    assert_ne!(refused(&mut engine, "instance", &config), "", "{config}");
}

#[tokio::test]
async fn a_place_takes_the_color_of_the_picture_under_it() {
    if !graphics() {
        return;
    }
    let source = r#"
        import { fromRecord } from "@gemma/graphics/pass.ts";
        const quarters = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 51], [255, 255, 255, 255]], side = 40;
        const data = Uint8Array.from({ length: 4 * side * side }, (_, i) => {
            const x = (i >> 2) % side, y = Math.floor((i >> 2) / side);
            return quarters[2 * Math.floor(2 * y / side) + Math.floor(2 * x / side)][i % 4];
        });
        const spot = struct({ position: vector(2), id: number(), scale: number(), opacity: optional(number()) }, "place");
        export default {
            outputs: { image: texture(), places: array(spot) },
            execute: () => ({
                image: fromRecord(texture(), { width: side, height: side, data }),
                places: [[-10, 10], [10, 10], null, [-10, -10], [10, -10], [21, 0]].map((position, i) => position && { position, id: 7 * i, scale: 2, ...(i === 1 && { opacity: 0.5 }) }),
            }),
        };"#;
    let taker = "export default { inputs: { value: any() }, outputs: { value: any() }, execute: ({ value }) => ({ value }) };";
    let mut engine = library("color-from-picture").await;
    for (kind, source) in [("source", source), ("taker", taker)] {
        engine.register(kind, source.to_owned()).await.unwrap();
    }
    let scene = |ports: &[&str]| {
        let mut nodes = json!({
            "source":{"kind":"source"},
            "sample":{"kind":"color-from-picture","inputs":{"image":"source.image","places":"source.places"}},
        });
        for port in ports {
            nodes[port] = json!({"kind":"taker","inputs":{"value":format!("sample.{port}")}});
        }
        graph(nodes)
    };
    let mut live = engine.live(&scene(&["places"])).unwrap();
    let ids = ["sample", "places", "colors", "brightness"].map(String::from);
    live.refresh(&ids[..2]).unwrap();
    assert_eq!(live.errors().len(), 0, "{:?}", live.errors());
    let results = live.results();
    assert_eq!(results["sample"]["colors"], Value::Null);
    let places = results["places"]["value"].clone();
    assert_eq!(each(&places, "id"), json!([0, 7, null, 21, 28, 35]));
    assert_eq!(places[2], Value::Null);

    live.update(&scene(&["places", "colors", "brightness"]))
        .unwrap();
    live.refresh(&ids).unwrap();
    let results = live.results();
    let colors = json!([
        [1, 0, 0, 1],
        [0, 1, 0, 1],
        null,
        [0, 0, 1, 0.2],
        [1, 1, 1, 1],
        [0, 0, 0, 0]
    ]);
    let gray = |r: f64, g: f64, b: f64| {
        let light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        1.055 * light.powf(1. / 2.4) - 0.055
    };
    let brightness = json!([
        gray(1., 0., 0.),
        gray(0., 1., 0.),
        null,
        0.2 * gray(0., 0., 1.),
        1,
        0
    ]);
    close(&results["colors"]["value"], &colors, 1e-3);
    close(&results["brightness"]["value"], &brightness, 1e-3);
    let places = &results["places"]["value"];
    let mut tints = colors;
    tints[3][3] = json!(1);
    close(&each(places, "color"), &tints, 1e-3);
    let opacity = json!([1, 0.5, null, 0.2, 1, 0]);
    close(&each(places, "opacity"), &opacity, 1e-3);
}

#[tokio::test]
async fn a_picture_shines_on_the_colors_that_places_have() {
    if !graphics() {
        return;
    }
    let source = r#"
        import { fromRecord } from "@gemma/graphics/pass.ts";
        const spot = struct({ position: vector(2), color: optional(vector(4)), opacity: optional(number()) }, "place");
        const colors = [[0.5, 0.5, 0.5, 1], [1, 0, 0, 1], undefined, [1, 0, 0, 0.5], [0, 0, 0, 0]];
        export default {
            outputs: { image: texture(), places: array(spot) },
            execute: () => ({
                image: fromRecord(texture(), { width: 8, height: 8, data: Uint8Array.from({ length: 256 }, (_, i) => [255, 255, 0, 255][i % 4]) }),
                places: colors.map((color, i) => ({ position: [i - 2, 0], opacity: 0.5, ...color && { color } })),
            }),
        };"#;
    let taker = "export default { inputs: { value: any() }, outputs: { value: any() }, execute: ({ value }) => ({ value }) };";
    let mut engine = library("color-from-picture").await;
    for (kind, source) in [("source", source), ("taker", taker)] {
        engine.register(kind, source.to_owned()).await.unwrap();
    }
    let mut live = engine
        .live(&graph(json!({
            "source":{"kind":"source"},
            "sample":{"kind":"color-from-picture","inputs":{"image":"source.image","places":"source.places"}},
            "places":{"kind":"taker","inputs":{"value":"sample.places"}},
            "colors":{"kind":"taker","inputs":{"value":"sample.colors"}},
        })))
        .unwrap();
    live.refresh(&["sample", "places", "colors"].map(String::from))
        .unwrap();
    assert_eq!(live.errors().len(), 0, "{:?}", live.errors());
    let results = live.results();
    let places = &results["places"]["value"];
    let yellow = [1, 1, 0, 1];
    let shone = json!([
        [0.5, 0.5, 0, 1],
        [1, 0, 0, 1],
        yellow,
        [1, 0.5, 0, 1],
        yellow
    ]);
    close(&each(places, "color"), &shone, 1e-3);
    close(
        &each(places, "opacity"),
        &json!([0.5, 0.5, 0.5, 0.5, 0.5]),
        1e-3,
    );
    close(
        &results["colors"]["value"],
        &json!([yellow, yellow, yellow, yellow, yellow]),
        1e-3,
    );
}

#[tokio::test]
async fn equal_instances_do_not_share_their_faults() {
    let source = format!(
        r#"import {{ mesh, union, vector, setting, boolean }} from "@gemma/core";
        import {{ drawing, polyline }} from "{ROOT}/libraries/graphics/index.ts";
        import {{ spots }} from "{ROOT}/libraries/scene/places.ts";
        const path = polyline([[0, 0], [1, 0], [0, 1]], true), corners = {{ position: vector(3) }};
        const triangle = {{ position: [0, 0, 0, 1, 0, 0, 0, 1, 0] }};
        const heavy = {{ layers: Array.from({{ length: 500 }}, () => ({{ path, fill: [0, 0, 0, 1] }})) }};
        const [few, many] = [3, 10_000].map(length => Array.from({{ length }}, (_, i) => ({{ position: [5 * i, 0, 0] }})));
        export default {{
            settings: {{ slow: setting(boolean(), false) }}, outputs: {{ original: union(drawing(), mesh(corners)), places: spots }},
            execute: ({{ slow }}) => ({{ original: slow ? heavy : triangle, places: slow ? many : few }}),
        }};"#
    );
    for busy in ["a", "b"] {
        let limit = Duration::from_millis(150);
        let mut engine = Engine::for_editor(include_str!("../src/prelude.ts"), limit).unwrap();
        for (kind, source) in [
            ("source", source.clone()),
            ("instance", library_node("instance")),
        ] {
            engine.register(kind, source).await.unwrap();
        }
        let scene = |slow: bool| {
            let nodes = json!({
                "of-a":{"kind":"source","settings":{"slow":slow && busy == "a"}},
                "of-b":{"kind":"source","settings":{"slow":slow && busy == "b"}},
                "a":{"kind":"instance","inputs":{"original":"of-a.original","places":"of-a.places"}},
                "b":{"kind":"instance","inputs":{"original":"of-b.original","places":"of-b.places"}}
            });
            graph(nodes)
        };
        let ids = ["a", "b"].map(String::from);
        let mut live = engine.live(&scene(false)).unwrap();
        until(|| {
            live.update(&scene(false)).unwrap();
            live.refresh(&ids).unwrap();
            live.update(&scene(true)).unwrap();
            live.refresh(&ids).unwrap();
            let sources = |id: &String| id.starts_with("of-");
            match live.errors().keys().any(sources) {
                true => Err(live.errors().clone()),
                false => Ok(()),
            }
        });
        assert!(
            live.errors()
                .get(busy)
                .is_some_and(|e| e.contains("took longer")),
            "{:?}",
            live.errors()
        );
        let other = if busy == "a" { "b" } else { "a" };
        assert_eq!(spans(&mut live, other, 0).len(), 3, "beside {busy}");
    }
}

#[tokio::test]
async fn bodies_fall_exactly_and_go_on_when_another_one_leaves() {
    let mut engine = library("rigid-bodies").await;
    let balls = r#"import { vector, setting, array, any, points } from "@gemma/core";
        export default { settings: { at: setting(array(any()), []) }, outputs: { balls: points({ position: vector(3), scale: vector(3) }) },
        execute: ({ at }) => ({ balls: at.map(x => x === null ? null : { position: [x, 0, 0], scale: [8, 8, 8] }) }) }"#;
    engine.register("balls", balls).await.unwrap();
    let scene = |at: Value| {
        let nodes = json!({
            "balls":{"kind":"balls","settings":{"at":at}},
            "rigid":{"kind":"rigid-bodies","inputs":{"object0":"balls.balls"}}
        });
        graph(nodes)
    };
    let run = |live: &mut LiveGraph, ticks: usize| -> Vec<Value> {
        let step = |_| {
            live.step().unwrap();
            live.refresh(&["rigid".into()]).unwrap();
            live.results()["rigid"]["places"].clone()
        };
        (0..ticks).map(step).collect()
    };
    let height = |places: &Value, i: usize| places[i]["position"][1].as_f64().unwrap();
    let mut live = engine.live(&scene(json!([-100, 0, 100]))).unwrap();
    let falling = run(&mut live, 30);
    for (tick, places) in (0..).zip(&falling) {
        let parts = f64::from(4 * (2 * tick + 1));
        let fallen = 980. / 480f64.powi(2) * parts * (parts + 1.) / 2.;
        assert!(
            (0..3).all(|i| (height(places, i) + fallen).abs() < 1e-2),
            "{tick} {places}"
        );
    }
    live.update(&scene(json!([-100, null, 100]))).unwrap();
    let fewer = run(&mut live, 150);
    assert_eq!(each(&fewer[0], "id"), json!([0, null, 2]));
    assert!(height(&fewer[0], 2) < height(&falling[29], 2));
    let last = &fewer[149];
    assert!(
        [0, 2].iter().all(|&i| (height(last, i) + 180.).abs() < 0.5),
        "{last}"
    );

    live.update(&scene(json!([-100, 0, 100]))).unwrap();
    live.reset().unwrap();
    assert_eq!(run(&mut live, 30), falling);
}

#[tokio::test]
async fn bodies_with_the_same_ids_at_two_inputs_keep_apart() {
    let mut engine = library("rigid-bodies").await;
    let balls = r#"import { number, vector, setting, array, any, points } from "@gemma/core";
        export default { settings: { ids: setting(array(any()), []), x: setting(number(), 0) }, outputs: { balls: points({ position: vector(3), scale: vector(3), id: number() }) },
        execute: ({ ids, x }) => ({ balls: ids.map(id => ({ position: [x, 0, 90 * id], scale: [8, 8, 8], id })) }) }"#;
    engine.register("balls", balls).await.unwrap();
    let scene = |ids: Value| {
        let own = if ids.is_null() {
            json!([])
        } else {
            ids.clone()
        };
        let inputs = if ids.is_null() {
            json!({"object1":"b.balls"})
        } else {
            json!({"object0":"a.balls","object1":"b.balls"})
        };
        graph(json!({
            "a":{"kind":"balls","settings":{"ids":own}},
            "b":{"kind":"balls","settings":{"ids":[0,1],"x":90}},
            "rigid":{"kind":"rigid-bodies","inputs":inputs}
        }))
    };
    let mut live = engine.live(&scene(json!([0, 1]))).unwrap();
    for (ids, kept) in [
        (json!([0, 1]), json!([0, 1, 2, 3])),
        (json!([1]), json!([1, 2, 3])),
        (json!([]), json!([2, 3])),
        (json!(null), json!([2, 3])),
    ] {
        live.update(&scene(ids)).unwrap();
        live.step().unwrap();
        live.refresh(&["rigid".into()]).unwrap();
        assert_eq!(each(&live.results()["rigid"]["places"], "id"), kept);
    }
}

#[tokio::test]
async fn bodies_wait_for_an_obstacle_but_not_for_each_other_and_may_have_names() {
    let mut engine = library("rigid-bodies").await;
    let ball = json!([{"position":[0, 0, 0],"scale":[8, 8, 8]}]);
    let mut places = |inputs: Value| {
        let out = engine.execute("rigid-bodies", &Values::new(), &values(inputs));
        out.unwrap()["places"].clone()
    };
    let both = json!({"object0":ball,"object1":ball,"obstacle0":ball});
    assert_eq!(each(&places(both), "id"), json!([0, 1]));
    let gap = json!({"object0":null,"object1":ball});
    assert_eq!(each(&places(gap), "id"), json!([null, 0]));
    assert!(places(json!({"object0":ball,"obstacle0":null})).is_null());
    let part = json!({"object0":[{"name":"Ball","geometry":ball}]});
    assert_eq!(each(&places(part), "id"), json!([0]));
}

#[tokio::test]
async fn stitched_rings_share_normals_but_split_the_texture_at_the_seam() {
    let count = if graphics() { 102_400 } else { 8 };
    probe(
        "mesh",
        &r#"
        const patch = mesh.execute({ shape: "Stitch", points: [[0,0],[1,0],[0,1],[1,1],null], columns: 2, closed: false }).mesh;
        expect(about(patch).vertices === 6 && near(row(patch.normal, 0), [0,0,1]));
        const ring = [[1,0], [0,1], [-1,0], [0,-1]];
        const torus = [...ring, ring[0]].flatMap(([r,z]) => ring.map(([x,y]) => [x*(2+r),y*(2+r),z]));
        expect(isClosed(mesh.execute({ shape: "Stitch", points: torus, columns: 4, closed: true }).mesh));
        for (const d of [1e10, 1e-13]) {
            const points = Array.from({ length: 10000 }, (_, i) => [0, i % 100 * d, Math.floor(i / 100) * d]);
            const plane = mesh.execute({ shape: "Stitch", points, columns: 100, closed: false }).mesh;
            expect(near(row(plane.normal, 0), [1,0,0], 1e-6));
        }
        for (const count of new Set([8, COUNT])) {
            const places = Array.from({ length: count }, (_, i) => [...ring[i % 4], Math.floor(i / 4)]);
            let points = places;
            if (count > 8) {
                const code = `@group(0) @binding(1) var<storage, read> given: array<f32>;
                    @group(0) @binding(2) var<storage, read_write> position: array<f32>;
                    @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) { position[id.x] = given[id.x]; }`;
                const { position } = computeColumns({ code, groups: 3 * count / 64, tables: [Float32Array.from(places.flat())], columns: { position: 3 * count } });
                points = fromRecord(types.points({ position: types.vector(3) }), { length: count, position });
            }
            for (const closed of [false, true]) {
                const strip = mesh.execute({ shape: "Stitch", points, columns: 4, closed }).mesh;
                const corners = (count / 4 - 1) * (closed ? 24 : 18);
                expect(about(strip).vertices === corners && !isClosed(strip));
                const { position, normal, uv, face } = columns(strip);
                if (count > 8) expect(!columnOf(points, "position").samples);
                for (const i of [0, 1, 2, corners - 3, corners - 2, corners - 1]) {
                    const [x,y,z] = row(position, i);
                    expect(face[i] === 0);
                    expect(near(uv[2 * i + 1], z / (count / 4 - 1), 1e-6));
                    if (closed) expect(near(row(normal, i), [x, y, 0], 1e-5));
                }
                expect(near(row(uv, corners - 2, 2), [1, 1]));
                expect(near(row(position, corners - 2), places[closed ? count - 4 : count - 1]));
            }
        }
        "#.replace("COUNT", &count.to_string()),
    )
    .await;
}
