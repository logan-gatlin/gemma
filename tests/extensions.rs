use crate::common::{every_ms, graph, wire, wired};
use crate::fixture::Fixture;
use gemma::{Engine, Graph, MediaBuffer, Values};
use serde_json::{Value, json};
use std::time::Duration;

fn pair(inputs: Value) -> Graph {
    graph(json!({"s":{"kind":"src"},"t":{"kind":"dst","inputs":inputs}}))
}

fn engine(src: &str, dst: &str) -> Engine {
    let mut e = Engine::new().unwrap();
    e.fixture("src", src).unwrap();
    e.fixture("dst", dst).unwrap();
    e
}

#[test]
fn media_records_expose_only_their_fields_and_keep_their_numbers() {
    let mut e = engine(
        include_str!("fixtures/media.js"),
        r#"export default class {
        static test = 'in image:texture depth:texture points:mesh(position:vector3); out image:texture depth:texture points:mesh(position:vector3)';
        execute([{ image, depth, points }]) {
          if (!Object.isFrozen(image) || Object.keys(image).join() !== "width,height") throw Error("bad record");
          image.data.slice().fill(0);
          if(image.data[0]!==255 || depth.data[3]!==-1 || points.position[3]!==1) throw Error("bad media");
          return [{image,depth,points}];
        }
    }"#,
    );
    let g = pair(json!({"image":"s.image","depth":"s.depth","points":"s.points"}));
    let mut plan = e.compile(&g).unwrap();
    let results = plan.run().unwrap();
    assert_eq!(results["s"], results["t"]);
    assert_eq!(results["t"]["points"][0]["vertices"], 3);
    assert_eq!(
        plan.read_buffer("t", "depth", Some("r32f")).unwrap(),
        MediaBuffer::F32(vec![0., 0.25, 0.5, -1.])
    );
    assert_eq!(
        plan.read_buffer("t", "image", None).unwrap(),
        MediaBuffer::Bytes(vec![255, 0, 0, 255, 0, 255, 0, 255])
    );
    assert!(plan.read_buffer("t", "points", Some("missing")).is_err());
    drop(plan);
    let mut live = e.live(&g).unwrap();
    live.refresh(&["t".into()]).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(
        live.read_buffer("t", "points", Some("position")).unwrap(),
        MediaBuffer::F32(vec![0., 0., 0., 1., 0., 0., 0., 1., 0.])
    );
    live.refresh(&[]).unwrap();
    assert!(live.read_buffer("t", "image", None).is_err());
}

