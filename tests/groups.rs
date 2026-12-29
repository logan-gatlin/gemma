use crate::{
    common::{graph, library_node, wire, wired},
    patience::until,
};
use gemma::{
    Endpoint, Engine, Error, Graph, GraphError, Interfaces, LiveGraph, NodeGroup, Role, Shape,
    Share,
};
use serde_json::{Value, json};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

const SUM: &str = "export default {
    inputs: { in: () => input(optional(number()), null) }, outputs: { total: number() },
    execute: ({ in: wires }) => ({ total: Object.values(wires).reduce((a, b) => a + (b ?? 0), 0) }),
}";
const LOUD: &str = "export default {
    inputs: { text: string() }, outputs: { text: string() },
    execute: ({ text }) => ({ text: (text ?? 'nothing').toUpperCase() }),
}";

const ABOVE: &str = "export default {
    inputs: { a: number(), b: number() }, outputs: { result: boolean() },
    execute: ({ a, b }) => ({ result: a > b }),
}";

const COUNT: &str = "export default {
    inputs: { list: array(union(number(), string())) }, outputs: { count: number() },
    execute: ({ list }) => ({ count: list.length }),
}";

const SENDER: &str = "import { write } from '@gemma/core'; export default { settings: { transmits: setting(string()) }, inputs: { value: union(any(), array(any())) }, outputs: {},
    execute({ transmits, value }) { if (transmits) write(transmits, value); },
}";
const RECEIVER: &str = "import { read } from '@gemma/core'; export default { settings: { receives: setting(string()) }, outputs: { value: any() },
    execute: ({ receives }) => ({ value: receives ? read(receives) : null }),
}";

fn engine() -> Engine {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        ("sum", SUM.to_owned()),
        ("loud", LOUD.to_owned()),
        ("relay", library_node("relay")),
        ("fixed", library_node("fixed")),
        ("now", library_node("now")),
        ("tally", library_node("tally")),
        ("delay", library_node("delay")),
        (gemma::TRANSMITTER, SENDER.to_owned()),
        (gemma::RECEIVER, RECEIVER.to_owned()),
        ("above", ABOVE.to_owned()),
        ("count", COUNT.to_owned()),
    ] {
        engine.register_at(kind, &source, None).unwrap();
    }
    engine
}

#[test]
fn a_setting_makes_no_channel_by_its_name_alone() {
    let mut engine = Engine::new().unwrap();
    let node = "export default { settings: { receives: setting(number(), 3) }, }";
    engine.register_at("board", node, None).unwrap();
}

fn group(id: &str, members: &[&str], inputs: &[&str], outputs: &[&str]) -> NodeGroup {
    let [members, inputs, outputs] =
        [members, inputs, outputs].map(|names| names.iter().map(ToString::to_string).collect());
    NodeGroup {
        paper: 0,
        independent: false,
        identity: None,
        origin: None,
        variants: None,
        id: id.into(),
        name: id.into(),
        members,
        inputs,
        outputs,
    }
}

fn port(node: &str, port: &str) -> Endpoint {
    Endpoint {
        node: node.into(),
        port: port.into(),
    }
}

fn around(graph: &Graph, nodes: &Interfaces) -> Interfaces {
    graph.interfaces(&graph.routes().unwrap(), nodes)
}

fn number(value: f64) -> Value {
    json!({"value": value})
}

fn nested() -> Graph {
    graph(json!({
        "a":{"kind":"fixed","settings":number(2.)},
        "b":{"kind":"fixed","settings":number(30.)},
        "g":{
            "inputs":{"x":"a.value","y":"b.value"},
            "outputs":{"twice":"h.twice","past":"h.past"},
            "nodes":{
                "sum":{"kind":"sum","inputs":{"in0":"in.x","in1":"in.y"}},
                "h":{
                    "inputs":{"total":"sum.total","past":"in.x"},
                    "outputs":{"twice":"twice.total","past":"in.past"},
                    "nodes":{"twice":{"kind":"sum","inputs":{"in0":"in.total","in1":"in.total"}}}
                }
            }
        },
        "end":{"kind":"relay","inputs":{"value":"g.twice"}}
    }))
}

