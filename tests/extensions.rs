use gemma::{ArrayLength, Engine, Error, Graph, GraphError, MediaBuffer, Shape, Values};
use serde_json::json;
use std::time::Duration;

fn graph(ports: &[(&str, &str)]) -> Graph {
    let wires: Vec<_> = ports
        .iter()
        .map(|(p, q)| json!({"from":{"node":"s","port":p},"to":{"node":"t","port":q}}))
        .collect();
    serde_json::from_value(
        json!({"nodes":[{"id":"s","kind":"src"},{"id":"t","kind":"dst"}],"connections":wires}),
    )
    .unwrap()
}
async fn engine(src: &str, dst: &str) -> Engine {
    let mut e = Engine::new().unwrap();
    e.register("src", src).await.unwrap();
    e.register("dst", dst).await.unwrap();
    e
}

#[tokio::test]
async fn dimensions_bind_per_instance_and_reject_contradictions_before_execution() {
    let mut e = engine(
        "export default {outputs:()=>({a:vector(2),b:vector(3)}),execute:()=>({a:[1,2],b:[1,2,3]})}",
        include_str!("fixtures/add.js"),
    ).await;
    assert!(matches!(
        e.check(&graph(&[("a", "a"), ("b", "b")])),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
    let mut g = graph(&[("a", "a"), ("a", "b")]);
    let mut other = graph(&[("b", "a"), ("b", "b")]);
    other.nodes[1].id = "u".into();
    g.nodes.push(other.nodes.pop().unwrap());
    for mut w in other.connections {
        w.to.node = "u".into();
        g.connections.push(w);
    }
    let mut live = e.live(&g).unwrap();
    for (name, n) in [("t", 2), ("u", 3)] {
        assert!(matches!(live.interfaces()[name].outputs["sum"],
                Shape::Array { length: ArrayLength::Fixed(k), .. } if k == n));
    }
    live.refresh(&["t".into(), "u".into()]).unwrap();
    assert_eq!(live.results()["t"]["sum"], json!([2, 4]));
    assert_eq!(live.results()["u"]["sum"], json!([2, 4, 6]));
}

#[tokio::test]
async fn runtime_equality_rebinds_after_null_and_error_and_does_not_validate_input_elements() {
    let e = engine(
        r#"export default {
      outputs:()=>({a:vector(),b:vector()}),
      execute() {
        const n = performance.now();
        return {a:Array(n).fill(1),b:n===0?null:n===2?[]:Array(n).fill(2)};
      }
    }"#,
        include_str!("fixtures/add.js"),
    )
    .await;
    let mut g = graph(&[("a", "a"), ("b", "b")]);
    g.simulation_hz = 1000;
    let mut live = e.live(&g).unwrap();
    for expected in [json!(null), json!([3]), json!(false), json!([3, 3, 3])] {
        assert!(live.refresh(&["t".into()]).unwrap());
        if expected == false {
            assert!(
                live.errors()["t"].contains("dimension"),
                "{:?}",
                live.errors()
            );
        } else {
            assert_eq!(live.results()["t"]["sum"], expected);
        }
    }
    let mut e = engine(
        "export default {}",
        r#"const n=dimension();export default {
        inputs:()=>({a:vector(n),b:vector(n)}),outputs:()=>({x:number()}),execute:()=>({x:1})}"#,
    )
    .await;
    let mut inputs = Values::from([
        ("a".into(), json!(["unchecked"])),
        ("b".into(), json!([null])),
    ]);
    assert!(e.execute("dst", &Values::new(), &inputs).is_ok());
    inputs.insert("b".into(), json!([]));
    assert!(e.execute("dst", &Values::new(), &inputs).is_err());
}