#[test]
fn incompatible_media_records_are_rejected() {
    let flat = "export default class { static test = 'in v:mesh(position:vector2)'; }";
    let mut e = engine(include_str!("fixtures/media.js"), flat);
    assert!(e.check(&pair(json!({"v":"s.points"}))).is_err());
    let mut e = Engine::new().unwrap();
    for (i, (spec, expr)) in [
        ("texture", "{width:1,height:1,data:[1]}"),
        ("texture", "{width:1,height:1,data:new Uint8Array(2)}"),
        ("texture", "{width:1,height:1,data:Float32Array.of(NaN)}"),
        (
            "texture",
            "{width:1,height:1,data:Float16Array.of(0,1e6,0,1)}",
        ),
        ("mesh(position:vector3)", "{position:Array(9).fill(NaN)}"),
        (
            "mesh(position:vector3,x:number)",
            "{position:Array(9).fill(0),x:[1,2]}",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let kind = i.to_string();
        e.fixture(
            &kind,
            format!("export default class {{ static test = 'out p:{spec}'; execute() {{ return [{{ p: {expr} }}]; }} }}"),
        ).unwrap();
        assert!(
            e.execute(&kind, &Values::new(), &Values::new()).is_err(),
            "{expr}"
        );
    }
}

#[test]
fn plain_records_are_textures_meshes_and_long_lists() {
    const PORTS: &str = "colors:texture levels:texture light:texture depth:texture flow:texture late:texture mesh:mesh(position:vector3,color:vector4,0:number) places:points(position:vector3,scale?:number,name?:string) list:record(id:number)[] ink:color";
    let source = r#"export default class {
        static test = 'out PORTS';
        execute() {
            const of = data => ({ width: 2, height: 1, data });
            return [{
                colors: of(Uint8Array.of(1, 2, 3, 4, 5, 6, 7, 8)), levels: of(Uint8Array.of(9, 10)), light: of(Float16Array.of(2, 0, 0, 1, 0, 0.5, 0, 0.5)),
                depth: of(Float32Array.of(-1, 300)), flow: of(Float32Array.of(1, 2, 3, 4)), late: of(() => Uint8Array.of(11, 12)),
                mesh: { position: [0, 0, 0, 5, 0, 0, 0, 5, 0], color: Float64Array.of(1, 0, 0, 0, 1, 0, 0, 0, 1), 0: [4, 5, 6], box: [[0, 5], [0, 5], [0, 0]], more: 1 },
                ink: [1, 0.5, 0],
                places: { length: 2, position: [0, 0, 0, 50, 0, 0], scale: [1, null], name: [null, "b"], weight: [3, 4], label: { text: "A" }, tags: ["id"] },
                list: { length: 2, id: Uint8Array.of(7, 8), label: "B" },
            }];
        }
    }"#;
    let reader = r#"export default class {
        static test = 'in PORTS; out read:unknown';
        execute([{ mesh, places, list, ink, colors, levels, light, depth, flow, late }]) {
            const told = list => [list.constructor.name, ...Array.from(list, x => Number.isNaN(x) ? "gap" : x)];
            return [{ read: [
                ...[colors, levels, light, depth, flow, late].map(({ width, height, data }) => [width, height, ...told(data)]), told(mesh.position), told(mesh.color), told(mesh[0]), mesh.box,
                places.length, told(places.position), told(places.scale), told(places.name), list, mesh.more, places.label.text, places.tags, [...places.weight], list.label, ink,
            ] }];
        }
    }"#;
    let mut e = engine(
        &source.replace("PORTS", PORTS),
        &reader.replace("PORTS", PORTS),
    );
    let ports = [
        "colors", "levels", "light", "depth", "flow", "late", "mesh", "places", "list", "ink",
    ];
    let inputs = ports.map(|port| (port.to_owned(), format!("s.{port}").into()));
    let found = e
        .compile(&pair(Value::Object(inputs.into_iter().collect())))
        .unwrap()
        .run()
        .unwrap();
    assert_eq!(
        found["t"]["read"][0],
        json!([
            [2, 1, "Uint8Array", 1, 2, 3, 4, 5, 6, 7, 8],
            [2, 1, "Uint8Array", 9, 10],
            [2, 1, "Float16Array", 2, 0, 0, 1, 0, 0.5, 0, 0.5],
            [2, 1, "Float32Array", -1, 300],
            [2, 1, "Float32Array", 1, 2, 3, 4],
            [2, 1, "Uint8Array", 11, 12],
            ["Float32Array", 0, 0, 0, 5, 0, 0, 0, 5, 0],
            ["Float32Array", 1, 0, 0, 1, 0, 1, 0, 1, 0, 0, 1, 1],
            ["Float32Array", 4, 5, 6],
            [[0, 5], [0, 5], [0, 0]],
            2,
            ["Float64Array", 0, 0, 0, 50, 0, 0],
            ["Float64Array", 1, "gap"],
            ["Array", null, "b"],
            [{"id": 7}, {"id": 8}], 1, "A", ["id"], [3, 4], "B", [1, 0.5, 0, 1]
        ])
    );
}

