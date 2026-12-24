mod common;

use common::library_node;
use gemma::{Engine, Values};
use serde_json::{Value, json};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
type Vec3 = [f64; 3];

fn values(value: Value) -> Values {
    serde_json::from_value(value).unwrap()
}
fn vec3(value: &Value) -> Vec3 {
    [0, 1, 2].map(|k| value[k].as_f64().unwrap())
}
#[track_caller]
fn close(a: Vec3, b: Vec3, tolerance: f64) {
    let near = (0..3).all(|k| (a[k] - b[k]).abs() <= tolerance);
    assert!(near, "got {a:?}, expected {b:?}");
}

const TOOLS: &str = r#"
    import * as d from "ROOT/libraries/graphics/index.js";
    import { transforms } from "@gemma/core";
    import { surfacePoints } from "ROOT/libraries/scene/surface.js";
    import mesh from "ROOT/libraries/scene/mesh.js";
    import { at, chain, locate, pieces, plan, pose, spread, still } from "ROOT/libraries/scene/attachment.js";
    import { net, unfold } from "ROOT/libraries/scene/unfolding.js";
    const { abs, floor, hypot, max, min } = Math;
    const solid = (settings = {}) => mesh.execute({
        inputs: { width: 1, height: 1, depth: 1, divisions: settings.shape === "Sphere" ? 32 : 4, ...settings }, config: { shape: "Box", ...settings },
    });
    let seed = 7;
    const random = (from = 0, to = 1) => from + (to - from) * (seed = seed * 16807 % 2147483647) / 2147483647;
    const far = (a, b) => hypot(...a.map((n, i) => n - b[i]));
    const dot = (a, b) => a.reduce((sum, n, i) => sum + n * b[i], 0);
    const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    const fill = (contours, paint = [1, 0, 0, 1]) => ({ layers: [{ path: { contours }, fill: paint }] });
    const disc = r => fill([d.ellipse({ width: 2 * r, height: 2 * r })]);
    const rings = ({ drawing }) => d.flatten(drawing.layers[0].path, 1e-6).map(({ points }) => points);
    const area = rings => rings.flatMap(points => points.map(([x, y], i) => {
        const [px, py] = points.at(i - 1);
        return (px * y - x * py) / 2;
    })).reduce((sum, n) => sum + n, 0);
    const covered = parts => parts.reduce((sum, piece) => sum + area(rings(piece)), 0);
    const around = (rings, [x, y]) => rings.reduce((count, points) => count + points.reduce((n, [x1, y1], i) => {
        const [x0, y0] = points.at(i - 1);
        if (y0 <= y === y1 <= y || x0 + (y - y0) / (y1 - y0) * (x1 - x0) <= x) return n;
        return n + (y1 > y0 ? 1 : -1);
    }, 0), 0);
    const attach = (faces, art, pin, { angle = 0, scale = 1 } = {}) =>
        pieces(faces, spread(faces, [art].flat(), locate(faces, pin), { angle, scale }));
    export default { outputs: { result: any() }, execute: () => ({ result: (() => { CODE })() }) };"#;

async fn library(code: &str) -> Value {
    let mut engine = Engine::new().unwrap();
    let source = TOOLS.replace("ROOT", ROOT).replace("CODE", code);
    engine.register("probe", source).await.unwrap();
    let none = Values::new();
    engine.execute("probe", &none, &none).unwrap()["result"].clone()
}