#[tokio::test]
async fn dimensions_cross_nested_inputs_and_outputs_and_reject_ragged_rows() {
    let mut e = engine(
        r#"const n=dimension();export default {
        inputs:()=>({a:array(vector(n))}), outputs:()=>({x:vector(n)}), execute:()=>({x:[0]})}"#,
        r#"const n=dimension();export default {outputs:()=>({x:vector(n),y:vector(n)}),execute:()=>({x:[],y:[1]})}"#,
    ).await;
    for a in [json!([[1, 2]]), json!([[1], [2, 3]])] {
        assert!(
            e.execute("src", &Values::new(), &Values::from([("a".into(), a)]))
                .is_err()
        );
    }
    assert!(e.execute("dst", &Values::new(), &Values::new()).is_err());
    assert!(e.execute("src", &Values::new(), &Values::new()).is_ok());
}

#[tokio::test]
async fn packed_resources_use_immutable_handles_and_explicit_readback() {
    let mut e = engine(
        include_str!("fixtures/media.js"),
        r#"export default {
        inputs:()=>({image:texture(),sound:audio({channels:2}),points:mesh({position:vector(3)})}),
        outputs:({ shapes: {sound, image, points} })=>({sound,image,points}),
        execute({ inputs: {image,sound,points} }){
          if(!Object.isFrozen(image.texture)) throw Error("mutable");
          readBuffer(image).fill(0);
          if(texturePixels(image)[0][0][0]!==1 || readBuffer(sound)[3]!==-1 || readBuffer(points,"position")[3]!==1) throw Error("bad media");
          return {image,sound,points};
        }
    }"#,
    ).await;
    let g = graph(&[("image", "image"), ("sound", "sound"), ("points", "points")]);
    let mut plan = e.compile(&g).unwrap();
    let results = plan.run().unwrap();
    assert_eq!(results["s"], results["t"]);
    assert_eq!(results["t"]["points"]["vertices"], 2);
    assert_eq!(results["t"]["sound"]["audio"]["frames"], 2);
    assert_eq!(
        plan.read_buffer("t", "sound", None).unwrap(),
        MediaBuffer::F32(vec![0., 0.25, 0.5, -1.])
    );
    assert_eq!(
        plan.read_buffer("t", "image", None).unwrap(),
        MediaBuffer::Bytes(vec![255, 0, 0, 255, 0, 255, 0, 255])
    );
    assert!(plan.read_buffer("t", "points", Some("missing")).is_err());
    drop(plan);
    let mut live = e.live(&g).unwrap();
    let frame = live.render(&["t".into()]).unwrap();
    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
    assert_eq!(
        live.read_buffer("t", "points", Some("position")).unwrap(),
        MediaBuffer::F32(vec![0., 0., 0., 1., 0., 0.])
    );
    live.render(&[]).unwrap();
    assert!(live.read_buffer("t", "image", None).is_err());
}

