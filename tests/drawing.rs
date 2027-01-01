use crate::common::{close, graph, library_node, wire, wired};
use crate::fixture::Fixture;
use crate::hand::{Hand, controls};
use gemma::{Engine, Graph, LiveGraph, MediaBuffer, Values};
use serde_json::{Value, json};
use std::{f64::consts::PI, fs, time::Duration};

async fn library(code: &str) -> Value {
    let mut engine = Engine::new().unwrap();
    let folder = concat!(env!("GEMMA_TEST_ROOT"), "/libraries/graphics");
    let source = format!(
        r#"
        import * as index from "{folder}/index.ts";
        import {{ clip }} from "{folder}/board.ts";
        import {{ star }} from "{folder}/outlines.ts";
        import {{ data, mapped }} from "{folder}/drawing.ts";
        import * as knots from "{folder}/knots.ts";
        import {{ pixels }} from "{folder}/picture.ts";
        import {{ match, between }} from "{folder}/morphing.ts";
        import {{ artwork, prepare, morph }} from "{folder}/morph-paint.ts";
        import {{ colorAt }} from "{folder}/stops.ts";
        import {{ rings }} from "{folder}/stroke.ts";
        const d = {{ ...knots, ...index, colorAt, data, pixels, rings }};
        const {{ abs, hypot, max, min, round }} = Math;
        const area = path => d.flatten(path, 1e-4).reduce((sum, {{ points }}) =>
            sum + points.reduce((part, [x, y], i) => {{
                const [px, py] = points.at(i - 1);
                return part + (px * y - x * py) / 2;
            }}, 0), 0);
        const single = contour => ({{ contours: [contour] }});
        const black = [0, 0, 0, 1], plain = {{ paint: black, width: 1, cap: "Flat", join: "Sharp", dash: [], offset: 0 }};
        const stroked = (path, stroke) => ({{ layers: [{{ path, stroke: {{ ...plain, ...stroke }} }}] }});
        const filled = (path, fill = black) => ({{ layers: [{{ path, fill }}] }});
        const pixel = (bytes, width, x, y) => Array.from(bytes.slice(4 * (y * width + x), 4 * (y * width + x) + 4));
        const covered = (drawing, options) => d.pixels([drawing], options).reduce((sum, n, i) => i % 4 === 3 ? sum + n / 255 : sum, 0);
        export default class {{
            static test = 'out result:unknown';
            execute() {{ return {{ result: (() => {{ {code} }})() }}; }}
        }};"#
    );
    engine.fixture("probe", source).unwrap();
    let none = Values::new();
    engine.execute("probe", &none, &none).unwrap()["result"].clone()
}

#[tokio::test]
async fn a_path_is_plain_data_with_handles_measured_from_the_knots() {
    let result = library(
        r#"
        const arch = { closed: false, knots: [d.knot([0, 0], [9, 9], [0, 100]), d.knot([100, 0], [0, 100], [7, 7])] };
        const drop = { closed: true, knots: [d.knot([0, 0], [0, 40], [60, 0]), d.knot([80, 80])] };
        const path = { contours: [arch, drop, d.corners([]), d.corners([[5, 5]]), d.corners([[1, 2], [3, 4], [5, 0]], true)] };
        const [left, right] = d.split(d.segments(arch)[0], 0.3), at = t => d.pointAt(d.segments(arch)[0], t);
        return {
            sides: path.contours.map(contour => d.segments(contour).length),
            first: d.segments(arch)[0],
            back: d.contourOf(d.segments(drop), true),
            open: d.contourOf(d.segments(arch)).knots,
            box: d.bounds(single(arch)),
            nothing: [d.bounds({ contours: [] }), d.bounds(d.polyline([])), d.bounds(d.polyline([[5, 5]]))],
            halves: [d.pointAt(left, 0.5), d.pointAt(right, 0.5)],
            curve: [at(0.15), at(0.65)],
            straight: d.pointAt(d.segments(d.corners([[0, 0], [90, 30]]))[0], 1 / 3),
            turned: d.transformed(single(arch), { x: [0, 1], y: [-1, 0], origin: [10, 20] }).contours[0].knots[1],
        };"#,
    )
    .await;
    assert_eq!(result["sides"], json!([1, 2, 0, 0, 3]));
    assert_eq!(result["first"], json!([0, 0, 0, 100, 100, 100, 100, 0]));
    assert_eq!(
        result["back"],
        json!({"closed":true,"knots":[[0,0,0,40,60,0],[80,80,0,0,0,0]]})
    );
    assert_eq!(
        result["open"],
        json!([[0, 0, 0, 0, 0, 100], [100, 0, 0, 100, 0, 0]])
    );
    close(&result["box"], &json!([0, 0, 100, 75]), 1e-9);
    assert_eq!(result["nothing"], json!([null, null, [5, 5, 5, 5]]));
    close(&result["halves"], &result["curve"], 1e-9);
    assert_eq!(result["straight"], json!([30, 10]));
    assert_eq!(result["turned"], json!([10, 120, -100, 0, -7, 7]));

    let mut engine = Engine::new().unwrap();
    for (i, (contours, valid)) in [
        ("[]", true),
        ("[{ closed: true, knots: [] }]", true),
        ("[{ closed: false, knots: [[1, 2, 3, 4, 5, 6]] }]", true),
        ("[{ closed: false, knots: [[1, 2, 3, 4]] }]", false),
        (
            "[{ closed: false, knots: [[1, 2, 3, 4, 5, 1 / 0]] }]",
            false,
        ),
        ("[{ knots: [] }]", false),
    ]
    .into_iter()
    .enumerate()
    {
        let source = format!(
            r#"export default class {{ static test = 'out path:@graphics/shape.path'; execute() {{ return {{ path: {{ contours: {contours} }} }}; }} }};"#
        );
        let kind = i.to_string();
        engine.fixture(&kind, source).unwrap();
        let result = engine.execute(&kind, &Values::new(), &Values::new());
        assert_eq!(result.is_ok(), valid, "{contours}: {result:?}");
    }
}

#[tokio::test]
async fn a_morph_keeps_opposite_outlines_aligned_and_opens_a_hole() {
    let result = library(
        r#"
        const from = d.rectangle({width:100, height:100});
        const to = d.together([
            d.rectangle({width:40, height:40}),
            d.polyline([[-50,-50],[-50,50],[0,50],[50,50],[50,-50]], true)
        ]);
        const tween = (a, b, t) => between(match(a, b, 0, null).pairs, t);
        const areas = [0, 0.5, 1].map(t => area(tween(from, to, t)));
        const line = tween(d.polyline([[0,0],[100,0]]), d.polyline([[100,20],[0,20]]), 0.5);
        const solid = d.together([from, d.rectangle({width:40,height:40})]);
        const a = artwork({layers:[...filled(from,[1,0,0,1]).layers, ...stroked(solid,{}).layers]});
        const b = artwork(filled(to,[0,0,1,1])), prepared = prepare(a,b,0,null);
        const exact = [a,b].every((art,i) => JSON.stringify(morph(a,b,prepared,i)) === JSON.stringify(art.drawing));
        return [...areas, area(tween(to, from, 0.5)), area(tween(solid,solid,0.5)),
            ...line.contours[0].knots.at(-1).slice(0, 2), +exact, ...morph(a,b,prepared,0.5).layers[0].fill];
        "#,
    )
    .await;
    close(
        &result,
        &json!([10000, 9600, -8400, 9600, 11600, 100, 10, 1, 0.5, 0, 0.5, 1]),
        1e-6,
    );
}