#[tokio::test]
async fn cables_run_through_groups_as_if_they_were_not_there() {
    let mut engine = engine();
    let flat = graph(json!({
        "a":{"kind":"fixed","settings":number(2.)},
        "b":{"kind":"fixed","settings":number(30.)},
        "sum":{"kind":"sum","inputs":{"in0":"a.value","in1":"b.value"}},
        "twice":{"kind":"sum","inputs":{"in0":"sum.total","in1":"sum.total"}},
        "end":{"kind":"relay","inputs":{"value":"twice.total"}}
    }));
    let grouped = nested();
    let interfaces = engine.check(&flat).unwrap();
    assert_eq!(engine.check(&grouped).unwrap(), interfaces);
    let results = engine.compile(&flat).unwrap().run().unwrap();
    assert_eq!(results["end"]["value"], 64);
    assert_eq!(engine.compile(&grouped).unwrap().run().unwrap(), results);

    let mut air = nested();
    let waves = json!({
        "first":{"kind":gemma::RECEIVER,"settings":{"receives":"channel:sum"}},
        "second":{"kind":gemma::RECEIVER,"settings":{"receives":"channel:sum"}},
        "late":{"kind":gemma::TRANSMITTER,"settings":{"transmits":"channel:sum"}},
        "tower":{"kind":gemma::TRANSMITTER,"settings":{"transmits":"channel:sum"}}
    });
    air.nodes.splice(0..0, graph(waves).nodes);
    air.groups[0].members.push("tower".into());
    air.groups[1].members.push("first".into());
    air.connections
        .retain(|wire| !["twice", "end"].contains(&&*wire.to.node));
    let wires = [
        ["sum", "total", "tower", "value"],
        ["a", "value", "late", "value"],
        ["first", "value", "twice", "in0"],
        ["first", "value", "twice", "in1"],
        ["second", "value", "end", "value"],
    ];
    air.connections.extend(wires.map(wire));
    let mut plan = engine.compile(&air).unwrap();
    let sent = plan.run().unwrap();
    assert_eq!(sent["second"]["value"], 2);
    let sent = plan.run_at(ms(20)).unwrap();
    drop(plan);
    assert_eq!(sent["twice"], results["twice"]);
    assert_eq!(sent["end"]["value"], 32);
    for receiver in ["first", "second"] {
        let source = air.routes().unwrap();
        let source = source.source(&port(receiver, "value")).cloned();
        assert_eq!(source, Some(port(receiver, "value")));
    }
    for sender in &mut air.nodes[2..4] {
        sender.config.clear();
    }
    let sent = engine.compile(&air).unwrap().run().unwrap();
    assert_eq!(sent["second"]["value"], Value::Null);

    let routes = grouped.routes().unwrap();
    for (from, source) in [
        (port("g", "twice"), port("twice", "total")),
        (port("g", "past"), port("a", "value")),
        (port("h/in", "past"), port("a", "value")),
        (port("sum", "total"), port("sum", "total")),
    ] {
        assert_eq!(routes.source(&from), Some(&source), "{from}");
    }
    let homes = ["a", "g", "sum", "h", "g/out", "twice", "h/in"].map(|id| routes.home(id));
    let expected = [
        None,
        None,
        Some("g"),
        Some("g"),
        Some("g"),
        Some("h"),
        Some("h"),
    ];
    assert_eq!(homes, expected);
    let mut inside = grouped.contents("g");
    inside.sort_unstable();
    assert_eq!(inside, ["h", "sum", "twice"]);

    let feeds = running(&grouped).feeds(&port("sum", "total")).unwrap();
    assert_eq!(feeds.seconds, None);
    let part = grouped.only(&feeds.nodes);
    let results = engine.compile(&part).unwrap().run().unwrap();
    assert_eq!(results["sum"]["total"], 32);
    assert!(results.keys().eq(["a", "b", "sum"]));
}