#[tokio::test]
async fn incompatible_or_forged_resources_are_rejected() {
    for (port, spec) in [
        ("points", "mesh({position:vector(2)})"),
        ("sound", "audio({channels:1})"),
        ("image", "texture({format:'r8'})"),
    ] {
        let mut e = engine(
            include_str!("fixtures/media.js"),
            &format!("export default {{inputs:()=>({{v:{spec}}})}}"),
        )
        .await;
        assert!(e.check(&graph(&[(port, "v")])).is_err());
    }
    let mut e = Engine::new().unwrap();
    for (i, (spec, expr)) in [
        (
            "texture()",
            "{texture:{format:'rgba8',width:1,height:1},resourceId:1}",
        ),
        ("texture()", "createTexture({width:1,height:1},[1])"),
        (
            "texture()",
            "createTexture({format:'r32f',width:1,height:1},[1])",
        ),
        (
            "texture({format:'r32f'})",
            "createTexture({format:'r32f',width:1,height:1},[1,2])",
        ),
        (
            "texture({format:'r32f'})",
            "createTexture({format:'r32f',width:1,height:1},[NaN])",
        ),
        (
            "audio({channels:2})",
            "createAudio({channels:1,sampleRate:1},[0])",
        ),
        ("audio()", "createAudio({channels:2,sampleRate:1},[1])"),
        (
            "mesh({x:number()})",
            "createMesh({x:number(),y:number()},{x:[1,2],y:[0]})",
        ),
        ("mesh({x:number()})", "createMesh({x:number()},{x:[NaN]})"),
        (
            "mesh({x:vector(6)})",
            "createMesh({x:number()},{x:[1,2,3,4,5,6]})",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let kind = i.to_string();
        e.register(
            &kind,
            format!("export default {{outputs:()=>({{p:{spec}}}),execute:()=>({{p:{expr}}})}}"),
        )
        .await
        .unwrap();
        assert!(
            e.execute(&kind, &Values::new(), &Values::new()).is_err(),
            "{expr}"
        );
    }
}

#[tokio::test]
async fn texture_round_trip_preserves_pixels_and_runtime_extents() {
    let bytes = vec![0, 0, 255, 64, 255, 0, 0, 255];
    let mut e = engine(
        r#"export default {
            outputs: { pixels: array(array(vector(4))) },
            execute() {
                const texture = createTexture({ width: 1, height: 2 }, [0, 0, 255, 64, 255, 0, 0, 255]);
                const pixels = texturePixels(texture);
                if (![pixels, pixels[0], pixels[0][0]].every(Object.isFrozen)) throw Error("mutable pixels");
                return { pixels };
            }
        }"#,
        include_str!("fixtures/texture.js"),
    )
    .await;
    e.register(
        "read",
        r#"let size;
      export default {
        inputs:()=>({image:texture()}),
        outputs({ shapes: {image} }) {
          size=[image.texture.width,image.texture.height];
          return {size:vector(2),pixel:vector(4)};
        },
        execute:({ inputs: {image} })=>image ? {size,pixel:texturePixels(image)[0][0]} : null
      }"#,
    )
    .await
    .unwrap();
    let g = serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"src"},{"id":"t","kind":"dst"},{"id":"r","kind":"read"}],
        "connections":[{"from":{"node":"s","port":"pixels"},"to":{"node":"t","port":"pixels"}},
        {"from":{"node":"t","port":"image"},"to":{"node":"r","port":"image"}}]
    }))
    .unwrap();
    let mut live = e.live(&g).unwrap();
    live.refresh(&["r".into()]).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(live.results()["r"]["size"], json!([1, 2]));
    assert_eq!(live.results()["r"]["pixel"], json!([0, 0, 1, 64. / 255.]));
    assert_eq!(
        live.read_buffer("t", "image", None).unwrap(),
        MediaBuffer::Bytes(bytes)
    );
}