#[tokio::test]
async fn a_measure_finds_places_and_pieces_by_distance() {
    let result = library(
        r#"
        const line = d.ruler(d.corners([[0, 0], [300, 400]]));
        const box = d.rectangle({ width: 100, height: 100 }).contours[0], square = d.ruler(box);
        const circle = d.ruler(d.ellipse({ width: 200, height: 200 }).contours[0]);
        const uneven = { closed: false, knots: [d.knot([0, 0], [0, 0], [5, 60]), d.knot([200, 0], [-380, 90])] };
        const ruler = d.ruler(uneven), fine = d.flatten(single(uneven), 1e-6)[0].points;
        let far = 0, worst = 0;
        const chain = fine.map((p, i) => far += i ? hypot(p[0] - fine[i - 1][0], p[1] - fine[i - 1][1]) : 0);
        for (let i = 1; i < 200; i++) {
            const n = chain.findIndex(sum => sum >= far * i / 200), t = (far * i / 200 - chain[n - 1]) / (chain[n] - chain[n - 1]);
            const [x, y] = ruler.at(ruler.length * i / 200).position;
            worst = max(worst, hypot(...[x, y].map((value, axis) => value - fine[n - 1][axis] - t * (fine[n][axis] - fine[n - 1][axis]))));
        }
        const length = contour => d.ruler(contour).length;
        return {
            line: [line.length, line.at(250), line.at(-10).position, line.at(1e9).position],
            corner: [square.length, square.at(0), square.at(100), square.at(450), square.at(-350)],
            circle: [circle.length, circle.at(circle.length / 4)],
            uneven: [ruler.length - far, worst],
            pieces: [line.slice(100, 250), line.slice(-50, 100).knots.length, length(line.slice(400, 1e9)), line.slice(300, 100), line.slice(500, 600)],
            seam: square.slice(350, 450),
            back: length(square.slice(-50, 50)),
            lap: length(square.slice(30, 1e6)),
            sum: [0, 1, 2, 3].reduce((sum, i) => sum + length(ruler.slice(ruler.length * i / 4, ruler.length * (i + 1) / 4)), 0) - ruler.length,
            empty: [d.ruler(d.corners([])).at(0), d.ruler(d.corners([[1, 1]])).length],
            dot: d.ruler({ closed: true, knots: [d.knot([3, 4])] }).at(20),
            near: d.nearest(box, [70, 10]),
            nowhere: d.nearest(d.corners([[1, 1]]), [0, 0]),
        };"#,
    )
    .await;
    close(
        &result["line"],
        &json!([500, {"position":[150,200],"tangent":[0.6,0.8]}, [0, 0], [300, 400]]),
        1e-9,
    );
    close(
        &result["corner"],
        &json!([400,
            {"position":[50,50],"tangent":[-1,0]},
            {"position":[-50,50],"tangent":[0,-1]},
            {"position":[0,50],"tangent":[-1,0]},
            {"position":[0,50],"tangent":[-1,0]}]),
        1e-9,
    );
    close(
        &result["circle"],
        &json!([200. * PI, {"position":[0,100],"tangent":[-1,0]}]),
        0.1,
    );
    close(&result["uneven"], &json!([0, 0]), 0.01);
    close(
        &result["pieces"],
        &json!([{"closed":false,"knots":[[60,80,0,0,0,0],[150,200,0,0,0,0]]}, 2, 100,
            {"closed":false,"knots":[]}, {"closed":false,"knots":[]}]),
        1e-9,
    );
    close(
        &result["seam"],
        &json!({"closed":false,"knots":[[50,0,0,0,0,0],[50,50,0,0,0,0],[0,50,0,0,0,0]]}),
        1e-9,
    );
    close(&result["back"], &json!(100), 1e-9);
    close(&result["lap"], &json!(400), 1e-9);
    close(&result["sum"], &json!(0), 1e-3);
    assert_eq!(result["empty"], json!([null, 0]));
    assert_eq!(result["dot"], json!({"position":[3,4],"tangent":[1,0]}));
    close(
        &result["near"],
        &json!({"side":3,"t":0.6,"distance":20,"position":[50,10]}),
        1e-9,
    );
    assert_eq!(result["nowhere"], Value::Null);
}

#[tokio::test]
async fn round_stars_stay_in_their_box_and_go_around_once() {
    let result = library(
        r#"
        return [3, 5, 17].every(points => {
            const path = star({ width: 400, height: 150, points, cutDepth: 0.95, cornerRadius: 1e12 });
            const [{ closed, points: curve }] = d.flatten(path, 0.01);
            let turn = 0;
            return closed && curve.every(([x, y], i) => {
                const [a, b] = curve.at(i - 1), angle = Math.atan2(a * y - b * x, a * x + b * y);
                turn += angle;
                return abs(x) <= 200 && abs(y) <= 75 && angle > 0;
            }) && abs(turn - 2 * Math.PI) < 1e-6;
        });"#,
    )
    .await;
    assert_eq!(result, true);
}

#[tokio::test]
async fn every_shape_has_its_measures_and_runs_counterclockwise() {
    let result = library(
        r#"
        const shape = (kind, options) => {
            const path = d[kind]({ width: 400, height: 300, position: [10, 20], ...options });
            return { area: area(path), box: d.bounds(path), closed: path.contours[0].closed, first: path.contours[0].knots[0].slice(0, 2) };
        };
        return {
            line: shape("line"),
            rectangle: shape("rectangle"),
            mirrored: shape("rectangle", { width: -400 }),
            rounded: shape("rectangle", { cornerRadius: 50 }),
            pill: shape("rectangle", { cornerRadius: 1e9 }),
            ellipse: shape("ellipse"),
            hexagon: shape("polygon", { sides: 6 }),
            triangle: shape("polygon", { sides: 2.2 }),
            many: d.polygon({ width: 10, height: 10, sides: 1e12 }).contours[0].knots.length,
            through: area(d.through([[100, 0], [0, 100], [-100, 0], [0, -100]], true)),
        };"#,
    )
    .await;
    let area = |name: &str| result[name]["area"].as_f64().unwrap();
    let box_ = json!([-190, -130, 210, 170]);
    for name in [
        "rectangle",
        "mirrored",
        "rounded",
        "pill",
        "ellipse",
        "hexagon",
    ] {
        let mut expected = box_.clone();
        if name == "hexagon" {
            let half = 200. * (PI / 6.).cos();
            (expected[0], expected[2]) = (json!(10. - half), json!(10. + half));
        }
        close(&result[name]["box"], &expected, 1e-6);
        assert_eq!(result[name]["closed"], true, "{name}");
    }
    let rounded = |radius: f64| 120_000. - (4. - PI) * radius * radius;
    for (name, expected) in [
        ("rectangle", 120_000.),
        ("mirrored", 120_000.),
        ("rounded", rounded(50.)),
        ("pill", rounded(150.)),
        ("ellipse", PI * 200. * 150.),
        ("hexagon", 3. * 200. * 150. * (PI / 3.).sin()),
        ("triangle", 1.5 * 200. * 150. * (2. * PI / 3.).sin()),
    ] {
        let part = area(name) / expected;
        assert!((part - 1.).abs() < 6e-4, "{name}: {part}");
    }
    assert_eq!(result["line"]["closed"], false);
    assert_eq!(result["line"]["first"], json!([-190, -130]));
    close(&result["hexagon"]["first"], &json!([10, 170]), 1e-9);
    assert_eq!(result["many"], 1000);
    let circle = result["through"].as_f64().unwrap() / (PI * 10_000.);
    assert!((circle - 1.).abs() < 6e-4, "{circle}");
}

#[tokio::test]
async fn a_stroke_covers_what_its_pen_covers() {
    let result = library(
        r#"
        const size = { width: 400, height: 400 };
        const line = d.polyline([[-100, 0], [100, 0]]);
        const angle = d.polyline([[-100, -100], [100, -100], [100, 100]]);
        const sharp = d.polyline([[-100, 0], [100, 0], [-100, 10]]);
        const area = (path, stroke, options = size) => covered(stroked(path, { width: 40, ...stroke }), options);
        const square = d.pixels([stroked(d.rectangle({ width: 200, height: 200 }), { width: 40 })], size);
        const eight = d.polyline([[-100, -100], [100, 100], [100, -100], [-100, 100]], true);
        const tones = new Set(d.pixels([stroked(eight, { width: 40, paint: [0, 0, 0, 0.5], join: "Round" })], size).filter((_, i) => i % 4 === 3));
        const edge = d.outline(line, { width: 40, cap: "Square", join: "Sharp" });
        return {
            caps: ["Flat", "Square", "Round"].map(cap => area(line, { cap })),
            joins: ["Sharp", "Cut", "Round"].map(join => area(angle, { join })),
            limit: area(sharp, { join: "Sharp" }) - area(sharp, { join: "Cut" }),
            ring: [area(d.rectangle({ width: 200, height: 200 })), pixel(square, 400, 200, 200), pixel(square, 400, 100, 200)],
            circle: area(d.ellipse({ width: 200, height: 200 })),
            twice: area(line, {}, { width: 800, height: 800, scale: 2 }),
            dot: ["Flat", "Square", "Round"].map(cap => area(d.polyline([[0, 0]]), { cap })),
            thin: area(line, { width: 0.1 }),
            none: [area(line, { width: 0 }), area(line, { width: -5 })],
            middle: pixel(d.pixels([stroked(eight, { width: 40, paint: [0, 0, 0, 0.5] })], size), 400, 200, 200),
            tones: [...tones].filter(alpha => alpha > 128),
            edge: [edge.contours.length, edge.contours[0].closed, d.bounds(edge)],
        };"#,
    )
    .await;
    let quarter = PI * 400. / 4.;
    close(
        &result["caps"],
        &json!([8000, 9600, 8000. + 4. * quarter]),
        5.,
    );
    close(
        &result["joins"],
        &json!([16_000, 15_800, 15_600. + quarter]),
        1.5,
    );
    close(&result["limit"], &json!(0), 1e-9);
    close(
        &result["ring"],
        &json!([32_000, [0, 0, 0, 0], [0, 0, 0, 255]]),
        1e-6,
    );
    close(&result["circle"], &json!(PI * 8000.), 5.);
    close(&result["twice"], &json!(32_000), 1e-6);
    close(&result["dot"], &json!([0, 1600, 400. * PI]), 5.);
    close(&result["thin"], &json!(20), 0.5);
    assert_eq!(result["none"], json!([0, 0]));
    assert_eq!(result["middle"], json!([0, 0, 0, 128]));
    assert_eq!(result["tones"], json!([]));
    assert_eq!(result["edge"], json!([1, true, [-120, -20, 120, 20]]));
}