#[tokio::test]
async fn ports_have_the_types_of_the_nodes_at_the_other_end() {
    let mut engine = engine();
    let graph = graph(json!({
        "a":{"kind":"fixed"},
        "g":{
            "inputs":{"number":"a.value","word":null,"numbers":null,"spare":null},
            "outputs":{"number":"relay.value","open":"compare.result","spare":null},
            "nodes":{
                "count":{"kind":"count","inputs":{"list":"in.numbers"}},
                "each":{"kind":"above","inputs":{"a":"in.numbers"}},
                "compare":{"kind":"above","inputs":{"a":"in.number"}},
                "relay":{"kind":"relay","inputs":{"value":"in.number"}},
                "loud":{"kind":"loud","inputs":{"text":"in.word"}}
            }
        }
    }));
    let nodes = engine.check(&graph).unwrap();
    let ports = around(&graph, &nodes);
    let nothing = Shape::Literal {
        literal: gemma::Literal::Null,
    };
    let inputs = &ports["g"].inputs;
    assert_eq!(inputs["number"], Shape::Number);
    assert_eq!(inputs["word"], Shape::String);
    assert_eq!(inputs["numbers"], Shape::array(Shape::Number, None));
    assert_eq!(inputs["spare"], Shape::Any);
    assert_eq!(ports["g"].role("word"), Role::Required);
    assert_eq!(ports["g"].role("spare"), Role::Optional);
    assert_eq!(ports["g"].outputs["number"], Shape::Number);
    assert_eq!(ports["g"].outputs["spare"], nothing);
    assert!(ports["g"].could.keys().eq(["open"]));
    assert_eq!(ports["g/in"].outputs["word"], nothing);
    assert!(Shape::String.accepts(&nothing));
    assert_eq!(ports["g/out"].inputs["number"], Shape::Any);
    assert!(ports["g/in"].inputs.is_empty() && ports["g/out"].outputs.is_empty());

    let mut graph = graph;
    let output = graph
        .connections
        .iter_mut()
        .find(|c| c.from.node == "relay")
        .unwrap();
    output.from.port = "gone".into();
    assert!(engine.check(&graph).unwrap()["relay"].gone.contains("gone"));
}

fn running(graph: &Graph) -> LiveGraph {
    engine().live(graph).unwrap()
}

#[tokio::test]
async fn a_node_keeps_its_state_when_it_goes_into_a_group_and_comes_out() {
    let mut flat = graph(json!({
        "high":{"kind":"above","inputs":{"a":"clock.value","b":"one.value"}},
        "later":{"kind":"delay","settings":{"delay":0.004},"inputs":{"value":"sum.total"}},
        "sum":{"kind":"sum","inputs":{"in0":"one.value","in1":"later.value"}},
        "one":{"kind":"fixed","settings":number(1.)},
        "count":{"kind":"tally","inputs":{"count":"high.result"}},
        "clock":{"kind":"now"}
    }));
    let mut grouped = graph(json!({
        "g":{
            "inputs":{"one":"one.value","back":"later.value","time":"clock.value"},
            "outputs":{"total":"sum.total"},
            "nodes":{
                "sum":{"kind":"sum","inputs":{"in0":"in.one","in1":"in.back"}},
                "high":{"kind":"above","inputs":{"a":"in.time","b":"in.one"}},
                "count":{"kind":"tally","inputs":{"count":"high.result"}}
            }
        },
        "later":{"kind":"delay","settings":{"delay":0.004},"inputs":{"value":"g.total"}},
        "one":{"kind":"fixed","settings":number(1.)},
        "clock":{"kind":"now"}
    }));
    flat.ticks = 1000;
    grouped.ticks = flat.ticks;
    let ids = ["sum", "count"].map(str::to_owned);
    let mut plain = running(&flat);
    let mut live = running(&flat);
    for (at, graph) in [
        (12, &grouped),
        (900, &flat),
        (1500, &grouped),
        (2100, &flat),
    ] {
        for live in [&mut plain, &mut live] {
            live.refresh_at(&ids, ms(at)).unwrap();
            assert!(live.errors().is_empty(), "{:?}", live.errors());
        }
        assert_eq!(live.results(), plain.results(), "at {at} ms");
        live.update(graph).unwrap();
    }
    assert_eq!(live.results()["count"]["value"], 1);
    assert!(live.results()["sum"]["total"].as_f64().unwrap() > 400.);
}