#[tokio::test]
async fn a_picture_on_demand_is_drawn_once_and_only_for_a_reader() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "waiting",
            r#"
            globalThis.drawn = [];
            const late = (name, draw) => createTexture({ width: 2, height: 1 }, () => { drawn.push(name); return draw(); });
            export default {
                outputs: { fine: texture(), either: union(audio(), texture()), short: texture(), flaky: texture(), depth: texture({ format: "r32f" }), invalid: texture({ format: "r32f" }) },
                execute() {
                    const fine = late("fine", () => globalThis.source = new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]));
                    return {
                        fine, either: fine,
                        short: late("short", () => new Uint8Array(4)),
                        depth: createTexture({ width: 2, height: 1, format: "r32f" }, () => new Float32Array([0.25, -8.5])),
                        invalid: createTexture({ width: 1, height: 1, format: "r32f" }, () => new Float32Array([Infinity])),
                        flaky: late("flaky", () => {
                            if (drawn.filter(name => name === "flaky").length < 2) throw Error("out of ink");
                            return new Uint8Array(8);
                        }),
                    };
                },
            }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "reader",
            r#"export default {
                inputs: { image: texture(), read: input(boolean(), false) }, outputs: { image: texture(), sum: number(), drawn: string() },
                execute({ inputs: { image, read } }) {
                    const sum = read ? readBuffer(image).reduce((sum, n) => sum + n, 0) : null;
                    if (read) globalThis.source.fill(0);
                    return { image, sum, drawn: drawn.join() };
                },
            }"#,
        )
        .await
        .unwrap();
    let graph = |port: &str, read: bool| -> Graph {
        serde_json::from_value(json!({
            "nodes":[{"id":"w","kind":"waiting"},{"id":"r","kind":"reader","config":{"read":read}}],
            "connections":[{"from":{"node":"w","port":port},"to":{"node":"r","port":"image"}}]
        }))
        .unwrap()
    };
    let mut live = engine.live(&graph("fine", false)).unwrap();
    let ids = ["w", "r"].map(String::from);
    live.refresh(&ids).unwrap();
    let results = live.results();
    assert_eq!(results["r"]["image"]["texture"]["width"], 2);
    assert_eq!(results["r"]["image"], results["w"]["fine"]);
    assert_eq!(results["r"]["drawn"], "");
    live.update(&graph("fine", true)).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["r"]["sum"], 36);
    for (node, port) in [("w", "fine"), ("r", "image"), ("w", "either")] {
        assert_eq!(
            live.read_buffer(node, port, None).unwrap(),
            MediaBuffer::Bytes(vec![1, 2, 3, 4, 5, 6, 7, 8])
        );
    }
    live.update(&graph("fine", false)).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["r"]["drawn"], "fine");

    assert_eq!(
        live.read_buffer("w", "depth", None).unwrap(),
        MediaBuffer::F32(vec![0.25, -8.5])
    );

    let error = live.read_buffer("w", "invalid", None).unwrap_err();
    assert!(error.to_string().contains("non-finite sample"), "{error}");
    let error = live.read_buffer("w", "short", None).unwrap_err();
    let expected = "texture: expected the function to return a Uint8Array of 8 samples";
    assert!(error.to_string().contains(expected), "{error}");
    let error = live.read_buffer("w", "flaky", None).unwrap_err();
    assert!(error.to_string().contains("out of ink"), "{error}");
    assert_eq!(
        live.read_buffer("w", "flaky", None).unwrap(),
        MediaBuffer::Bytes(vec![0; 8])
    );
    live.update(&graph("short", true)).unwrap();
    live.refresh(&ids).unwrap();
    assert!(live.errors()["r"].contains(expected), "{:?}", live.errors());
}