#[test]
fn plain_records_count_in_records_and_lists_too() {
    const PORTS: &str = "page:record(picture:texture,rows:record(id:number)[],places:points(position:vector3)) several:texture[] long:mesh(position:vector3)[] either:number|texture";
    let source = r#"export default class {
        static test = 'out PORTS';
        execute() {
            const dot = level => ({ width: 1, height: 1, data: Uint8Array.of(level) });
            return [{
                page: { picture: dot(1), rows: { length: 100, id: Uint8Array.from({ length: 100 }, (_, i) => i) }, places: { length: 1, position: [1, 2, 3] } },
                several: [dot(2), { ...dot(3), more: 1 }], long: Array.from({ length: 70 }, (_, i) => ({ position: Array(9).fill(i) })), either: dot(4),
            }];
        }
    }"#;
    let reader = r#"export default class {
        static test = 'in PORTS; out read:unknown';
        execute(rows) { return rows.map(({ page, several, long, either }) => ({ read: [
            page.picture.data[0], page.rows.length, page.rows[99], [...page.places.position], several.map(({ data }) => data[0]), long.length, long[69].position[8], either.data[0], several[1].more,
        ] })); }
    }"#;
    let mut e = engine(
        &source.replace("PORTS", PORTS),
        &reader.replace("PORTS", PORTS),
    );
    let ports = ["page", "several", "long", "either"];
    let inputs = ports.map(|port| (port.to_owned(), format!("s.{port}").into()));
    let found = e
        .compile(&pair(Value::Object(inputs.into_iter().collect())))
        .unwrap()
        .run()
        .unwrap();
    assert_eq!(
        found["t"]["read"][0],
        json!([1, 100, {"id": 99}, [1, 2, 3], [2, 3], 70, 69, 4, 1])
    );
}

#[test]
fn a_copy_of_a_texture_is_that_texture_until_it_has_its_own_numbers() {
    const PORTS: &str = "same:texture named:texture either:record(width:number,height:number)|texture list:texture[] many:texture[] free:unknown own:texture";
    let source = r#"export default class {
        static test = 'out image:texture readable:texture';
        execute() { return [{ image: { width: 2, height: 1, data() { throw Error("Nobody asked for the numbers"); } }, readable: { width: 2, height: 1, data: Uint8Array.of(5, 6) } }]; }
    }"#;
    let copier = r#"export default class {
        static test = 'in image:texture readable:texture; out PORTS rows:unknown other:unknown extra:unknown';
        execute([{ image, readable }]) {
            const copy = { ...image }, copies = Array.from({ length: 70 }, () => ({ ...image }));
            return [{ same: copy, named: { ...image, name: "A" }, either: copy, list: [copy], many: copies, free: { picture: Object.freeze({ ...image }), other: { ...image, name: "B" } }, rows: copies, own: { ...image, data: Uint8Array.of(1, 2) },
                other: { ...image, data: Uint8Array.of(3, 4) }, extra: { ...readable, name: "A" } }];
        }
    }"#;
    let reader = r#"export default class {
        static test = 'in image:texture PORTS rows:unknown[] other:texture extra:texture; out read:unknown';
        execute(rows) { return rows.map(({ image, same, named, either, list, many, free, rows, own, other, extra }) => ({ read: [
            [same, named, either, list[0], many[69], free.picture, rows[69]].map(one => one === image), [own.width, own.height, ...own.data], [...other.data, ...extra.data], named.name, extra.name, free.other.name,
        ] })); }
    }"#;
    let mut e = engine(source, &reader.replace("PORTS", PORTS));
    e.fixture("copy", copier.replace("PORTS", PORTS)).unwrap();
    let ports = [
        "same", "named", "either", "list", "many", "free", "rows", "own", "other", "extra",
    ];
    let found = e
        .compile(&wired(
            json!({"s": {"kind": "src"}, "c": {"kind": "copy"}, "t": {"kind": "dst"}}),
            [
                wire(["s", "image", "c", "image"]),
                wire(["s", "readable", "c", "readable"]),
                wire(["s", "image", "t", "image"]),
            ]
            .into_iter()
            .chain(ports.map(|port| wire(["c", port, "t", port]))),
        ))
        .unwrap()
        .run()
        .unwrap();
    assert_eq!(
        found["t"]["read"][0],
        json!([
            [true, false, true, true, true, true, true],
            [2, 1, 1, 2],
            [3, 4, 5, 6],
            "A",
            "A",
            "B"
        ])
    );
}