#[tokio::test]
async fn an_open_port_leaves_the_node_behind_it_unconnected() {
    let mut engine = engine();
    let mut nodes = json!({
        "g":{
            "inputs":{"first":null,"second":null,"value":null},
            "outputs":{"total":"sum.total","open":null},
            "nodes":{
                "sum":{"kind":"sum","inputs":{"in0":"in.first","in4":"in.second"}},
                "relay":{"kind":"relay","settings":number(7.),"inputs":{"value":"in.value"}}
            }
        },
        "end":{"kind":"relay","settings":number(4.),"inputs":{"value":"g.open"}},
        "a":{"kind":"fixed","settings":number(3.)}
    });
    let open = graph(nodes.clone());
    let ports = engine.check(&open).unwrap();
    assert_eq!(ports["sum"].groups["in"].members, ["in0", "in4"]);
    assert_eq!(open.routes().unwrap().source(&port("g", "open")), None);
    let results = engine.compile(&open).unwrap().run().unwrap();
    assert_eq!(results["sum"]["total"], 0);
    assert_eq!(results["relay"]["value"], 7);
    assert_eq!(results["end"]["value"], 4);

    nodes["g"]["inputs"] = json!({"first":null,"second":"a.value","value":"a.value"});
    let fed = graph(nodes.clone());
    let results = engine.compile(&fed).unwrap().run().unwrap();
    assert_eq!(results["sum"]["total"], 3);
    assert_eq!(results["relay"]["value"], 3);

    nodes["g"]["nodes"]["relay"]["inputs"] = json!({"gone":"in.first"});
    let lost = graph(nodes);
    assert!(
        engine.check(&lost).unwrap()["relay"]
            .unused
            .contains("gone")
    );

    let behind = graph(json!({
        "g":{"inputs":{"text":null},"nodes":{
            "later":{"kind":"delay","inputs":{"value":"in.text"}},
            "loud":{"kind":"loud","inputs":{"text":"later.value"}}
        }}
    }));
    let results = engine.compile(&behind).unwrap().run().unwrap();
    assert_eq!(results["loud"]["text"], "NOTHING");
}

#[tokio::test]
async fn a_type_that_does_not_fit_names_the_nodes_at_the_ends() {
    let mut engine = engine();
    let graph = graph(json!({
        "a":{"kind":"above"},
        "g":{"inputs":{"text":"a.result"},"nodes":{
            "loud":{"kind":"loud","inputs":{"text":"in.text"}}
        }}
    }));
    assert!(matches!(
        engine.check(&graph),
        Err(Error::Graph(GraphError::Mismatch { from, to, .. }))
            if from == port("a", "result") && to == port("loud", "text")
    ));
}