#[tokio::test]
async fn a_pin_walks_over_every_edge_and_back_without_a_step() {
    let result = library(
        r#"
        const step = 1e-6;
        let checked = 0, jump = 0, turn = 0, bend = 0, drift = 0;
        const beside = (faces, face, edge, t, out) => {
            const [u, v] = [[t, -out], [1 + out, t], [1 - t, 1 + out], [-out, 1 - t]][edge];
            return locate(faces, { face, u, v });
        };
        for (const settings of [{}, { width: 2, depth: 0.5 }, { shape: "Sphere" }, { shape: "Sphere", height: 1.6 }]) {
            const { mesh, faces } = solid(settings);
            for (const { id, corners, neighbors } of faces) for (const [edge, next] of neighbors.entries()) for (const t of [0, 0.2, 0.5, 0.9]) {
                const inside = beside(faces, id, edge, t, -step), beyond = beside(faces, id, edge, t, step);
                const back = beside(faces, next.face, next.edge, 1 - t, step);
                if (t && [inside.face, beyond.face, back.face].join() !== [id, next.face, id].join()) throw Error("another face");
                const [a, b, c] = [inside, beyond, back].map(spot => pose(mesh, spot, settings.shape ? 0 : 30));
                jump = max(jump, far(a.origin, b.origin), far(a.origin, c.origin));
                if (settings.shape) {
                    bend = max(bend, far(a.z, b.z));
                    if (t === 0.5) drift = max(drift, far(a.x, b.x));
                } else if (t) {
                    const [from, to] = [edge, (edge + 1) % 4].map(k => corners[k].position), length = far(from, to);
                    const along = to.map((n, k) => (n - from[k]) / length);
                    const ways = ({ x, z }) => [dot(x, along), dot(x, cross(along, z))];
                    turn = max(turn, far(ways(a), ways(b)));
                }
                checked++;
            }
        }
        const { faces } = solid({ width: 2, height: 0.7 }), rounds = [0, 1, -1, 25000].map(n => locate(faces, { face: 2, u: 0.3 + 3 * n, v: 0.6 }));
        const corner = locate(solid().faces, { face: 0, u: 1.5, v: 1.5 }), told = ({ face, u, v, turn }) => [face, u, v, ...turn];
        const box = solid(), pinned = pose(box.mesh, locate(box.faces, { face: 1, u: 1, v: 0.25 }), 90);
        return { checked, jump, turn, bend, drift, pinned, rounds: rounds.map(told), corner: told(corner) };"#,
    )
    .await;
    assert_eq!(result["checked"], 4 * 6 * 4 * 4);
    close(vec3(&result["pinned"]["origin"]), [0.5, -0.25, -0.5], 1e-6);
    close(vec3(&result["pinned"]["x"]), [0., 1., 0.], 1e-6);
    for (key, most) in [
        ("jump", 1e-5),
        ("turn", 1e-6),
        ("bend", 1e-4),
        ("drift", 0.03),
    ] {
        assert!(result[key].as_f64().unwrap() < most, "{key}: {result}");
    }
    for round in result["rounds"].as_array().unwrap() {
        for (found, expected) in round
            .as_array()
            .unwrap()
            .iter()
            .zip([2., 0.3, 0.6, 1., 0., 0., 1.])
        {
            let found = found.as_f64().unwrap();
            assert!((found - expected).abs() < 1e-6, "{result}");
        }
    }
    assert_eq!(result["corner"], json!([4, 0.5, 0.5, 0, 1, -1, 0]));
}

#[tokio::test]
async fn of_two_ways_around_a_corner_the_shorter_one_has_the_artwork() {
    let result = library(
        r#"
        let checked = 0, wrong = 0, pieced = 0;
        for (let round = 0; round < 60; round++) {
            const sides = round % 4 ? [0, 1, 2].map(() => random(0.2, 2.2)) : [1, 1, 1];
            const { faces } = solid({ width: sides[0], height: sides[1], depth: sides[2] }), { joints } = plan(faces);
            const place = () => [random(), random(), random() < 0.5 ? 0 : 1, 0.999999, 1e-7][round % 3 ? 0 : floor(random(0, 5))];
            const pin = { face: floor(random(0, 6)), u: place(), v: place() }, spot = locate(faces, pin);
            const r = random(0.1, 1.7) * max(...sides) * (round % 5 ? 0.6 : 2), eyes = faces.map(() => []);
            const visit = (face, map, seen) => {
                eyes[face].push(at(map, spot.point));
                for (const joint of joints[face]) if (!seen.includes(joint.face))
                    visit(joint.face, chain(joint.map, map), [...seen, joint.face]);
            };
            visit(spot.face, still, [spot.face]);
            const way = round % 2 ? 1 : -1, art = way > 0 ? disc(r) : fill(d.reverse(disc(r).layers[0].path).contours);
            const parts = attach(faces, art, pin, { angle: random(0, 360) }), known = new Map(parts.map(piece => [piece.face, rings(piece)]));
            pieced = max(pieced, parts.length);
            for (let i = 0; i < 300; i++) {
                const face = floor(random(0, 6)), p = faces[face].size.map(n => random(0, n)), away = min(...eyes[face].map(eye => far(eye, p)));
                if (abs(away - r) < 4e-4 * r) continue;
                checked++;
                if (around(known.get(face) ?? [], p) !== (away < r ? way : 0)) wrong++;
            }
        }
        return { checked, wrong, pieced };"#,
    )
    .await;
    assert!(result["checked"].as_u64().unwrap() > 17_000, "{result}");
    assert_eq!(result["wrong"], 0, "{result}");
    assert_eq!(result["pieced"], 6);
}