#[tokio::test]
async fn a_mesh_on_demand_is_built_once_and_only_for_a_reader() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "waiting",
            r#"
            globalThis.built = [];
            const late = (name, columns) => createMesh({ x: number(), at: vector(2) }, () => { built.push(name); return columns(); }, 2);
            export default {
                outputs: { fine: mesh({ x: number() }), either: union(audio(), mesh({ x: number() })), short: mesh({ x: number() }), missing: mesh({ x: number() }), invalid: mesh({ x: number() }) },
                execute() {
                    const fine = late("fine", () => ({ x: globalThis.source = new Float32Array([1, 2]), at: [3, 4, 5, 6] }));
                    return {
                        fine, either: fine,
                        short: late("short", () => ({ x: [1], at: [2, 3] })),
                        missing: late("missing", () => ({ x: [1, 2] })),
                        invalid: late("invalid", () => ({ x: new Float32Array([1, Infinity]), at: [3, 4, 5, 6] })),
                    };
                },
            }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "reader",
            r#"export default {
                inputs: { mesh: mesh({ x: number() }), read: input(boolean(), false) }, outputs: { mesh: mesh({ x: number() }), sum: number(), built: string() },
                execute({ inputs: { mesh, read } }) {
                    const sum = read ? readBuffer(mesh, "x").reduce((sum, n) => sum + n, 0) : null;
                    if (read) globalThis.source.fill(0);
                    return { mesh, sum, built: built.join() };
                },
            }"#,
        )
        .await
        .unwrap();
    let graph = |port: &str, read: bool| -> Graph {
        serde_json::from_value(json!({
            "nodes":[{"id":"w","kind":"waiting"},{"id":"r","kind":"reader","config":{"read":read}}],
            "connections":[{"from":{"node":"w","port":port},"to":{"node":"r","port":"mesh"}}]
        }))
        .unwrap()
    };
    let mut live = engine.live(&graph("fine", false)).unwrap();
    let ids = ["w", "r"].map(String::from);
    live.refresh(&ids).unwrap();
    let results = live.results();
    assert_eq!(results["r"]["mesh"]["vertices"], 2);
    assert_eq!(results["r"]["mesh"], results["w"]["fine"]);
    assert_eq!(results["r"]["built"], "");
    live.update(&graph("fine", true)).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["r"]["sum"], 3);
    for (node, port) in [("w", "fine"), ("r", "mesh"), ("w", "either")] {
        for (column, expected) in [("x", vec![1., 2.]), ("at", vec![3., 4., 5., 6.])] {
            let data = live.read_buffer(node, port, Some(column)).unwrap();
            assert_eq!(data, MediaBuffer::F32(expected));
        }
    }
    live.update(&graph("fine", false)).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["r"]["built"], "fine");

    for (port, expected) in [
        ("short", "inconsistent vertex count"),
        ("missing", "mesh: missing at"),
        ("invalid", "mesh.x: non-finite sample"),
    ] {
        let error = live.read_buffer("w", port, Some("x")).unwrap_err();
        assert!(error.to_string().contains(expected), "{port}: {error}");
    }
    let error = live.read_buffer("w", "fine", Some("y")).unwrap_err();
    assert!(error.to_string().contains("attribute name"), "{error}");
    live.update(&graph("short", true)).unwrap();
    live.refresh(&ids).unwrap();
    let error = &live.errors()["r"];
    assert!(error.contains("inconsistent vertex count"), "{error}");

    let source = "export default { outputs: { m: mesh({ x: number() }) }, execute: () => ({ m: createMesh({ x: number() }, () => ({ x: [1] })) }) }";
    let mut engine = Engine::new().unwrap();
    engine.register("unknown", source).await.unwrap();
    let none = Values::default();
    let error = engine.execute("unknown", &none, &none).unwrap_err();
    let expected = "vertices: invalid dimension undefined";
    assert!(error.to_string().contains(expected), "{error}");
}

#[tokio::test]
async fn a_mesh_of_another_mesh_never_has_to_catch_up_and_takes_up_room_in_a_delay() {
    let step = "globalThis.built = 0;
        export default {
            config: { vertices: 1 },
            inputs: { mesh: mesh({ x: number() }) }, outputs: { mesh: mesh({ x: number() }), built: number() },
            execute({ inputs: { mesh }, config: { vertices } }) {
                const tick = performance.now();
                const columns = () => { built++; return { x: mesh ? readBuffer(mesh, 'x').map(x => x + 1) : Array(vertices).fill(tick) }; };
                return { built, mesh: createMesh({ x: number() }, columns, mesh?.vertices ?? vertices) };
            },
        }";
    let wait = "export default {
        delay: 'wait', inputs: { value: any(), wait: input(number(), 0.001) },
        outputs: ({ shapes }) => ({ value: shapes.value }), execute: ({ forward }) => forward('value'),
    }";
    let mut engine = Engine::new().unwrap();
    engine.register("step", step).await.unwrap();
    engine.register("wait", wait).await.unwrap();
    let graph = |vertices: u32, wait: f64, path: &[&str]| -> Graph {
        let port = |id: &str| if id == "wait" { "value" } else { "mesh" };
        let end = |id: &str| json!({"node": id, "port": port(id)});
        let wire = |ids: &[&str]| json!({"from": end(ids[0]), "to": end(ids[1])});
        let wires: Vec<_> = path.windows(2).map(wire).collect();
        serde_json::from_value(json!({"simulation_hz":1000,"nodes":[
            {"id":"a","kind":"step","config":{"vertices":vertices}}, {"id":"b","kind":"step"},
            {"id":"wait","kind":"wait","config":{"wait":wait}}
        ],"connections":wires}))
        .unwrap()
    };
    let end = Duration::from_secs(10);
    let mut live = engine.live(&graph(1, 0.001, &["a", "wait", "a"])).unwrap();
    assert!(live.advance_to(end, usize::MAX).unwrap().reached);
    live.refresh_at(&["a".into()], end).unwrap();
    assert_eq!(live.results()["a"]["built"], 10_000);
    let last = live.read_buffer("a", "mesh", Some("x")).unwrap();
    assert_eq!(last, MediaBuffer::F32(vec![10_000.]));

    let mut fill = |path: &[&str]| {
        live.update(&graph(1_000_000, 0.9, path)).unwrap();
        live.reset().unwrap();
        live.advance_to(Duration::from_secs(1), usize::MAX)
    };
    let error = fill(&["a", "b", "wait"]).unwrap_err();
    assert!(error.to_string().contains("queue full at wait"), "{error}");
    assert!(fill(&["a", "wait"]).unwrap().reached);
}