#[test]
fn a_file_cannot_hold_groups_that_make_no_sense() {
    let nodes = json!({"a":{"kind":"relay"},"b":{"kind":"relay"}});
    let error = |cables: &[[&str; 4]], groups: &[NodeGroup]| {
        let mut graph = wired(nodes.clone(), cables.iter().copied().map(wire));
        graph.groups = groups.to_vec().into();
        graph.routes().unwrap_err()
    };
    let pack = |id: &str, members: &[&str]| group(id, members, &["i"], &["o"]);
    let one = [pack("g", &["a"])];

    assert!(matches!(error(&[], &[pack("", &[])]), GraphError::EmptyId));
    for groups in [
        vec![pack("a", &[])],
        vec![pack("g", &[]), pack("g", &[])],
        vec![pack("g", &[]), pack("g/in", &[])],
    ] {
        assert!(matches!(error(&[], &groups), GraphError::DuplicateId(_)));
    }
    assert!(matches!(
        error(&[], &[pack("g", &["lost"])]),
        GraphError::UnknownNode(id) if id == "lost"
    ));
    for groups in [
        vec![pack("g", &["a"]), pack("h", &["a"])],
        vec![pack("g", &["a", "a"])],
        vec![pack("g", &["g/out"])],
        vec![pack("g", &["g"])],
        vec![pack("g", &["h"]), pack("h", &["g", "a"])],
        vec![group("g", &[], &[], &["o", "o"])],
        vec![group("g", &[], &[" "], &[])],
    ] {
        let error = error(&[], &groups);
        assert!(matches!(error, GraphError::Group(..)), "{error}");
    }
    for cable in [
        ["a", "value", "b", "value"],
        ["b", "value", "g/out", "o"],
        ["g/in", "i", "b", "value"],
    ] {
        assert!(
            matches!(error(&[cable], &one), GraphError::Crossing { .. }),
            "{cable:?}"
        );
    }
    for cable in [
        ["b", "value", "g", "lost"],
        ["a", "value", "g/in", "i"],
        ["b", "value", "g", "o"],
    ] {
        assert!(
            matches!(error(&[cable], &one), GraphError::UnknownInput(_)),
            "{cable:?}"
        );
    }
    for cable in [
        ["g", "lost", "b", "value"],
        ["g/out", "o", "a", "value"],
        ["g", "i", "b", "value"],
    ] {
        assert!(
            matches!(error(&[cable], &one), GraphError::UnknownOutput(_)),
            "{cable:?}"
        );
    }
    assert!(matches!(
        error(&[["b", "value", "g", "i"], ["b", "value", "g", "i"]], &one),
        GraphError::DuplicateInput(to) if to == port("g", "i")
    ));
}

#[test]
fn groups_are_saved_with_the_graph() {
    let mut graph = nested();
    graph.groups[0].independent = true;
    let saved = serde_json::to_string(&graph).unwrap();
    assert!(serde_json::from_str::<Graph>(&saved).unwrap().same(&graph));
}

#[test]
fn a_switch_in_a_row_of_its_group_glides_and_comes_to_rest() {
    let mut engine =
        Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(5)).unwrap();
    let switch = "export default { inputs: { on: input(boolean(), false) }, outputs: {} }";
    engine.register_at("switch", switch, None).unwrap();
    let mut graph = graph(json!({
        "g":{"inputs":{"on":null},"nodes":{
            "n":{"kind":"switch","settings":{"on":false},"inputs":{"on":"in.on"}}
        }}
    }));
    let mut live = engine.live(&graph).unwrap();
    let mut presenter = gemma::Presenter::default();
    presenter.motion = true;
    let mut moves = |live: &mut LiveGraph| {
        let draw = live.prepare_frame(&["n".into()], None, false);
        draw(&mut presenter).unwrap().transitioning
    };
    assert!(!moves(&mut live));
    graph.nodes[0].config.insert("on".into(), true.into());
    live.update(&graph).unwrap();
    assert!(moves(&mut live));
    until(|| !moves(&mut live));
}