#[tokio::test]
async fn an_image_shows_every_place_that_a_pen_passes_and_no_other() {
    let result = library(
        r#"
        const size = { width: 32, height: 24 };
        let seed = 7;
        const random = (from, to) => from + (to - from) * ((seed = seed * 48271 % 2147483647) / 2147483647);
        const pick = list => list[Math.floor(random(0, list.length))];
        const place = () => [random(-14, 14), random(-10, 10)], places = () => Array.from({ length: pick([2, 3, 4, 5]) }, place);
        const box = () => ({ position: place(), width: random(0, 24), height: random(0, 18), cornerRadius: pick([0, 3]) });
        const contour = () => pick([
            () => d.polyline(places(), pick([true, false])),
            () => d.through(places(), pick([true, false])),
            () => single({ closed: pick([true, false]), knots: places().map(point => d.knot(point, place(), place())) }),
            () => d.ellipse(box()), () => d.rectangle(box()), () => d.polyline([place()]),
        ])();
        const cross = ([ax, ay], [bx, by]) => ax * by - ay * bx, dot = ([ax, ay], [bx, by]) => ax * bx + ay * by;

        function pen(contour, { width, cap, join }) {
            const h = width / 2, parts = [], more = [], moment = (s, t) => [...d.pointAt(s, t), d.tangentAt(s, t)];
            const sides = d.segments(contour).filter(s => s.some((n, i) => n !== s[i % 2]));
            const add = ([x, y], covers) => more.push(([qx, qy]) => covers([qx - x, qy - y]));
            const end = (point, t) => cap !== "Flat" && add(point, v => dot(v, t) >= 0 &&
                (cap === "Round" ? hypot(...v) <= h : dot(v, t) <= h && abs(cross(v, t)) <= h));
            if (!sides.length) for (const point of contour.knots.slice(0, 1)) end(point, [1, 0]), end(point, [-1, 0]);
            sides.forEach((s, i) => {
                for (let k = 0; k < 40; k++) parts.push([moment(s, k / 40), moment(s, (k + 1) / 40)]);
                if (!i && !contour.closed) return;
                const from = moment(sides.at(i - 1), 1), to = moment(s, 0), a = from[2], b = to[2];
                if (dot(a, b) >= 0.9995) return parts.push([from, to]);
                const middle = [a[0] - b[0], a[1] - b[1]], half = Math.sqrt((1 + dot(a, b)) / 2);
                add(s, v => dot(v, a) >= 0 && dot(v, b) <= 0 && (join === "Round" ? hypot(...v) <= h
                    : join === "Sharp" && half >= 0.1 ? abs(cross(v, a)) <= h && abs(cross(v, b)) <= h
                    : dot(v, middle) <= h * half * hypot(...middle)));
            });
            if (sides.length && !contour.closed) end(sides[0], moment(sides[0], 0)[2].map(n => -n)), end(sides.at(-1).slice(6), moment(sides.at(-1), 1)[2]);
            return { parts, more };
        }
        const ahead = ([x, y, t], q) => (q[0] - x) * t[0] + (q[1] - y) * t[1];
        const wrong = [];
        let painted = 0;
        for (let round = 0; round < 80; round++) {
            const path = d.together(Array.from({ length: pick([1, 1, 2]) }, contour));
            const style = { width: pick([1, 4, 16]) * random(0.5, 1.5), cap: pick(["Flat", "Round", "Square"]), join: pick(["Sharp", "Round", "Cut"]),
                dash: pick([[], [], [5, 3], [0, 4], [2]]), offset: random(-5, 20) };
            const lines = d.dash(path, style.dash, style.offset).contours, pens = lines.map(line => pen(line, style)), h = style.width / 2;
            const parts = pens.flatMap(pen => pen.parts), more = pens.flatMap(pen => pen.more);
            const rings = lines.flatMap(line => d.rings(line, style, 0.05)), image = d.pixels([stroked(path, style)], size);
            for (let i = round % 5; i < 32 * 24; i += 5) {
                const x = i % 32, y = Math.floor(i / 32), center = [x - 15.5, 11.5 - y], alpha = image[4 * i + 3] / 255;
                const near = parts.filter(([a, b]) => {
                    if (abs(center[0] - b[0]) > h + 3 || abs(center[1] - b[1]) > h + 3) return false;
                    const from = ahead(a, center), to = ahead(b, center);
                    return min(from, to) < 1 && max(from, to) > -1;
                });
                const passes = ([a, b], [x, y]) => {
                    const from = ahead(a, [x, y]), to = ahead(b, [x, y]), t = from / (from - to);
                    return from > 0 !== to > 0 && hypot(a[0] + (b[0] - a[0]) * t - x, a[1] + (b[1] - a[1]) * t - y) <= h;
                };
                const share = n => {
                    let sum = 0;
                    for (let k = 0; k < n * n; k++) {
                        const q = [x - 16 + (k % n + 0.5) / n, 12 - y - (Math.floor(k / n) + 0.5) / n];
                        sum += near.some(part => passes(part, q)) || more.some(covers => covers(q));
                    }
                    return sum / (n * n);
                };
                painted += alpha > 0;
                let real = share(3);
                if (abs(alpha - real) > 0.12) real = share(16);
                if (abs(alpha - real) > 0.12) wrong.push({ round, x, y, alpha, real, style });
                const winding = rings.reduce((sum, ring) => sum + ring.reduce((part, [bx, by], k) => {
                    const [ax, ay] = ring.at(k - 1), [qx, qy] = center;
                    if (ay <= qy === by <= qy || ax + (bx - ax) * (qy - ay) / (by - ay) <= qx) return part;
                    return part + (by > ay ? 1 : -1);
                }, 0), 0);
                if (winding < 0) wrong.push({ round, x, y, winding, style });
            }
        }
        return { painted, count: wrong.length, wrong: wrong.slice(0, 3) };"#,
    )
    .await;
    assert_eq!(result["count"], 0, "{}", result["wrong"]);
    assert!(result["painted"].as_u64().unwrap() > 2_300, "{result}");
}

#[tokio::test]
async fn an_edge_that_crosses_several_others_in_one_row_keeps_its_place() {
    let result = library(
        r#"
        const options = { width: 40, height: 3, center: [20, -1.5] };
        const row = (...shapes) => {
            const bytes = d.pixels([filled(d.together(shapes.map(points => d.polyline(points, true))))], options);
            return Array.from({ length: 40 }, (_, x) => bytes[4 * (40 + x) + 3] / 255);
        };
        const box = (left, right) => [[left, 0], [left, -3], [right, -3], [right, 0]];
        const left = [[3, -1], [20, -2], [30, -2], [30, -1]], right = [[10, -1], [10, -2], [37, -2], [20, -1]];
        const twice = [[3, -1], [11.5, -1.5], [20, -2], [30, -2], [30, -1]];
        return {
            left: row(box(10, 30), box(10.5, 30), left),
            right: row(box(10, 30), box(10, 29.5), right),
            twice: row(box(10, 30), left, twice),
        };"#,
    )
    .await;
    let ramp = |x: f64| ((x + 0.5 - 3.) / 17.).max(0.);
    let left: Vec<f64> = (0..40)
        .map(|x| match x {
            0..10 => ramp(f64::from(x)),
            10..30 => 1.,
            _ => 0.,
        })
        .collect();
    let mirror: Vec<f64> = left.iter().rev().copied().collect();
    close(&result["left"], &json!(left), 0.005);
    close(&result["right"], &json!(mirror), 0.005);
    close(&result["twice"], &json!(left), 0.005);
}

#[tokio::test]
async fn the_box_of_a_drawing_has_room_for_all_of_its_paint() {
    let result = library(
        r#"
        const size = { width: 640, height: 640 };
        const extent = drawing => {
            const tones = new Uint32Array(d.pixels([drawing], size).buffer), box = [Infinity, Infinity, -Infinity, -Infinity], { width } = size;
            for (let row = 0; row < size.height; row++) {
                let from = row * width, to = from + width;
                while (from < to && !tones[from]) from++;
                if (from === to) continue;
                while (!tones[to - 1]) to--;
                const x = -(row + 0.5) * width, y = size.height / 2 - row;
                box[0] = min(box[0], from + x), box[1] = min(box[1], y - 1), box[2] = max(box[2], to + x), box[3] = max(box[3], y);
            }
            return box;
        };
        const paths = {
            diamond: d.polyline([[100, 0], [0, 100], [-100, 0], [0, -100]], true),
            line: d.polyline([[-80, -80], [70, 70]]),
            sharp: d.polyline([[-100, 0], [30, 0], [-100, 45]]),
            bend: d.through([[-120, -60], [-40, 90], [50, -90], [120, 60]]),
            circle: d.ellipse({ width: 200, height: 140 }),
            dot: d.polyline([[10, 20]]),
        };
        const styles = [20, 90].flatMap(width => ["Flat", "Round", "Square"].flatMap(cap =>
            ["Sharp", "Round", "Cut"].map(join => ({ width, cap, join }))));
        const wrong = [];
        for (const [name, path] of Object.entries(paths)) for (const style of styles) {
            const drawing = stroked(path, style), box = d.bounds(drawing), paint = extent(drawing);
            const tight = box ? box.every((n, i) => abs(n - paint[i]) < 1.2) : paint[0] === Infinity;
            if (!tight) wrong.push([name, style, box, paint]);
            for (const offset of [0, 13]) {
                const dashed = stroked(path, { ...style, dash: [25, 11], offset }), outer = d.bounds(dashed), inner = extent(dashed);
                if (inner[0] < Infinity && ![0, 1].every(i => outer[i] < inner[i] + 1 && outer[i + 2] > inner[i + 2] - 1)) wrong.push(["dashed", name, style, offset, outer, inner]);
                if (offset && String(outer) !== String(d.bounds(stroked(path, { ...style, dash: [25, 11] })))) wrong.push(["moved", name, style]);
            }
        }
        const { diamond, line } = paths, wide = { width: 20 };
        return {
            wrong: wrong.slice(0, 3),
            joins: ["Sharp", "Round", "Cut"].map(join => d.bounds(stroked(diamond, { ...wide, join }))[2]),
            caps: ["Flat", "Round", "Square"].map(cap => d.bounds(stroked(line, { ...wide, cap }))[2]),
            none: [d.bounds(filled(line)), d.bounds(stroked(line, { width: 0 })), d.bounds({ layers: [] }), d.bounds({ layers: [{ path: diamond }] })],
            layers: d.bounds({ layers: [...filled(diamond).layers, ...stroked(line, wide).layers] }),
        };"#,
    )
    .await;
    assert_eq!(result["wrong"], json!([]));
    let half = 0.5_f64.sqrt();
    let tips = [100. + 20. * half, 110., 100. + 10. * half];
    close(&result["joins"], &json!(tips), 0.01);
    let ends = [70. + 10. * half, 80., 70. + 20. * half];
    close(&result["caps"], &json!(ends), 0.01);
    assert_eq!(result["none"], json!([null, null, null, null]));
    close(&result["layers"], &json!([-100, -100, 100, 100]), 1e-9);
}