#[tokio::test]
async fn dynamic_refinement_cannot_change_format_or_discard_equality() {
    for out in [
        "texture({format: d ? 'r8' : 'rgba8'})",
        "d ? vector() : vector(n)",
        "audio({channels:d ? 1 : 2})",
        "mesh({x:vector(d ? 3 : 2)})",
    ] {
        let mut e = engine(
            "export default {outputs:()=>({x:vector()}),execute:()=>({x:[1]})}",
            &format!(
                r#"const n=dimension(); export default {{
                inputs:()=>({{x:vector(n)}}),
                outputs({{ shapes: {{x}} }}) {{ const d=typeof x.length==="number";return {{v:{out}}}; }}
            }}"#
            ),
        )
        .await;
        let mut plan = e.compile(&graph(&[("x", "x")])).unwrap();
        assert!(plan.run().is_err(), "{out}");
    }
}

#[tokio::test]
async fn known_length_constrains_a_wildcard_wire_and_open_ports() {
    let mut e = engine(
        "export default {outputs:()=>({a:vector(),b:vector(3)}),execute:()=>({a:[1,2],b:null})}",
        include_str!("fixtures/add.js"),
    )
    .await;
    let mut plan = e.compile(&graph(&[("a", "a"), ("b", "b")])).unwrap();
    assert!(matches!(
        plan.interfaces()["t"].outputs["sum"],
        Shape::Array {
            length: ArrayLength::Fixed(3),
            ..
        }
    ));
    assert!(
        plan.run()
            .unwrap_err()
            .to_string()
            .contains("expected length 3")
    );
    drop(plan);
    let mut plan = e.compile(&graph(&[("b", "b")])).unwrap();
    assert!(matches!(
        plan.interfaces()["t"].outputs["sum"],
        Shape::Array {
            length: ArrayLength::Fixed(3),
            ..
        }
    ));
    assert!(plan.run().unwrap()["t"]["sum"].is_null());
}

#[tokio::test]
async fn constrained_union_uses_producers_branch_and_rechecks_late_bindings() {
    let mut e = engine(
        r#"export default {
          outputs:()=>({x:union(vector(2),vector(3)),y:vector(3)}),
          execute:()=>({x:[1,2],y:[1,2,3]})
        }"#,
        r#"const N=dimension(); export default {
          inputs:()=>({a:union(string(),vector(N)),b:vector(N)}),
          outputs:()=>({z:vector(N)}), execute:()=>({z:[0,0,0]})
        }"#,
    )
    .await;
    for ports in [[("x", "a"), ("y", "b")], [("x", "b"), ("y", "a")]] {
        assert!(matches!(
            e.check(&graph(&ports)),
            Err(Error::Graph(GraphError::Mismatch { .. }))
        ));
    }
    let mut plan = e.compile(&graph(&[("x", "a")])).unwrap();
    assert!(
        plan.run()
            .unwrap_err()
            .to_string()
            .contains("expected length 2")
    );
}