#[test]
fn a_plain_record_that_fits_nothing_says_what_is_missing() {
    let mut e = Engine::new().unwrap();
    for (i, (kind, value, words)) in [
        (
            "texture",
            "{ width: 2, height: 1, data: [1, 2] }",
            "v[0].data: expected 8 or 2 numbers in a Uint8Array, 8 in a Float16Array, or 2 or 4 in a Float32Array",
        ),
        ("texture", "{ width: 1, height: 1, data: Uint8Array.of(1), bad() {} }", "v[0].bad: unexpected function"),
        ("mesh(position:vector3)", "{ position: [], bad() {} }", "v[0].bad: unexpected function"),
        ("points(position:vector3)", "{ length: 0, position: [], bad() {} }", "v[0].bad: unexpected function"),
        ("record(n:number)", "{ n: 0, bad() {} }", "v[0].bad: unexpected function"),
        ("record(layers:record(path:unknown,stroke:record(stroke,paint:color,width:number,dash:vector2))[])", "{ layers: [{ path: { contours: [] }, stroke: { paint: [1, 0, 0, 1], width: 3 } }] }", "missing dash. Use drawings.from()"),
        ("record(camera,position:vector3,target:vector3,up:vector3,lens:string)", "{ position: [1, 2, 3], target: [0, 0, 0], lens: 'Perspective' }", "missing up. Use cameras.from()"),
        ("record(material,tint:color,alpha:string)", "{ tint: [1, 1, 1, 1] }", "missing alpha. Use materials.from()"),
        ("record(light,color:color,intensity:number,cone:number)", "{ color: [1, 1, 1, 1], intensity: 1 }", "missing cone. Use lights.from()"),
        ("record(object,geometry:mesh(position:vector3,normal:vector3),placement:unknown)", "{ geometry: { position: [], normal: [] } }", "missing placement. Use objects.from()"),
        ("texture", "{ width: 2, height: 1 }", "expected a texture, { width, height, data }"),
        ("texture", "{ width: 1, height: 1, data: Float32Array.of(NaN) }", "expected numbers without NaN"),
        ("mesh(position:vector3)", "{ position: [0, 0, 0] }", "expected nine numbers for each triangle, but there are 3"),
        (
            "mesh(position:vector3)",
            "{ position: Array(9).fill(0), color: [0, 0, 1] }",
            "v[0].color: expected 9 or 12 numbers, 3 or 4 for each corner, but there are 3",
        ),
        ("points(position:vector3)", "{ length: 2, position: [0, 0, 0] }", "v[0].position: expected one flat list"),
        ("points(position:vector3)", "{ length: 1 }", "missing position"),
    ]
    .into_iter()
    .enumerate()
    {
        let node = i.to_string();
        let source = format!("export default class {{ static test = 'out v:{kind}'; execute() {{ return [{{ v: {value} }}]; }} }}");
        e.fixture(&node, source).unwrap();
        let error = e.execute(&node, &Values::new(), &Values::new()).unwrap_err().to_string();
        assert!(error.contains(words), "{value}: {error}");
    }
}

#[test]
fn a_reader_gets_the_real_size_and_the_pixels_of_a_picture() {
    let bytes = vec![0, 0, 255, 64, 255, 0, 0, 255];
    let e = engine(
        r#"export default class {
            static test = 'out image:texture';
            execute() { return [{ image: { width: 1, height: 2, data: new Uint8Array([0, 0, 255, 64, 255, 0, 0, 255]) } }]; }
        }"#,
        r#"export default class {
        static test = 'in image:texture; out size:vector2 pixel:vector4';
        execute(rows) { return rows.map(({ image }) => image ? {size:[image.width,image.height],pixel:Array.from(image.data.subarray(0,4))} : {size:null,pixel:null}); }
    }"#,
    );
    let g = serde_json::from_value(json!({"nodes":{
        "s":{"kind":"src"},
        "r":{"kind":"dst","inputs":{"image":"s.image"}}
    }}))
    .unwrap();
    let mut live = e.live(&g).unwrap();
    live.refresh(&["r".into()]).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(live.results()["r"]["size"][0], json!([1, 2]));
    assert_eq!(live.results()["r"]["pixel"][0], json!([0, 0, 255, 64]));
    assert_eq!(
        live.read_buffer("s", "image", None).unwrap(),
        MediaBuffer::Bytes(bytes)
    );
}