#[tokio::test]
async fn dashes_keep_their_place_and_go_round_the_start_of_an_outline() {
    let result = library(
        r#"
        const line = d.polyline([[0, 0], [100, 0]]), square = d.rectangle({ width: 100, height: 100 });
        const along = (pattern, offset) => d.dash(line, pattern, offset).contours.map(({ knots }) => [knots[0][0], knots.at(-1)[0]]);
        const size = { width: 300, height: 100, center: [100, 0] };
        const dots = d.pixels([stroked(line, { width: 20, dash: [0, 40], cap: "Round" })], size);
        return {
            plain: along([30, 20], 0),
            forward: along([30, 20], 10),
            back: along([30, 20], -10),
            period: along([30, 20], 1050),
            odd: along([30], 0),
            solid: [d.dash(line, [], 5) === line, d.dash(line, [30, 0], 5) === line, d.dash(line, [10, -5], 0) === line, d.dash(line, [30], 0) === line],
            dots: [0, 20, 40, 60, 80].map(x => pixel(dots, 300, 50 + x, 50)[3]),
            round: d.dash(square, [30, 20], -15).contours.map(({ closed, knots }) => [closed, knots.length, d.ruler({ closed, knots }).length]),
            two: d.dash(d.together([line, line]), [60, 60], 0).contours.length,
            unending: d.dash(square, [500, 20], 0).contours[0] === square.contours[0],
            fine: d.dash(line, [1e-7, 1e-7], 0).contours[0] === line.contours[0],
            negative: d.dash(line, [10, -5]) === line,
        };"#,
    )
    .await;
    close(&result["plain"], &json!([[0, 30], [50, 80]]), 1e-9);
    close(&result["forward"], &json!([[10, 40], [60, 90]]), 1e-9);
    close(
        &result["back"],
        &json!([[0, 20], [40, 70], [90, 100]]),
        1e-9,
    );
    close(&result["period"], &json!([[0, 30], [50, 80]]), 1e-9);
    close(&result["odd"], &json!([[0, 30], [60, 90]]), 1e-9);
    assert_eq!(result["solid"], json!([true, true, true, false]));
    assert_eq!(result["dots"], json!([255, 0, 255, 0, 255]));
    let round = result["round"].as_array().unwrap();
    assert_eq!(round.len(), 8);
    for dash in round {
        close(&dash[2], &json!(30), 1e-6);
    }
    assert_eq!(round.last().unwrap()[1], 3);
    assert_eq!(result["two"], 2);
    assert_eq!(result["unending"], true);
    assert_eq!(result["fine"], true);
    assert_eq!(result["negative"], true);
}

#[tokio::test]
async fn colors_mix_by_opacity_and_follow_a_moved_drawing() {
    let result = library(
        r#"
        const red = [1, 0, 0, 1], blue = [0, 0, 1, 1], clear = [0, 1, 0, 0];
        const square = d.rectangle({ width: 100, height: 100 }), size = { width: 100, height: 100 };
        const linear = { gradient: "Linear", from: [-50, 0], to: [50, 0], stops: [[0, ...red], [1, ...blue]] };
        const across = d.pixels([filled(square, linear)], size);
        const short = d.pixels([filled(square, { ...linear, from: [-20, 0], to: [20, 0] })], size);
        const radial = d.pixels([filled(square, { gradient: "Radial", from: [0, 0], to: [0, 40], stops: [[0, ...red], [0.5, ...blue], [1, ...clear]] })], size);
        const fade = d.pixels([filled(square, { ...linear, stops: [[0, ...red], [1, ...clear]] })], size);
        const path = d.ellipse({ width: 60, height: 40 });
        const drawing = { layers: [{
            path, fill: { ...linear, from: [-30, -20], to: [10, 20] },
            stroke: { ...plain, width: 6, dash: [9, 5], offset: 2, paint: { gradient: "Radial", from: [0, 5], to: [30, 5], stops: linear.stops } },
        }] };
        const large = { width: 200, height: 200 }, a = d.pixels([drawing], { ...large, scale: 2 });
        const b = d.pixels([mapped(drawing, [2, 0, 0, 2, 0, 0])], large), c = d.pixels([mapped(drawing, [2, 0, 0, 2, 30, -40])], { ...large, center: [30, -40] });
        const worst = other => a.reduce((most, n, i) => max(most, abs(n - other[i])), 0);
        const slant = [1.2, 0.3, 0.5, 0.8, 0, 0], slanted = d.pixels([mapped(filled(square, linear), slant)], { width: 200, height: 200 });
        const [px, py] = [20, 30], [qx, qy] = [slant[0] * px + slant[2] * py, slant[1] * px + slant[3] * py];
        return {
            across: [0, 49, 99].map(x => pixel(across, 100, x, 50)),
            held: [pixel(short, 100, 5, 50), pixel(short, 100, 95, 50)],
            radial: [[50, 50], [70, 50], [80, 50], [50, 95]].map(([x, y]) => pixel(radial, 100, x, y)),
            fade: pixel(fade, 100, 50, 50),
            at: [d.colorAt(linear.stops, -1), d.colorAt(linear.stops, 0.25), d.colorAt(linear.stops, 2), d.colorAt([], 0.5), d.colorAt([[0, ...red], [0.5, ...red], [0.5, ...blue], [1, ...blue]], 0.5)],
            moved: [worst(b), worst(c)],
            slanted: [pixel(slanted, 200, 100 + round(qx), 100 - round(qy)), pixel(across, 100, 50 + px, 50 - py)],
            box: [d.bounds(drawing), d.bounds({ layers: [{ path }] }), d.bounds(mapped(drawing, [2, 0, 0, 2, 0, 0]))],
        };"#,
    )
    .await;
    close(
        &result["across"],
        &json!([[254, 0, 1, 255], [128, 0, 127, 255], [1, 0, 254, 255]]),
        1.,
    );
    assert_eq!(result["held"], json!([[255, 0, 0, 255], [0, 0, 255, 255]]));
    close(
        &result["radial"],
        &json!([
            [246, 0, 9, 255],
            [0, 0, 255, 249],
            [0, 0, 255, 121],
            [0, 0, 0, 0]
        ]),
        1.,
    );
    close(&result["fade"], &json!([255, 0, 0, 127]), 1.);
    close(
        &result["at"],
        &json!([
            [1, 0, 0, 1],
            [0.75, 0, 0.25, 1],
            [0, 0, 1, 1],
            [0, 0, 0, 0],
            [0, 0, 1, 1]
        ]),
        1e-9,
    );
    close(&result["moved"], &json!([0, 0]), 2.);
    let [slanted, across] = [0, 1].map(|i| &result["slanted"][i]);
    close(slanted, across, 4.);
    close(
        &result["box"],
        &json!([[-33, -23, 33, 23], null, [-66, -46, 66, 46]]),
        0.001,
    );
}

fn premultiplied(pixels: &[u8]) -> Vec<u8> {
    let shade = |n: u8, alpha: u8| (f64::from(n) * f64::from(alpha) / 255.).round() as u8;
    let (pixels, _) = pixels.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|&[r, g, b, a]| [shade(r, a), shade(g, a), shade(b, a), a])
        .collect()
}