#[tokio::test]
async fn failed_runs_and_dropped_plans_release_readback() {
    let mut e = engine(
        include_str!("fixtures/media.js"),
        r#"export default {
      inputs:()=>({image:texture()}), execute(){throw Error("stop")}
    }"#,
    )
    .await;
    let mut plan = e.compile(&graph(&[("image", "image")])).unwrap();
    assert!(plan.run().is_err());
    assert!(plan.read_buffer("s", "image", None).is_err());
    drop(plan);
    let mut plan = e
        .compile(&Graph {
            nodes: graph(&[]).nodes[..1].to_vec(),
            ..Default::default()
        })
        .unwrap();
    plan.run().unwrap();
    assert!(plan.read_buffer("s", "image", None).is_ok());
    drop(plan);
    assert!(e.read_buffer("s", "image", None).is_err());
}

#[tokio::test]
async fn shared_texture_keeps_independent_union_witnesses() {
    let mut e = engine(
        r#"export default {
            outputs: () => ({ a: union(texture(), audio()), b: union(audio(), texture()) }),
            execute() {
                const image = createTexture({width: 1, height: 1}, new Uint8Array(4));
                return { a: image, b: image };
            }
        }"#,
        r#"const N = dimension();
        const media = union(audio(), texture({width: N}));
        export default {
            inputs: () => ({ a: media, b: media }),
            outputs: () => ({ sample: vector(N) }),
            execute: ({ inputs: {a, b} }) => ({ sample: [readBuffer(a)[0] + readBuffer(b)[0]] })
        }"#,
    )
    .await;
    let mut plan = e.compile(&graph(&[("a", "a"), ("b", "b")])).unwrap();
    let result = plan.run().unwrap();
    assert_eq!(result["s"]["a"], result["s"]["b"]);
    assert_eq!(result["t"]["sample"], json!([0]));
}

#[tokio::test]
async fn a_100_hz_graph_filters_full_rate_stereo_audio_in_one_block_per_tick() {
    let mut e = engine(
        r#"export default {
            stateful:true, outputs:{sound:audio()},
            execute({tick,simulationHz}) {
                const channels = 2, sampleRate = 48000;
                const samples = Float32Array.from({length:channels * sampleRate / simulationHz},
                    (_,i) => (i % 2 ? -1 : 1) * (i + tick) / 1024);
                return {sound:createAudio({channels,sampleRate},samples)};
            }
        }"#,
        r#"export default {
            stateful:true,inputs:{sound:audio()},outputs:{filtered:audio(),blocks:number()},
            execute({inputs:{sound},previous}) {
                const {channels,sampleRate} = sound.audio;
                const data = readBuffer(sound).map(x=>x*0.5);
                return {filtered:createAudio({channels,sampleRate},data),
                    blocks:(previous?.outputs.blocks ?? 0)+1};
            }
        }"#,
    )
    .await;
    let mut g = graph(&[("sound", "sound")]);
    g.simulation_hz = 100;
    let mut plan = e.compile(&g).unwrap();
    for tick in [0, 1, 5, 1] {
        let r = plan
            .run_at(std::time::Duration::from_millis(tick * 10))
            .unwrap();
        assert_eq!(r["t"]["blocks"], tick + 1);
        assert_eq!(
            r["t"]["filtered"]["audio"],
            json!({"channels":2,"sampleRate":48000,"frames":480})
        );
        let expected = (0..960)
            .map(|i| (if i % 2 == 0 { 1. } else { -1. }) * (i + tick) as f32 / 2048.)
            .collect();
        assert_eq!(
            plan.read_buffer("t", "filtered", None).unwrap(),
            MediaBuffer::F32(expected)
        );
    }
}