#[tokio::test]
async fn paper_shows_the_artwork_as_if_it_was_drawn_there() {
    let result = library(
        r#"
        const circle = r => d.ellipse({ width: 2 * r, height: 2 * r }), hole = r => d.reverse({ contours: [circle(r)] }).contours[0];
        const gradient = { gradient: "linear", from: [-40, 0], to: [40, 0], stops: [[0, 1, 0.4, 0.2, 1], [1, 0.1, 0.2, 0.9, 1]] };
        const art = [
            { layers: [{ path: { contours: [circle(40), hole(16)] }, fill: gradient }] },
            { layers: [{ path: { contours: [d.polygon({ width: 60, height: 60, sides: 3 })] }, fill: [0, 0.6, 0.3, 0.5],
                stroke: { paint: [0, 0, 0, 1], width: 5, offset: 3, dash: [14, 9], cap: "round", join: "round" } },
                { path: { contours: [d.polyline([[-28, -20], [-28, 26], [20, 26]])] }, fill: [1, 0, 1, 1],
                stroke: { paint: [0.2, 0.2, 0.9, 1], width: 4, offset: 0, dash: [], cap: "butt", join: "miter" } }] },
        ];
        const { faces } = solid(), unit = 100, size = { width: 400, height: 300, scale: 1 };
        const look = drawings => { const bytes = d.pixels(drawings, size); return Array.from(bytes, (n, i) => i % 4 === 3 ? n : n * bytes[i - i % 4 + 3] / 255); };
        const results = [];
        spread(faces, art, locate(faces, { face: 0, u: 0.5, v: 0.5 }), { angle: 0, scale: 1e-6 });
        for (const [u, v, angle, scale] of [[0.5, 0.5, 0, 1], [1, 0.5, 33, 1], [1.9, 0.45, 200, 1], [0.05, 0.55, 90, 1], [3, 0.5, 0, 1], [2.8, 0.5, 33, 1], [3.1, 0.52, -80, 0.8], [-1.05, 0.5, 10, 1.1], [1.1, 0.5, 20, -0.9]]) {
            const cuts = spread(faces, art, locate(faces, { face: 0, u, v }), { angle, scale: scale / unit });
            const paper = look([net(faces, cuts, { unit, bare: true })]), { x, y } = transforms.from({ rotation: angle, scale });
            const direct = look(art.flatMap(one => [-400, 0, 400].map(shift => d.transform(one, [...x, ...y, (u - 1) * unit + shift, (v - 0.5) * unit]))));
            let most = 0, sum = 0;
            paper.forEach((n, i) => { most = max(most, abs(n - direct[i])), sum += abs(n - direct[i]); });
            results.push([most, sum / direct.reduce((all, n) => all + n, 0)]);
        }
        return results;"#,
    )
    .await;
    for found in result.as_array().unwrap() {
        let [most, share] = [0, 1].map(|i| found[i].as_f64().unwrap());
        assert!(most <= 16. && share < 1e-3, "{result}");
    }
}