#[tokio::test]
async fn pictures_agree_with_another_renderer_and_with_the_face_of_a_node() {
    let result = library(
        r#"
        const size = { width: 160, height: 120 };
        const curve = single({ closed: false, knots: [d.knot([-60, -30], [0, 0], [20, 90]), d.knot([0, 0], [-10, 40], [10, -40]), d.knot([60, 30], [-20, -90])] });
        const star = d.polyline([[0, 50], [30, -40], [-48, 16], [48, 16], [-30, -40]], true);
        const donut = d.together([d.ellipse({ width: 100, height: 100 }), mapped(d.ellipse({ width: 50, height: 60 }), [-1, 0, 0, 1, 0, 0])]);
        const fade = { gradient: "Linear", from: [-50, -20], to: [40, 30], stops: [[0, 1, 0.5, 0, 1], [0.4, 0.2, 0.9, 0.4, 0.6], [1, 0.1, 0.2, 1, 0]] };
        const glow = { gradient: "Radial", from: [-10, 10], to: [40, 10], stops: [[0, 1, 1, 1, 1], [1, 0.3, 0, 0.5, 1]] };
        const drawings = {
            star: filled(star, [0.9, 0.2, 0.3, 1]),
            donut: filled(donut, fade),
            glow: filled(d.polygon({ width: 110, height: 100, sides: 5, cornerRadius: 14 }), glow),
            curve: stroked(curve, { width: 9, paint: [0.1, 0.3, 0.8, 0.7], cap: "Round" }),
            joins: stroked(star, { width: 6, join: "Sharp" }),
            bevel: stroked(d.rectangle({ width: 90, height: 60 }), { width: 20, join: "Cut", paint: glow }),
            dashes: stroked(d.polyline([[-70, -20], [70, -20], [70, 40]]), { width: 8, dash: [18, 12], offset: 5 }),
            dots: stroked(d.together([d.polyline([[-40, 10]]), d.polyline([[30, -20], [30, -20]]), d.polyline([[-60, -40], [60, -40]])]),
                { width: 24, cap: "Round", dash: [4, 40], offset: 20, paint: [0.2, 0.4, 0.9, 0.5] }),
            square: stroked(single({ closed: true, knots: [d.knot([10, 5])] }), { width: 30, cap: "Square", paint: glow }),
            tight: stroked(d.together([d.ellipse({ position: [-40, 0], width: 14, height: 14 }),
                single({ closed: false, knots: [d.knot([20, -30], [0, 0], [10, 90]), d.knot([50, -30], [-10, 90])] })]), { width: 44, paint: fade }),
            long: stroked(d.polyline(Array.from({ length: 700 }, (_, i) => [i / 5 - 70, 40 * Math.sin(i / 50)])), { width: 7, join: "Round", cap: "Round" }),
            zigzag: stroked(d.polyline(Array.from({ length: 600 }, (_, i) => [i / 5 - 60, i % 40 < 20 ? 2 * (i % 40) - 20 : 60 - 2 * (i % 40)])), { width: 5, paint: glow }),
        };
        return Object.fromEntries(Object.entries(drawings).map(([name, drawing]) => [name, {
            svg: `<svg xmlns="http://www.w3.org/2000/svg" width="160" height="120">${d.markup(drawing, size)}</svg>`,
            pixels: Array.from(d.pixels([drawing], size)),
        }]));"#,
    )
    .await;
    for (name, drawing) in result.as_object().unwrap() {
        let mine: Vec<u8> = serde_json::from_value(drawing["pixels"].clone()).unwrap();
        let mine = premultiplied(&mine);
        let tree = resvg::usvg::Tree::from_str(
            drawing["svg"].as_str().unwrap(),
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        let mut theirs = resvg::tiny_skia::Pixmap::new(160, 120).unwrap();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::identity(),
            &mut theirs.as_mut(),
        );
        let off = mine.iter().zip(theirs.data()).map(|(a, b)| a.abs_diff(*b));
        let (sum, most) = off.fold((0, 0), |(sum, most), n| (sum + u32::from(n), most.max(n)));
        let mean = f64::from(sum) / mine.len() as f64;
        assert!(mine.iter().any(|n| *n > 0), "{name} is empty");
        assert!(mean < 0.35 && most < 40, "{name}: mean {mean}, most {most}");
    }
}

#[tokio::test]
async fn a_face_never_shows_the_outline_of_another_path_or_pen() {
    let result = library(
        r#"
        const freeze = value => {
            if (value && typeof value === "object") Object.values(value).forEach(freeze), Object.freeze(value);
            return value;
        };
        const fade = to => ({ gradient: "Linear", from: [0, 0], to: [to, 0], stops: [[0, 1, 0, 0, 1], [1, 0, 0, 1, 1]] });
        const wrong = [], pen = { paint: black, width: 3, cap: "Round", join: "Sharp", dash: [12, 9], offset: 0 };
        const show = (path, { fill = black, stroke, scale = 1 }) =>
            [...d.markup({ layers: [{ path, fill, stroke }] }, { width: 160, height: 120, scale }).matchAll(/ d="(.*?)"/g)].map(match => match[1]);
        const wanted = (path, { stroke, scale = 1 }) => {
            const digits = scale > 1 ? 3 : 2, texts = [d.data({ contours: path.contours.filter(contour => contour.closed) }, digits)];
            if (!stroke) return texts;
            const line = d.dash(path, stroke.dash, stroke.offset), long = line.contours.flatMap(contour => contour.knots).length > 500;
            return [...texts, d.data(long ? line : d.outline(line, stroke, 0.1 / scale), digits)];
        };
        const check = (path, right, style, ...name) => {
            if (JSON.stringify(show(path, style)) !== JSON.stringify(right)) wrong.push(name);
        };

        const wave = end => ({ contours: [0, 1].map(row => ({ closed: true, knots: Array.from({ length: 260 }, (_, i) =>
            [i + (row && i === 259 ? end : 0), 20 * row + 9 * Math.sin(i), 1, 0, -1, 0]) })) });
        const paths = [wave(0), wave(1), { contours: wave(0).contours.slice(1) }, d.rectangle({ width: 90, height: 60 })];
        const pens = [pen, { ...pen, width: 4 }, { ...pen, cap: "Flat" }, { ...pen, join: "Cut" }, { ...pen, dash: [12, 8] },
            { ...pen, offset: 3 }, { ...pen, dash: [] }, { ...pen, paint: fade(50) }];
        const right = Map.groupBy([0.2, 2].flatMap(scale => paths.flatMap(path => pens.slice(scale < 1 ? -4 : 0).map(stroke => ({ scale, path, stroke })))), style => wanted(style.path, style));
        for (let turn = 0; turn < 2; turn++) for (const [text, [{ scale, path, stroke }]] of right)
            check(freeze(structuredClone(path)), text, { fill: fade(turn + 10), stroke, scale }, turn, scale, paths.indexOf(path), pens.indexOf(stroke));

        const make = y => ({ contours: [{ closed: true, knots: [[1, 1, 0, 0, 0, 0], [40, y, 0, 0, 0, 0], [50, 1, 0, 0, 0, 0]] }] });
        const levels = [path => path, path => path.contours, path => path.contours[0], path => path.contours[0].knots];
        const kinds = {
            getter(path, y) {
                let now = y;
                Object.defineProperty(path.contours[0].knots[1], 1, { get: () => now, enumerable: true });
                freeze(path);
                return y => now = y;
            },
            replaced(path) {
                const [contour] = path.contours;
                let { knots } = contour;
                Object.defineProperty(contour, "knots", { get: () => knots, enumerable: true });
                freeze(path);
                return y => knots = freeze(make(y)).contours[0].knots;
            },
            inherited(path) {
                const knot = path.contours[0].knots[1], parent = [...knot];
                delete knot[1];
                Object.setPrototypeOf(knot, parent);
                freeze(path);
                return y => parent[1] = y;
            },
        };
        for (let level = 0; level <= levels.length; level++) kinds[level] = path => {
            for (const at of levels.slice(0, level)) Object.freeze(at(path));
            return y => path.contours[0].knots[1][1] = y;
        };
        const styles = [{}, { stroke: { ...pen, dash: [] } }, { stroke: pen }, { stroke: { ...pen, dash: [0.1, 0.1] } }];
        let y = 3;
        for (const kind in kinds) for (const [i, style] of styles.entries()) for (const kept of [false, true]) {
            const before = y++, after = y++, path = make(before), change = kinds[kind](path, before);
            const [old, now] = [before, after].map(y => wanted(make(y), style));
            if (kept) for (let turn = 0; turn < 3; turn++) check(freeze(make(before)), old, style, kind, i, kept, "first");
            for (let turn = 0; turn < 5; turn++) check(path, old, style, kind, i, kept, "before");
            change(after);
            check(freeze(make(after)), now, style, kind, i, kept, "fresh");
            for (let turn = 0; turn < 3; turn++) check(path, now, style, kind, i, kept, "after");
            check(freeze(make(before)), old, style, kind, i, kept, "restored");
            if (kind in levels && Object.isFrozen(levels[kind](path))) wrong.push([kind, i, kept, "froze"]);
        }

        const empty = { contours: [{ closed: true, knots: [] }] };
        for (let turn = 0; turn < 3; turn++) {
            const text = d.markup({ layers: [{ path: empty, fill: fade(1) }, { path: make(3), fill: fade(2) }] }, { width: 100, height: 100 });
            if (!text.includes('<path d="" fill="url(#g0)"/>') || !text.includes('Z" fill="url(#g1)"/>')) wrong.push(["empty", turn]);
        }
        return wrong;"#,
    )
    .await;
    assert_eq!(result, json!([]));
}

#[tokio::test]
async fn odd_values_still_give_a_picture() {
    let result = library(
        r#"
        const far = 1e300, most = Number.MAX_VALUE, size = { width: 16, height: 16 };
        const paths = {
            line: d.polyline([[-20, 0], [20, 0]]),
            huge: d.rectangle({ width: far, height: far }),
            widest: d.rectangle({ width: most, height: 1 }),
            wide: d.ellipse({ width: 1e9, height: 1e-9 }),
            tiny: d.ellipse({ width: 1e-300, height: 1e-300 }),
            distant: d.polyline([[far, far], [-far, far], [0, 1]], true),
            curled: single({ closed: true, knots: [d.knot([0, 0], [far, -far], [-far, far]), d.knot([1, 1], [5, 5], [1e-300, 0])] }),
            loop: single({ closed: true, knots: [d.knot([0, 0], [-20, 30], [20, 30])] }),
            twins: d.polyline([[3, 3], [3, 3], [3, 3]], true),
            back: d.polyline([[0, 0], [10, 0], [0, 0]]),
            point: d.polyline([[0, 0]], true),
            empty: d.polyline([]),
        };
        const tones = {};
        for (const [name, path] of Object.entries(paths))
            for (const [i, width] of [1e-300, 1, far, most].entries())
                for (const [k, [cap, join, dash]] of [["Flat", "Sharp", []], ["Round", "Round", [0, 1e-3]], ["Square", "Cut", [far, far]], ["Flat", "Round", [1e-300, 1e-300]]].entries()) {
                    if (name === "loop" && width > 1) continue;
                    const drawing = { layers: [{ path, fill: [1, 0, 0, 1], stroke: { ...plain, width, cap, join, dash } }] };
                    const scale = [1e-9, 1, 1e9][(i + k) % 3], bytes = d.pixels([drawing], { ...size, scale });
                    if (bytes.length !== 16 * 16 * 4) throw Error(name);
                    if (width === 1 && join === "Sharp") tones[name] = pixel(bytes, 16, 8, 8);
                }
        return tones;"#,
    )
    .await;
    assert_eq!(result["huge"], json!([255, 0, 0, 255]));
    assert_eq!(result["line"], json!([0, 0, 0, 128]));
    assert_eq!(result["empty"], json!([0, 0, 0, 0]));
}