#[test]
fn a_picture_on_demand_is_drawn_once_and_only_for_a_reader() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "waiting",
            r#"
            globalThis.drawn = [];
            const late = (name, draw) => ({ width: 2, height: 1, data: () => { drawn.push(name); return draw(); } });
            export default class {
                static test = 'out fine:texture either:mesh(x:number)|texture short:texture itself:texture flaky:texture depth:texture invalid:texture';
                execute() {
                    const fine = late("fine", () => globalThis.source = new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]));
                    const itself = late("itself", () => itself);
                    return [{
                        fine, either: fine, itself,
                        short: late("short", () => new Uint8Array(4)),
                        depth: { width: 2, height: 1, data: () => new Float32Array([0.25, -8.5]) },
                        invalid: { width: 1, height: 1, data: () => new Float32Array([Infinity]) },
                        flaky: late("flaky", () => {
                            if (drawn.filter(name => name === "flaky").length < 2) throw Error("out of ink");
                            return new Uint8Array(8);
                        }),
                    }];
                }
            }"#,
        ).unwrap();
    engine
        .fixture(
            "reader",
            r#"export default class {
                read = false;
                static test = 'fields read:boolean; in image:texture read; out image:texture sum:number drawn:string';
                execute([{ image, read }]) {
                    const sum = read ? image.data.reduce((sum, n) => sum + n, 0) : null;
                    if (read) globalThis.source.fill(0);
                    return [{ image, sum, drawn: drawn.join() }];
                }
            }"#,
        ).unwrap();
    let graph = |port: &str, read: bool| {
        graph(json!({
            "w":{"kind":"waiting"},
            "r":{"kind":"reader","inputs":{"image":format!("w.{port}")},"values":{"read":read}}
        }))
    };
    let mut live = engine.live(&graph("fine", false)).unwrap();
    let ids = ["w", "r"].map(String::from);
    live.refresh(&ids).unwrap();
    let results = live.results();
    assert_eq!(results["r"]["image"][0]["texture"]["width"], 2);
    assert_eq!(results["r"]["image"][0], results["w"]["fine"][0]);
    assert_eq!(results["r"]["drawn"][0], "");
    live.update(&graph("fine", true)).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["r"]["sum"][0], 36);
    for (node, port) in [("w", "fine"), ("r", "image"), ("w", "either")] {
        assert_eq!(
            live.read_buffer(node, port, None).unwrap(),
            MediaBuffer::Bytes(vec![1, 2, 3, 4, 5, 6, 7, 8])
        );
    }
    live.update(&graph("fine", false)).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["r"]["drawn"][0], "fine");

    assert_eq!(
        live.read_buffer("w", "depth", Some("r32f")).unwrap(),
        MediaBuffer::F32(vec![0.25, -8.5])
    );

    let error = live.read_buffer("w", "invalid", Some("r32f")).unwrap_err();
    assert!(
        error.to_string().contains("without NaN and Infinity"),
        "{error}"
    );
    let expected = "expected 8 or 2 numbers in a Uint8Array";
    for port in ["short", "itself"] {
        let error = live.read_buffer("w", port, None).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
    for _ in 0..2 {
        let error = live.read_buffer("w", "flaky", None).unwrap_err();
        assert!(error.to_string().contains("out of ink"), "{error}");
    }
    live.update(&graph("short", true)).unwrap();
    live.refresh(&ids).unwrap();
    assert!(live.errors()["w"].contains(expected), "{:?}", live.errors());
    assert!(!live.errors().contains_key("r"));
}