#[tokio::test]
async fn a_fold_leaves_a_dot_whole_on_paper_and_a_cut_parts_it() {
    let result = library(
        r#"
        const { mesh, faces } = solid({ width: 1.2, depth: 0.7 }), find = surfacePoints(mesh), { index } = plan(faces);
        const { places, folds, outlines, size } = unfold(faces), whole = [], parted = [];
        let gap = 0, lost = 0;
        for (const { id, neighbors } of faces) for (const [edge, next] of neighbors.entries()) {
            const [u, v] = [[0.5, 0], [1, 0.5], [0.5, 1], [0, 0.5]][edge], parts = attach(faces, disc(0.2), { face: id, u, v }, { angle: 10 });
            const ends = [[id, edge], [next.face, next.edge]].map(([face, side]) => {
                const piece = parts.find(piece => piece.face === face), [w, h] = piece.size;
                const on = rings(piece)[0].filter(([x, y]) => abs([y, w - x, h - y, x][side]) < 1e-9).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
                const outer = [on[0], on.at(-1)];
                return { solid: outer.map(([x, y]) => find(face, x / w, y / h).position), paper: outer.map(p => at(places[index.get(face)], p)) };
            });
            const apart = key => {
                const [[a, b], [c, e]] = ends.map(end => end[key]);
                return min(max(far(a, c), far(b, e)), max(far(a, e), far(b, c)));
            };
            gap = max(gap, apart("solid")), lost = max(lost, abs(covered(parts) - covered([{ drawing: disc(0.2) }])));
            (apart("paper") < 1e-9 ? whole : parted).push([id, next.face]);
        }
        const sheets = [100, 250, 100].map(unit => {
            const [paper, ...rest] = net(faces, [], { unit }).layers, [left, bottom, right, top] = d.bounds(paper.path);
            const dashes = rest.slice(0, -1).map(({ path, stroke }) => {
                const lengths = d.dash(path, stroke.dash, stroke.offset).contours.map(({ knots: [a, b] }) => far(a, b));
                return [path.contours.length, max(...lengths) / min(...lengths)];
            });
            return { size: [right - left, top - bottom].map(n => n / unit), dashes };
        });
        const dot = spread(faces, [disc(0.2)], locate(faces, { face: 0, u: 0.5, v: 0.5 }), { angle: 0, scale: 1 });
        const order = net(faces, dot, { unit: 100 }).layers.map(({ fill, stroke }) => stroke ? stroke.dash.length ? "fold" : "cut" : fill[1] ? "paper" : "dot");
        return { whole, parted: parted.length, folds: folds.length, outlines: outlines.map(points => [points.length, area([points])]), size, sheets, order, gap, lost };"#,
    )
    .await;
    assert_eq!(
        result["whole"],
        json!([
            [0, 5],
            [0, 1],
            [0, 4],
            [0, 3],
            [1, 2],
            [1, 0],
            [2, 1],
            [3, 0],
            [4, 0],
            [5, 0]
        ])
    );
    assert_eq!(result["parted"], 14);
    assert_eq!(result["folds"], 5);
    let [outline] = &result["outlines"].as_array().unwrap()[..] else {
        panic!("{result}")
    };
    assert_eq!(outline[0], 14);
    let paper = 2. * (1.2 + 0.7 + 1.2 * 0.7);
    assert!((outline[1].as_f64().unwrap() - paper).abs() < 1e-9);
    assert_eq!(
        result["order"],
        json!(["paper", "fold", "fold", "dot", "cut"])
    );
    let near = |found: &Value, expected: f64| {
        let found = found.as_f64().unwrap();
        assert!((found - expected).abs() < 1e-9, "{found} {expected}");
    };
    for (i, expected) in [2. * (1.2 + 0.7), 1. + 2. * 0.7].into_iter().enumerate() {
        near(&result["size"][i], expected);
        for sheet in result["sheets"].as_array().unwrap() {
            near(&sheet["size"][i], expected);
            assert_eq!(sheet["dashes"][i][0], [2, 3][i]);
            near(&sheet["dashes"][i][1], 1.);
        }
    }
    assert!(result["gap"].as_f64().unwrap() < 1e-6, "{result}");
    assert!(result["lost"].as_f64().unwrap() < 1e-6, "{result}");
}