#[tokio::test]
async fn a_line_far_away_is_cut_to_the_window_of_its_board() {
    let result = library(
        r#"
        const size = { width: 100, height: 60 }, box = points => {
            const xs = points.map(p => p[0]), ys = points.map(p => p[1]);
            return [min(...xs), min(...ys), max(...xs), max(...ys)];
        };
        return {
            inside: clip([[10, 10], [50, 50]], size),
            twice: clip([[10, 30], [1e9, 30], [1e9, 40], [10, 40]], size),
            outside: clip([[-500, 0], [-500, 60]], size),
            closed: clip([[10, 30], [1e9, 30], [1e9, 40], [10, 40]], size, true).map(box),
            around: clip([[-1e9, -1e9], [1e9, -1e9], [1e9, 1e9], [-1e9, 1e9]], size, true).map(box),
            beside: clip([[200, 0], [300, 0], [300, 50]], size, true),
        };"#,
    )
    .await;
    assert_eq!(result["inside"], json!([[[10, 10], [50, 50]]]));
    close(
        &result["twice"],
        &json!([[[10, 30], [130, 30]], [[130, 40], [10, 40]]]),
        1e-6,
    );
    assert_eq!(result["outside"], json!([]));
    close(&result["closed"], &json!([[10, 30, 130, 40]]), 1e-6);
    close(&result["around"], &json!([[-30, -30, 130, 90]]), 1e-6);
    assert_eq!(result["beside"], json!([]));
}

fn bytes(live: &mut LiveGraph, node: &str, port: &str) -> Vec<u8> {
    match live.read_buffer(node, port, None).unwrap() {
        MediaBuffer::Bytes(bytes) => bytes,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn rasterize_stacks_its_drawings_on_a_sheet_of_whole_pixels() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("rasterize", library_node("rasterize"))
        .await
        .unwrap();
    let index = concat!(env!("GEMMA_TEST_ROOT"), "/libraries/graphics/index.ts");
    for (kind, shape, color) in [
        (
            "back",
            "rectangle({ width: 60, height: 40 })",
            "[1, 0, 0, 1]",
        ),
        (
            "front",
            "rectangle({ position: [20, 10], width: 20, height: 20 })",
            "[0, 0, 1, 0.5]",
        ),
    ] {
        let source = format!(
            r#"import {{ rectangle }} from {index:?};
            export default class {{
                static test = 'out drawing:@graphics/paint.drawing none:@graphics/paint.drawing';
                execute() {{ return {{ drawing: {{ layers: [{{ path: {shape}, fill: {color} }}] }}, none: undefined }}; }}
            }};"#
        );
        engine.fixture(kind, source).unwrap();
    }
    let graph = |config: Value, wires: &[(&str, &str)]| -> Graph {
        let wires = wires
            .iter()
            .enumerate()
            .map(|(i, (node, port))| wire([node, port, "rasterize", &format!("drawing{i}")]));
        let nodes = json!({
            "back":{"kind":"back"},
            "front":{"kind":"front"},
            "rasterize":{"kind":"rasterize","values":config}
        });
        wired(nodes, wires)
    };
    let size = json!({"size":[100, 80]});
    let both = [("back", "drawing"), ("front", "none"), ("front", "drawing")];
    let mut live = engine.live(&graph(size.clone(), &both)).unwrap();
    let ids = ["rasterize".to_string()];
    live.refresh(&ids).unwrap();
    let picture = bytes(&mut live, "rasterize", "image");
    let at = |picture: &[u8], width: usize, x: usize, y: usize| {
        picture[4 * (y * width + x)..][..4].to_vec()
    };
    assert_eq!(at(&picture, 100, 0, 0), [0, 0, 0, 0]);
    assert_eq!(at(&picture, 100, 50, 40), [255, 0, 0, 255]);
    assert_eq!(at(&picture, 100, 70, 30), [128, 0, 128, 255]);
    assert_eq!(at(&picture, 100, 70, 50), [255, 0, 0, 255]);

    live.update(&graph(size, &[])).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(
        bytes(&mut live, "rasterize", "image"),
        vec![0; 100 * 80 * 4]
    );

    let odd = json!({"size":[99.6, 0]});
    live.update(&graph(odd, &both)).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(
        live.results()["rasterize"]["image"]["texture"],
        json!({"width":100,"height":1})
    );
}

#[tokio::test]
async fn what_a_layer_leaves_out_has_its_usual_value() {
    let result = library(
        r#"
        const size = { width: 40, height: 40 }, turn = { x: [0, 2], y: [-2, 0], origin: [3, 4] };
        const line = d.polyline([[-10, -10], [10, 10], [10, 0]]), spot = d.ellipse({ width: 9, height: 9 });
        const fade = { gradient: "Linear", from: [-10, 0], to: [10, 0], stops: [[0, 1, 0, 0, 1], [1, 0, 0, 1, 1]] };
        const short = d.drawings.from([{ path: line, stroke: { paint: [1, 0, 0, 1], width: 4 } }, { path: spot, fill: fade }]);
        const long = { layers: [{ path: line, stroke: { ...plain, paint: [1, 0, 0, 1], width: 4 } },
            { path: spot, fill: fade }] };
        return [short, long].map(drawing =>
            [d.markup(drawing, size), Array.from(d.pixels([drawing], size)), d.bounds(drawing), d.layersOf(d.transformed(drawing, turn))]);"#,
    )
    .await;
    assert_eq!(result[0], result[1]);
}

struct Board {
    hand: Hand,
    middle: [f64; 2],
}

impl std::ops::Deref for Board {
    type Target = Hand;

    fn deref(&self) -> &Hand {
        &self.hand
    }
}

impl std::ops::DerefMut for Board {
    fn deref_mut(&mut self) -> &mut Hand {
        &mut self.hand
    }
}

impl Board {
    async fn new(kinds: &[&str], graph: Value, middle: [f64; 2]) -> Self {
        let mut engine =
            Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(2)).unwrap();
        for kind in kinds {
            if *kind == "paint" {
                crate::common::with_defaults(&mut engine, kind, json!({"path":{"contours":[]}}));
            } else if matches!(*kind, "point" | "points") {
                let (ty, value) = if *kind == "point" {
                    ("vector2", "[0, 0]")
                } else {
                    ("vector2[]", "[]")
                };
                engine.fixture(kind, format!("export default class {{ static test = 'fields value:{ty}; in value; out value:{ty}'; value = {value}; execute(row) {{ return row; }} }}")).unwrap();
            } else {
                engine.fixture(kind, library_node(kind)).unwrap();
            }
        }
        let hand = Hand::new(engine, serde_json::from_value(graph).unwrap());
        Self { hand, middle }
    }

    fn press(&mut self, row: usize, key: usize) -> Option<Value> {
        let face = self.face();
        let keys = controls(&face["card"]["face"]["children"][row], "press");
        let (name, _) = *keys.get(key)?;
        Some(self.act(name, json!({"gesture":"press","begin":true})))
    }

    fn pin(&mut self, i: usize, by: [f64; 2]) -> Value {
        let (name, at) = &self.grips("drag")[i];
        self.pull(name, *at, by)
    }

    fn draw(&mut self, [x, y]: [f64; 2], by: [f64; 2]) -> Value {
        let [left, top] = self.middle;
        let name = &self.grips("drag")[0].0;
        self.pull(name, [left + x * 0.22, top - y * 0.22], by)
    }

    fn pull(&mut self, name: &str, from: [f64; 2], by: [f64; 2]) -> Value {
        let pixels = |[x, y]: [f64; 2], part: f64| [0.22 * part * x, -0.22 * part * y];
        self.drag(name, from, &[pixels(by, 0.5), pixels(by, 1.)])
    }
}

const STILL: [f64; 2] = [0., 0.];