#[test]
fn a_remembered_mesh_that_can_be_built_later_holds_only_what_it_needs() {
    let mut engine = Engine::new().unwrap();
    let late = "import { number } from '@gemma/core/internal.ts';
        const late = (name, more) => globalThis[Symbol.for('gemma.media')].lateMesh({ x: number() }, () => { (globalThis.built ??= []).push(name); return { x: [1] }; }, 1, more);";
    let base = "export default class { static test = 'out mesh:mesh(x:number)'; execute() { return [{ mesh: late('base') }]; } }";
    let keeper = "export default class {
        static test = 'in base:mesh(x:number); out mesh:mesh(x:number) built:string';
        execute([{ base }]) { performance.now();
            const own = late('own');
            return [{ mesh: late('copies', { outlives: () => [own, base] }), built: (globalThis.built ?? []).join() }];
        }
    }";
    for (name, source) in [("base", base), ("keeper", keeper)] {
        engine.fixture(name, format!("{late}\n{source}")).unwrap();
    }
    let graph = json!({"nodes":{
        "b":{"kind":"base"},
        "k":{"kind":"keeper","inputs":{"base":"b.mesh"}}
    }});
    let mut live = engine
        .live(&serde_json::from_value(graph).unwrap())
        .unwrap();
    for _ in 0..3 {
        live.step().unwrap();
        live.refresh(&["k".into()]).unwrap();
    }
    let built = live.results()["k"]["built"][0].clone();
    let built = built.as_str().unwrap();
    assert!(!built.contains("base"), "{built}");
    let data = live.read_buffer("k", "mesh", Some("x")).unwrap();
    assert_eq!(data, MediaBuffer::F32(vec![1.]));
}

#[test]
fn a_mesh_on_demand_is_built_once_and_only_for_a_reader() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "waiting",
            r#"
            import { number, vector } from '@gemma/core/internal.ts';
            globalThis.built = [];
            const late = (name, columns) => globalThis[Symbol.for('gemma.media')].lateMesh({ x: number(), at: vector(2) }, () => { built.push(name); return columns(); }, 2);
            export default class {
                static test = 'out fine:mesh(x:number) either:texture|mesh(x:number) short:mesh(x:number) missing:mesh(x:number) invalid:mesh(x:number)';
                execute() {
                    const fine = late("fine", () => ({ x: globalThis.source = new Float32Array([1, 2]), at: [3, 4, 5, 6] }));
                    return [{
                        fine, either: fine,
                        short: late("short", () => ({ x: [1], at: [2, 3] })),
                        missing: late("missing", () => ({ x: [1, 2] })),
                        invalid: late("invalid", () => ({ x: new Float32Array([1, Infinity]), at: [3, 4, 5, 6] })),
                    }];
                }
            }"#,
        ).unwrap();
    engine
        .fixture(
            "reader",
            r#"export default class {
                read = false;
                static test = 'fields read:boolean; in mesh:mesh(x:number) read; out mesh:mesh(x:number) sum:number built:string';
                execute([{ mesh, read }]) {
                    const sum = read ? mesh.x.reduce((sum, n) => sum + n, 0) : null;
                    if (read) globalThis.source.fill(0);
                    return [{ mesh, sum, built: built.join() }];
                }
            }"#,
        ).unwrap();
    let graph = |port: &str, read: bool| {
        graph(json!({
            "w":{"kind":"waiting"},
            "r":{"kind":"reader","inputs":{"mesh":format!("w.{port}")},"values":{"read":read}}
        }))
    };
    let mut live = engine.live(&graph("fine", false)).unwrap();
    let ids = ["w", "r"].map(String::from);
    live.refresh(&ids).unwrap();
    let results = live.results();
    assert_eq!(results["r"]["mesh"][0]["vertices"], 2);
    assert_eq!(results["r"]["mesh"][0], results["w"]["fine"][0]);
    assert_eq!(results["r"]["built"][0], "");
    live.update(&graph("fine", true)).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["r"]["sum"][0], 3);
    for (node, port) in [("w", "fine"), ("r", "mesh"), ("w", "either")] {
        for (column, expected) in [("x", vec![1., 2.]), ("at", vec![3., 4., 5., 6.])] {
            let data = live.read_buffer(node, port, Some(column)).unwrap();
            assert_eq!(data, MediaBuffer::F32(expected));
        }
    }
    live.update(&graph("fine", false)).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["r"]["built"][0], "fine");

    for (port, expected) in [
        ("short", "inconsistent vertex count"),
        ("missing", "mesh: missing at"),
        ("invalid", "mesh.x: expected numbers without NaN"),
    ] {
        let error = live.read_buffer("w", port, Some("x")).unwrap_err();
        assert!(error.to_string().contains(expected), "{port}: {error}");
    }
    let error = live.read_buffer("w", "fine", Some("y")).unwrap_err();
    assert!(error.to_string().contains("attribute name"), "{error}");
    live.update(&graph("short", true)).unwrap();
    live.refresh(&ids).unwrap();
    let error = &live.errors()["w"];
    assert!(error.contains("inconsistent vertex count"), "{error}");
    assert!(!live.errors().contains_key("r"));

    let source = "import { number } from '@gemma/core/internal.ts';
        export default class { static test = 'out m:mesh(x:number)'; execute() { return [{ m: globalThis[Symbol.for('gemma.media')].lateMesh({ x: number() }, () => ({ x: [1] })) }]; } }";
    let mut engine = Engine::new().unwrap();
    engine.fixture("unknown", source).unwrap();
    let none = Values::default();
    let error = engine.execute("unknown", &none, &none).unwrap_err();
    let expected = "vertices: invalid dimension undefined";
    assert!(error.to_string().contains(expected), "{error}");
}