#[tokio::test]
async fn open_edges_dents_and_loops_keep_to_the_surface() {
    let result = library(
        r#"
        const square = [[0, 0], [1, 0], [1, 1], [0, 1]], flat = ([u, v]) => ({ uv: [u, v], position: [u, v, 0] });

        const plane = solid({ shape: "Plane" }), gone = locate(plane.faces, { face: 0, u: 1.1, v: 0.5 });
        const rest = attach(plane.faces, disc(0.3), { face: 0, u: 1.1, v: 0.5 });

        const tube = [{ id: 0, name: "Tube", size: [4, 2], corners: square.map(flat), neighbors: [null, { face: 0, edge: 3 }, null, { face: 0, edge: 1 }] }];
        const around1 = [1.2375, 0.2375, -0.7625].map(u => locate(tube, { face: 0, u, v: 0.5 }).u);
        const joined = attach(tube, disc(0.5), { face: 0, u: 0.95, v: 0.5 });

        const bent = [{ id: 9, name: "Bracket", size: [2, 2], corners: [[0, 0], [1, 0], [1, 0.5], [0.5, 0.5], [0.5, 1], [0, 1]].map(flat), neighbors: Array(6).fill(null) }];
        const parts = attach(bent, disc(0.9), { face: 9, u: 0.25, v: 0.25 }), known = rings(parts[0]);
        let wrong = 0;
        for (let i = 0; i < 2000; i++) {
            const [x, y] = [random(0, 2), random(0, 2)], way = far([x, y], [0.5, 0.5]);
            if (abs(way - 0.9) < 1e-3) continue;
            if (around(known, [x, y]) !== (way < 0.9 && min(x, y) < 1 ? 1 : 0)) wrong++;
        }

        const inner = [[0.25, 0.25], [0.25, 0.75], [0.75, 0.75], [0.75, 0.25], [0.25, 0.25]];
        const frame = [{ id: 3, name: "Frame", size: [2, 2], corners: [...square, square[0], ...inner].map(flat),
            neighbors: Array.from({ length: 10 }, (_, edge) => edge === 4 || edge === 9 ? { face: 3, edge: 13 - edge } : null) }];
        const laid = attach(frame, disc(0.9), { face: 3, u: 0.25, v: 0.5 }).flatMap(rings);
        let missed = 0;
        for (let i = 0; i < 2000; i++) {
            const [x, y] = [random(0, 2), random(0, 2)], way = far([x, y], [0.5, 1]);
            if (abs(way - 0.9) < 1e-3) continue;
            if (around(laid, [x, y]) > 0 !== (way < 0.9 && max(abs(x - 1), abs(y - 1)) > 0.5)) missed++;
        }

        const five = [0, 1, 2, 3, 4].map(id => ({ id, name: "Square", size: [1, 1], corners: square.map(flat),
            neighbors: [{ face: (id + 4) % 5, edge: 3 }, null, null, { face: (id + 1) % 5, edge: 0 }] }));
        const { corners, folds, outlines, size } = unfold(five), middles = corners.map(points => [0, 1].map(k => points.reduce((sum, p) => sum + p[k] / 4, 0)));
        const room = min(...middles.flatMap((a, i) => middles.slice(i + 1).map(b => far(a, b))));

        const thin = [{ depth: 0 }, { width: 0 }, { width: 0, height: 0 }, { width: 0, height: 0, depth: 0 }].map(settings => {
            const { mesh, faces } = solid(settings), spot = locate(faces, { face: 1, u: 1.5, v: 0.5 });
            const { x, y, z, origin } = pose(mesh, spot, 15), sheet = net(faces, spread(faces, [disc(0.2)], spot, { angle: 15, scale: 1 }), { unit: 300 });
            return [spot.face, ...x, ...y, ...z, ...origin, ...sheet.layers.flatMap(({ path }) => d.bounds(path) ?? [])].every(Number.isFinite);
        });
        return {
            gone: [gone.lost, gone.u, pose(plane.mesh, gone, 0)], rest: [rest.length, covered(rest)],
            around: around1, joined: [joined.length, joined[0].drawing.layers.length, covered(joined) - covered([{ drawing: disc(0.5) }])],
            bent: [parts.length, parts[0].drawing.layers.length, wrong], missed, five: [folds.length, outlines.flat().length, size, room, area(outlines)], thin,
        };"#,
    )
    .await;
    assert_eq!(result["gone"], json!([true, 1.1, null]));
    let near = |found: &Value, expected: f64| {
        let found = found.as_f64().unwrap();
        assert!((found - expected).abs() < 1e-4, "{found} {expected}");
    };
    assert_eq!(result["rest"][0], 1);
    let (r, h) = (0.3_f64, 0.1_f64);
    near(
        &result["rest"][1],
        r * r * (h / r).acos() - h * (r * r - h * h).sqrt(),
    );
    for u in result["around"].as_array().unwrap() {
        near(u, 0.2375);
    }
    assert_eq!(result["joined"][0], 1);
    assert_eq!(result["joined"][1], 1);
    near(&result["joined"][2], 0.);
    assert_eq!(result["bent"], json!([1, 1, 0]));
    assert_eq!(result["missed"], 0);
    assert_eq!(result["five"][0], 3);
    assert_eq!(result["five"][1], 2 * 5 + 2 * 2);
    assert_eq!(result["five"][2], json!([3.25, 2]));
    near(&result["five"][3], 1.);
    near(&result["five"][4], 5.);
    assert_eq!(result["thin"], json!([true, true, true, true]));
}