#[test]
fn a_group_runs_on_another_engine_as_if_it_were_here() {
    let engine = || {
        let mut engine = engine();
        for (kind, source) in [
            (
                "tone",
                "export default { outputs: { count: number(), sound: sound() },
                    execute(_, { count = 0 }) {
                        performance.now();
                        const samples = new Float32Array(1600).map((_, i) => count * 800 + (i >> 1) + 1);
                        return { count: count + 1, sound: { rate: 48000, samples } };
                    },
                }",
            ),
            (
                "louder",
                "export default { inputs: { count: number(), sound: sound() }, outputs: { count: number(), sound: sound() },
                    execute: ({ count, sound }) => ({ count: count * 10, sound: sound && { rate: sound.rate, samples: sound.samples.map(value => value * 2) } }),
                }",
            ),
            (
                "ear",
                "export default { inputs: { sound: sound() }, outputs: { frames: number(), broken: number(), before: number() },
                    execute({ sound }, { frames = 0, broken = 0, before = 0 }) {
                        for (let i = 0; i < (sound?.samples.length ?? 0); i += 2) {
                            const value = sound.samples[i];
                            if (frames >= 240 && value !== before + 2) broken++;
                            if (value) frames++;
                            before = value;
                        }
                        return { frames, broken, before };
                    },
                }",
            ),
        ] {
            engine.register_at(kind, source, None).unwrap();
        }
        engine
    };
    let graph = graph(json!({
        "tone":{"kind":"tone"},
        "g":{"independent":true,"inputs":{"count":"tone.count","sound":"tone.sound"},"outputs":{"count":"louder.count","sound":"louder.sound"},
            "nodes":{"louder":{"kind":"louder","inputs":{"count":"in.count","sound":"in.sound"}}}},
        "relay":{"kind":"relay","inputs":{"value":"g.count"}},
        "ear":{"kind":"ear","inputs":{"sound":"g.sound"}}
    }));
    let own = std::collections::BTreeSet::from(["g".to_owned()]);
    let (mut here, mut there) = (
        engine().live(&graph).unwrap(),
        engine().live(&graph).unwrap(),
    );
    assert!(here.share(Share::Without(own.clone()), &graph).unwrap());
    assert!(there.share(Share::Only(own), &graph).unwrap());
    here.join(ms(500)).unwrap();
    there.join(ms(500)).unwrap();
    let mut order = 0u64;
    let mut pass = |from: &mut LiveGraph, to: &mut LiveGraph| {
        let gifts = from.gifts();
        let items: Vec<_> = gifts
            .iter()
            .map(|gift| {
                order += 1;
                (&*gift.id, gift.heard, 1, order)
            })
            .collect();
        let data: Vec<_> = gifts.iter().map(|gift| &*gift.data).collect();
        to.arrive(&items, &data).unwrap();
    };
    for tick in 0..60 {
        let at = ms(500) + Duration::from_secs_f64(f64::from(tick) / 60.);
        here.play_to(at).unwrap();
        pass(&mut here, &mut there);
        there.play_to(at).unwrap();
        pass(&mut there, &mut here);
    }
    let ids = ["relay", "louder", "ear"].map(str::to_owned);
    here.refresh(&ids).unwrap();
    let count = here.results()["relay"]["value"].as_f64().unwrap();
    assert!(count >= 510., "{count} {:?}", here.errors());
    assert_eq!(here.results()["ear"]["broken"], 0);
    assert!(here.results()["ear"]["frames"].as_f64().unwrap() >= 800. * 50.);
    assert!(here.results()["louder"]["count"].as_f64().unwrap() >= 510.);
    here.share(Share::Whole, &graph).unwrap();
    here.play_to(ms(1600)).unwrap();
    here.play_to(ms(1700)).unwrap();
    assert!(here.gifts().is_empty());
    here.refresh(&ids).unwrap();
    assert_eq!(here.results()["louder"]["count"], 610);
}

#[test]
fn a_move_keeps_typed_state_and_plain_records_distinct() {
    let start = || {
        let mut engine = Engine::new().unwrap();
        let node = r#"export default {
            outputs: { ok: boolean() },
            execute(_, { data }) {
                performance.now();
                if (!data) return { ok: false, data: {
                    half: new Float16Array([42]), big: new BigInt64Array([42n]),
                    record: { $gemmaBytes: "AQID", as: 0, other: 7 }
                } };
                return { ok: Object.isFrozen(data.record) && data.record.other === 7
                    && data.half instanceof Float16Array && data.half[0] === 42
                    && data.big instanceof BigInt64Array && data.big[0] === 42n };
            }
        }"#;
        engine.register_at("keep", node, None).unwrap();
        engine.live(&graph(json!({"n":{"kind":"keep"}}))).unwrap()
    };
    let (mut from, mut to) = (start(), start());
    let ids = ["n".to_owned()];
    from.refresh_at(&ids, ms(0)).unwrap();
    let memories = from.memories(&ids.clone().into()).unwrap();
    to.recall(&memories).unwrap();
    to.refresh_at(&ids, ms(20)).unwrap();
    assert_eq!(
        to.results()["n"]["ok"],
        true,
        "{:?} {:?}",
        from.errors(),
        to.errors()
    );
}