#[test]
fn a_mesh_of_another_mesh_never_has_to_catch_up() {
    let step = "import { number } from '@gemma/core/internal.ts';
        globalThis.built = 0;
        export default class {
            static test = 'in mesh:mesh(x:number); out mesh:mesh(x:number) built:number';
            execute([{ mesh }]) {
                const columns = () => { built++; return { x: mesh ? mesh.x.map(x => x + 1) : [0] }; };
                return [{ built, mesh: globalThis[Symbol.for('gemma.media')].lateMesh({ x: number() }, columns, 1) }];
            }
        }";
    let mut engine = Engine::new().unwrap();
    engine.fixture("step", step).unwrap();
    let graph = every_ms(json!({"a":{"kind":"step","inputs":{"mesh":"a.mesh"}}}));
    let end = Duration::from_secs(10);
    let mut live = engine.live(&graph).unwrap();
    assert!(live.advance_to(end, usize::MAX).unwrap().reached);
    live.refresh_at(&["a".into()], end).unwrap();
    assert_eq!(live.results()["a"]["built"][0], 10_000);
    let last = live.read_buffer("a", "mesh", Some("x")).unwrap();
    assert_eq!(last, MediaBuffer::F32(vec![10_000.]));
}

#[test]
fn failed_runs_and_dropped_plans_release_readback() {
    let mut e = engine(
        include_str!("fixtures/media.js"),
        r#"export default class {
      static test = 'in image:texture';
      execute() {throw Error("stop")}
  }"#,
    );
    let mut plan = e.compile(&pair(json!({"image":"s.image"}))).unwrap();
    assert!(plan.run().is_err());
    assert!(plan.read_buffer("s", "image", None).is_err());
    drop(plan);
    let mut plan = e.compile(&graph(json!({"s":{"kind":"src"}}))).unwrap();
    plan.run().unwrap();
    assert!(plan.read_buffer("s", "image", None).is_ok());
    drop(plan);
    assert!(e.read_buffer("s", "image", None).is_err());
}

#[test]
fn one_picture_fits_two_unions() {
    let mut e = engine(
        r#"export default class {
            static test = 'out a:texture|mesh(x:number) b:mesh(x:number)|texture';
            execute() {
                const image = { width: 1, height: 1, data: new Uint8Array(4) };
                return [{ a: image, b: image }];
            }
        }"#,
        r#"export default class {
            static test = 'in a:mesh(x:number)|texture b:mesh(x:number)|texture; out sample:vector1';
            execute(rows) { return rows.map(({ a, b }) => ({ sample: [a.data[0] + b.data[0]] })); }
        }"#,
    );
    let mut plan = e.compile(&pair(json!({"a":"s.a","b":"s.b"}))).unwrap();
    let result = plan.run().unwrap();
    assert_eq!(result["s"]["a"][0], result["s"]["b"][0]);
    assert_eq!(result["t"]["sample"][0], json!([0]));
}

#[test]
fn what_only_travels_on_cables_is_no_value_to_type() {
    let mut e = Engine::new().unwrap();
    let source = "export default class { shape = { position: Array(9).fill(0) }; static test = 'fields shape:mesh(position:vector3); in shape'; }";
    let error = e.fixture("typed", source).unwrap_err().to_string();
    assert!(error.contains("only travels on cables"), "{error}");
}