#[tokio::test]
async fn a_missing_value_takes_along_only_what_needs_it() {
    let mut engine = Engine::new().unwrap();
    for kind in ["attach-to-surface", "mesh"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let none = Values::new();
    let faces = engine.execute("mesh", &none, &none).unwrap()["faces"].clone();
    let sticker = json!({"layers": [{"fill": [1,0,0,1], "path": {"contours": [
        {"closed": true, "knots": [[-9,-9,0,0,0,0],[9,-9,0,0,0,0],[0,9,0,0,0,0]]}]}}]});
    let mut run = |config: Value, inputs: Value| {
        let mut all = json!({"faces": faces, "drawing0": sticker});
        for (key, value) in inputs.as_object().unwrap() {
            all[key] = value.clone();
        }
        engine.execute("attach-to-surface", &values(config), &values(all))
    };
    let mut found = |config: Value, inputs: Value| {
        let result = run(config, inputs).unwrap();
        let count = |list: &Value| list.as_array().map(Vec::len);
        let layers = count(&result["net"]["layers"]);
        let placed = [&result["transform"], &result["position"]].map(|v| !v.is_null());
        (placed, count(&result["pieces"]), layers)
    };
    let flat = ([false, false], Some(1), Some(4));
    assert_eq!(found(json!({}), json!({})), flat);
    assert_eq!(found(json!({"sheet": "Clear"}), json!({})).2, Some(1));
    for key in ["faces", "face", "u", "v", "angle", "scale", "unit"] {
        let nothing = ([false, false], None, None);
        assert_eq!(found(json!({}), json!({key: null})), nothing, "{key}");
    }
    for face in [json!(6), json!(-1), json!(0.5)] {
        assert_eq!(found(json!({}), json!({"face": face})).2, None, "{face}");
    }
    let bare = ([false, false], Some(0), Some(3));
    assert_eq!(found(json!({}), json!({"drawing0": null})), bare);
    assert_eq!(found(json!({}), json!({"scale": 0})), bare);
    let second = json!({"drawing0": null, "drawing1": sticker});
    assert_eq!(found(json!({}), second), flat);
    for bad in [json!({"sheet": "Card"}), json!({"view": [0, 91]})] {
        assert!(run(bad.clone(), json!({})).is_err(), "{bad}");
    }
}