#[tokio::test]
async fn quick_presses_on_the_scale_of_a_board_all_count() {
    let graph = json!({"nodes":{"n":{"kind":"shape"}}});
    let mut hand = Board::new(&["shape"], graph, STILL).await;
    let face = hand.face();
    let keys = controls(&face["card"]["face"]["children"][0], "press");
    for index in [0, 0, 0, 1] {
        let edit = hand.act(keys[index].0, json!({"gesture":"press","begin":true}));
        assert_eq!(edit, json!({}));
    }
    let face = hand.face().to_string();
    assert!(face.contains(r#""text":"−1k""#), "{face}");
}

#[tokio::test]
async fn a_shape_follows_its_pins_and_the_other_end_of_a_line_stays() {
    let graph = json!({"nodes":{"n":{"kind":"shape"}}});
    let mut hand = Board::new(&["shape"], graph, STILL).await;
    assert_eq!(hand.pin(1, STILL), json!({}));
    let moved = hand.pin(1, [102., 48.]);
    assert_eq!(moved, json!({"position":[100, 50]}));
    let far = hand.pin(1, [9e3, 0.]);
    assert_eq!(far, json!({"position":[400, 50]}));
    assert!(!hand.face().to_string().contains(r#""1k""#));
    hand.set(json!({"position":[1500, 0]}));
    assert!(hand.face().to_string().contains(r#""1k""#));
    hand.set(json!({"position":[0, 0]}));
    let sized = hand.pin(0, [50., -25.]);
    assert_eq!(sized, json!({"width":500, "height":350}));
    let shut = hand.pin(0, [-900., 0.]);
    assert_eq!(shut, json!({"width":0}));

    let line = json!({"shape":"Line"});
    let ends = |hand: &Board| {
        let knots = hand.output("path")["contours"][0]["knots"].clone();
        json!([0, 1].map(|i| [knots[i][0].clone(), knots[i][1].clone()]))
    };
    let graph = json!({"nodes":{"n":{"kind":"shape","values":line}}});
    let mut hand = Board::new(&["shape"], graph, STILL).await;
    hand.pin(0, [-52., -23.]);
    assert_eq!(ends(&hand), json!([[-250, -175], [200, 150]]));
    hand.pin(0, [503., 0.]);
    assert_eq!(ends(&hand), json!([[255, -175], [200, 150]]));
    hand.set(json!({"position":[0,0],"width":400,"height":300}));
    hand.pin(1, [0., 7.7]);
    assert_eq!(ends(&hand), json!([[-200, -150], [200, 160]]));

    let graph = json!({"nodes":{
        "n":{"kind":"shape","inputs":{"width":"k.value"},"values":line},
        "k":{"kind":"fixed","values":{"value":600}}
    }});
    let mut hand = Board::new(&["shape", "fixed"], graph, STILL).await;
    hand.pin(1, [80., 40.]);
    assert_eq!(ends(&hand), json!([[-300, -150], [300, 190]]));

    let graph = json!({"nodes":{
        "n":{"kind":"shape","inputs":{"position":"k.value"},"values":line},
        "k":{"kind":"point","values":{"value":[10,10]}}
    }});
    let mut hand = Board::new(&["shape", "point"], graph, STILL).await;
    assert_eq!(ends(&hand), json!([[-190, -140], [210, 160]]));
    hand.pin(1, [40., 0.]);
    assert_eq!(ends(&hand), json!([[-230, -140], [250, 160]]));
}

#[tokio::test]
async fn an_ai_finds_the_way_to_a_longer_and_a_shorter_list_of_points() {
    let graph = json!({"nodes":{"n":{"kind":"path"}}});
    let mut hand = Board::new(&["path"], graph, [154., 99.]).await;
    let long = json!([
        [-300, -100],
        [-200, 60],
        [-100, 100],
        [0, -20],
        [100, -100],
        [300, 100]
    ]);
    hand.bring(
        "points",
        &json!([[-290, -90], [-100, 100], [100, -100], [300, 100]]),
    );
    hand.bring("points", &long);
    hand.bring("points", &json!([[-300, -100], [0, -20], [300, 100]]));
}

#[tokio::test]
async fn a_curve_is_drawn_bent_and_taken_apart_on_its_paper() {
    let graph = json!({"nodes":{"n":{"kind":"path"}}});
    let mut hand = Board::new(&["path"], graph, [154., 99.]).await;
    let start = json!([[-300, -100], [-100, 100], [100, -100], [300, 100]]);
    let knot = |hand: &Board, i: usize| -> [f64; 6] {
        serde_json::from_value(hand.output("path")["contours"][0]["knots"][i].clone()).unwrap()
    };

    let press = hand.draw([-295., -110.], STILL);
    assert_eq!(press, json!({}));
    let drag = hand.draw([-295., -110.], [52., 23.]);
    assert_eq!(
        drag,
        json!({"points":[[-250,-75],[-100,100],[100,-100],[300,100]]})
    );
    let grown = hand.draw([-600., 300.], [20., -40.]);
    assert_eq!(
        grown["points"],
        json!([
            [-580, 260],
            [-250, -75],
            [-100, 100],
            [100, -100],
            [300, 100]
        ])
    );
    hand.set(json!({"points":start,"bends":[]}));
    hand.draw([300., 100.], STILL);
    let grown = hand.draw([600., 0.], STILL);
    assert_eq!(grown["points"][4], json!([600, 0]));
    assert_eq!(grown["bends"], json!([null, null, null, null, null]));

    hand.set(json!({"points":start,"bends":[],"handles":[]}));
    let added = hand.draw(STILL, STILL);
    close(&added["points"][2], &json!([0, 0]), 0.1);
    assert_eq!(added["points"].as_array().unwrap().len(), 5);
    let corners = json!(["Sharp", "Sharp", "Sharp", "Sharp"]);
    hand.set(json!({"points":start,"bends":corners,"handles":[]}));
    let added = hand.draw([-200., 6.], STILL);
    close(&added["points"][1], &json!([-197, 3]), 0.1);
    assert_eq!(added["bends"][1], "Sharp");
    let grown = hand.draw([0., 300.], STILL);
    assert_eq!(grown["bends"].as_array().unwrap().len(), 6);
    assert_eq!(grown["bends"][2], "Sharp");
    let arch = json!({"points":[[-300,0],[300,0]],"bends":["Free","Smooth"],
        "handles":[[0,0,100,300],[-200,150,0,0]]});
    hand.set(arch.clone());
    let before = hand.output("path").clone();
    let added = hand.draw([-60., 168.], STILL);
    assert_eq!(added["bends"], json!(["Free", "Smooth", "Smooth"]));
    let after = hand.output("path");
    let drift = library(&format!(
        "const [a, b] = [{before}, {after}].map(path => d.ruler(path.contours[0]));
        return Array.from({{ length: 101 }}, (_, i) => {{
            const [p, q] = [a, b].map(ruler => ruler.at(ruler.length * i / 100).position);
            return hypot(p[0] - q[0], p[1] - q[1]);
        }}).reduce((a, b) => max(a, b));"
    ))
    .await;
    close(&drift, &json!(0), 0.1);

    hand.set(json!({"points":start,"bends":[],"handles":[]}));
    hand.draw([-100., 100.], STILL);
    let [x, y, ix, iy, ox, oy] = knot(&hand, 1);
    let bent = hand.draw([x + ox, y + oy], [30., 60.]);
    assert_eq!(bent["bends"], json!([null, "Smooth"]));
    assert_eq!(bent["handles"][0], Value::Null);
    let [nx, ny, nix, niy, nox, noy] = knot(&hand, 1);
    assert_eq!([nx, ny], [x, y]);
    assert!((nox - ox - 30.).abs() <= 2.5 && (noy - oy - 60.).abs() <= 2.5);
    assert!((nix * noy - niy * nox).abs() < 1e-6 && nix * nox + niy * noy < 0.);
    assert!((nix.hypot(niy) - ix.hypot(iy)).abs() < 1e-6);
    hand.set(json!({"bends":["Auto", "Free"]}));
    let [x, y, ix, iy, ox, oy] = knot(&hand, 1);
    hand.draw([x + ix, y + iy], [-50., 50.]);
    let [.., nix, niy, nox, noy] = knot(&hand, 1);
    assert!((nix - ix + 50.).abs() <= 2.5 && (niy - iy - 50.).abs() <= 2.5);
    assert_eq!([nox, noy], [ox, oy]);

    let square = json!([[-200, -200], [200, -200], [200, 200], [-200, 200]]);
    hand.set(json!({"points":square,"bends":corners,"handles":[],"ends":"Closed"}));
    let added = hand.draw([-400., 0.], STILL);
    assert_eq!(added["points"][4], json!([-400, 0]));
    hand.set(
        json!({"bends":["Sharp","Auto","Free","Sharp","Auto"],"handles":[null,null,[1,2,3,4]]}),
    );
    hand.draw([200., -200.], STILL);
    let removed = hand.press(2, 1).unwrap();
    assert_eq!(removed["bends"], json!(["Sharp", "Free", "Sharp", "Auto"]));
    assert_eq!(removed["handles"], json!([null, [1, 2, 3, 4], null, null]));
    for left in (0..4).rev() {
        let removed = hand.press(2, 1).unwrap();
        assert_eq!(removed["points"].as_array().unwrap().len(), left);
    }
    assert!(hand.press(2, 1).is_none());
    assert_eq!(hand.output("path"), &json!({"contours":[]}));
    let first = hand.draw([100., 50.], STILL);
    assert_eq!(first["points"], json!([[100, 50]]));

    hand.set(json!({"points":start,"bends":["Free"]}));
    hand.draw([100., -100.], STILL);
    let one = hand.press(1, 0).unwrap();
    assert_eq!(one, json!({"bends":["Free", null, "Sharp"]}));
    assert_eq!(hand.press(2, 0).unwrap(), json!({}));
    let all = hand.press(1, 0).unwrap();
    assert_eq!(all, json!({"bend":"Sharp","bends":[],"handles":[]}));
    assert_eq!(hand.press(2, 1).unwrap()["points"], json!([]));
}

#[tokio::test]
async fn a_cable_moves_the_points_of_a_curve_and_leaves_its_bends() {
    let points = json!([[-400, 0], [0, 200], [400, 0]]);
    let graph = json!({"nodes":{
        "n":{
            "kind":"path",
            "inputs":{"points":"list.value"},
            "values":{"bends":["Auto","Free"],"handles":[null,[-80,0,0,120]]}
        },
        "list":{"kind":"points","values":{"value":points}}
    }});
    let mut hand = Board::new(&["path", "points"], graph, [154., 99.]).await;
    let knots = hand.output("path")["contours"][0]["knots"].clone();
    assert_eq!(knots.as_array().unwrap().len(), 3);
    assert_eq!(knots[1], json!([0, 200, -80, 0, 0, 120]));

    let chosen = hand.draw([5., 195.], [60., 60.]);
    assert_eq!(chosen, json!({}));
    assert_eq!(hand.draw([0., -300.], STILL), json!({}));
    assert!(hand.press(2, 1).is_none());
    let bent = hand.draw([0., 320.], [50., 0.]);
    assert_eq!(bent["handles"][1], json!([-80, 0, 50, 120]));

    assert!(hand.face().to_string().contains(r#""text":"200""#));
}

#[tokio::test]
async fn paint_keeps_a_gradient_between_distant_rows_and_its_card_with_wrong_stops() {
    let mut engine =
        Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(2)).unwrap();
    for kind in ["paint", "fixed"] {
        engine.fixture(kind, library_node(kind)).unwrap();
    }
    let square = "import { polyline } from '@gemma/graphics';
        export default class { static test = 'out path:@graphics/shape.path'; execute() { return { path: polyline([[0, 0], [9, 0], [9, 9]], true) }; } }";
    engine.fixture("square", square).unwrap();
    let fills = json!({"fill0":[1, 0, 0, 1],"fill16":[0, 0, 1, 1]});
    let graph = json!({"nodes":{
        "n":{"kind":"paint","inputs":{"path":"square.path"},"values":fills},
        "square":{"kind":"square"},
        "list":{"kind":"fixed","values":{"value":[0, 0.5, 1]}}
    }});
    let mut hand = Hand::new(engine, serde_json::from_value(graph).unwrap());
    let fill = hand.output("drawing")["layers"][0]["fill"].clone();
    assert_eq!(fill["stops"], json!([[0, 1, 0, 0, 1], [1, 0, 0, 1, 1]]));

    hand.wire(&[["list", "value", "n", "stops"]]);
    assert!(hand.face()["card"].is_object(), "{}", hand.face());
}

#[tokio::test]
async fn a_gradient_is_set_on_the_picture() {
    let path = json!({"contours":[{"closed":true,"knots":[
        [-200,-150,0,0,0,0],[200,-150,0,0,0,0],[200,150,0,0,0,0],[-200,150,0,0,0,0]
    ]}]});
    let graph = json!({"nodes":{"n":{"kind":"paint","values":{
        "path":path,"fill0":[1, 0, 0, 1],"fill1":[0, 1, 0, 1],"fill2":[0, 0, 1, 1]
    }}}});
    let kinds = ["paint"];
    let sheet = [132., 77.];
    let mut hand = Board::new(&kinds, graph.clone(), sheet).await;
    let fill = |hand: &Board| hand.output("drawing")["layers"][0]["fill"].clone();
    assert_eq!(
        fill(&hand),
        json!({"gradient":"Linear","from":[-200,0],"to":[200,0],
            "stops":[[0,1,0,0,1],[0.5,0,1,0,1],[1,0,0,1,1]]})
    );
    let moved = hand.pin(2, [-100., 75.]);
    assert_eq!(moved, json!({"linear":[-1, 0, 0.5, 0.5]}));
    assert_eq!(fill(&hand)["to"], json!([100, 75]));
    let caught = hand.pin(2, [-94., 70.]);
    assert_eq!(caught, json!({"linear":[-1, 0, 0, 1]}));
    hand.set(json!({"linear":[-1, 0, 1, 0]}));
    let slid = hand.pin(1, [100., 60.]);
    assert_eq!(slid, json!({"handles":{"fill1":0.75}}));
    assert_eq!(fill(&hand)["stops"][1], json!([0.75, 0, 1, 0, 1]));
    let far = hand.pin(1, [900., 0.]);
    assert_eq!(far, json!({"handles":{"fill1":1}}));
    let off = hand.pin(2, [-100., 20.]);
    assert_eq!(off, json!({"handles":{"fill1":0.75}}));
    hand.set(json!({"handles":{"fill1":1}}));
    let out = hand.pin(2, [60., 0.]);
    assert_eq!(out, json!({"linear":[-1, 0, 1.3, 0]}));
    hand.set(json!({"linear":[-1, 0, 1, 0], "handles":{"fill1":0}}));
    let off = hand.pin(0, [100., 0.]);
    assert_eq!(off, json!({"handles":{"fill1":0.25}}));
    hand.set(json!({"linear":[0, 0, 0, 0]}));
    let apart = hand.pin(2, [100., 75.]);
    assert_eq!(apart, json!({"linear":[0, 0, 0.5, 0.5]}));
    hand.set(json!({"linear":[-1, 0, 1, 0], "handles":{"fill1":1}}));
    let mut radial = graph.clone();
    radial["nodes"]["n"]["values"]["gradient"] = json!("Radial");
    let mut hand = Board::new(&kinds, radial, sheet).await;
    let round = hand.pin(0, [-60., 30.]);
    assert_eq!(round, json!({"radial":[-0.3, 0.2, 0.7, 0.2]}));

    let mut flat = graph;
    flat["nodes"]["n"]["values"] = json!({"path":path,"fill0":[1, 0, 0, 1]});
    let mut hand = Board::new(&kinds, flat.clone(), sheet).await;
    assert_eq!(fill(&hand), json!([1, 0, 0, 1]));
    assert!(hand.grips("drag").is_empty());
    let contour = &mut flat["nodes"]["n"]["values"]["path"]["contours"][0];
    contour["closed"] = json!(false);
    contour["knots"].as_array_mut().unwrap().truncate(2);
    let hand = Board::new(&kinds, flat, sheet).await;
    assert_eq!(fill(&hand), Value::Null);
    let stroke = &hand.output("drawing")["layers"][0]["stroke"];
    assert_eq!(
        *stroke,
        json!({"paint":[0,0,0,1],"width":8,"offset":0,"dash":[],"cap":"Flat","join":"Sharp"})
    );
}

fn project() -> (tempfile::TempDir, Engine) {
    let folder = tempfile::tempdir_in("target").unwrap();
    let package = folder.path().join("node_modules/@gemma/graphics");
    fs::create_dir_all(&package).unwrap();
    for file in fs::read_dir("libraries/graphics").unwrap() {
        let file = file.unwrap();
        if file.path().is_file() {
            fs::copy(file.path(), package.join(file.file_name())).unwrap();
        }
    }
    let prelude = include_str!("../src/prelude.ts");
    let engine = Engine::in_project(folder.path(), prelude, None).unwrap();
    (folder, engine)
}

#[test]
fn custom_nodes_can_construct_measure_and_render_drawings() {
    let (_folder, mut engine) = project();
    let mut nodes = json!({});
    for (kind, source) in [
        ("wave", include_str!("fixtures/wave.js")),
        ("ruler", include_str!("fixtures/ruler.js")),
        ("moon", include_str!("fixtures/moon.js")),
    ] {
        engine.fixture(kind, source).unwrap();
        nodes[kind]["kind"] = kind.into();
    }
    let graph = graph(nodes);
    let mut live = engine.live(&graph).unwrap();
    live.refresh(&["wave".into(), "ruler".into(), "moon".into()])
        .unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    let knots = &live.results()["wave"]["path"]["contours"][0]["knots"];
    assert_eq!(knots.as_array().unwrap().len(), 9);
    close(
        &live.results()["ruler"]["result"],
        &json!([[[-150, -200], [30, 40]], [30, 40], [-0.8, 0.6]]),
        1e-9,
    );
    let image = bytes(&mut live, "moon", "image");
    let middle = 4 * (180 * 640 + 320);
    assert_eq!(image[middle..middle + 4], [230, 230, 204, 255]);
    assert_eq!(image[..4], [0; 4]);
}

#[test]
fn a_node_of_another_library_shows_a_path_on_the_board() {
    let (_folder, mut engine) = project();
    let source = r##"
        import { plate } from "@gemma/ui";
        import { ellipse } from "@gemma/graphics";
        import { plot, outline, view } from "@gemma/graphics/board.ts";
        export default class {
            static test = 'out path:@graphics/shape.path';
            execute() { return { path: ellipse({ width: 100, height: 100 }) }; }
            display(_, result) {
                const path = result?.path;
                const size = { width: 212, height: 110, square: 50 };
                const face = plot({ ...size, lines: p => outline(p, path, view(size), size, "#6db8ff") });
                return plate(face.ports({ output: "path" }));
            }
        };"##;
    engine.fixture("disc", source).unwrap();
    let graph = json!({"nodes":{"disc":{"kind":"disc"}}});
    let mut live = engine
        .live(&serde_json::from_value(graph).unwrap())
        .unwrap();
    let mut presenter = gemma::Presenter::default();
    let circle = "M128 55C";
    for (ready, drawn) in [(false, false), (true, true)] {
        if ready {
            live.advance_to(Duration::ZERO, 1).unwrap();
        }
        let show = live.prepare_preview(&["disc".into()], None, false);
        let face = show(&mut presenter).unwrap().displays["disc"].clone();
        assert_eq!(face["error"], Value::Null, "{face}");
        assert!(face.to_string().contains(r#""text":"100""#), "{face}");
        assert_eq!(face.to_string().contains(circle), drawn, "{face}");
    }
}
