use crate::common::in_own_process;
use gemma::{Engine, Graph, Presenter, profiler};
use std::time::{Duration, Instant};

#[tokio::test]
async fn a_recording_tells_which_node_is_slow() {
    if !in_own_process("profiler::a_recording_tells_which_node_is_slow") {
        return;
    }
    let mut engine = Engine::new().unwrap();
    let source = |ms: u32| {
        format!(
            "export default {{ everyTick:true, outputs:{{n:number()}},
              execute({{tick}}) {{ Bun.sleepSync({ms}); return {{n:tick}}; }},
              display: ({{outputs}}) => [ui.field(gp.text(String(outputs.n)))] }}"
        )
    };
    engine.register("slow", source(3)).await.unwrap();
    engine.register("quick", source(0)).await.unwrap();
    let picture = "export default { everyTick:true, outputs:{image:texture()}, display: ({outputs}) => (glance(outputs.image), []),
        execute: () => ({ image: createTexture({width:1,height:1}, () => { Bun.sleepSync(3); return new Uint8Array(4); }) }) }";
    let reader = "export default { inputs:{image:texture()}, outputs:{n:number()},
        execute: ({inputs:{image}}) => ({n:readBuffer(image)[0]}) }";
    engine.register("picture", picture).await.unwrap();
    engine.register("reader", reader).await.unwrap();
    let graph: Graph = serde_json::from_str(
        r#"{"nodes":[
            {"id":"a","kind":"slow"}, {"id":"b","kind":"quick"}, {"id":"c","kind":"picture"},
            {"id":"d","kind":"picture"}, {"id":"e","kind":"reader"}
        ],"connections":[{"from":{"node":"d","port":"image"},"to":{"node":"e","port":"image"}}]}"#,
    )
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let mut presenter = Presenter::default();
    presenter.windows = serde_json::json!({ "monitors": [], "open": {} });
    let ids = ["a", "b", "c"].map(String::from);
    let mut work = |ticks: usize| {
        live.advance_to(Duration::from_secs(60), ticks).unwrap();
        for _ in 0..2 {
            live.prepare_frame(&ids, None, false, None)(&mut presenter).unwrap();
        }
    };
    work(1);

    for ticks in [10, 5] {
        let start = Instant::now();
        profiler::start();
        work(ticks);
        let hang = profiler::span("hang");
        let recording = profiler::finish(start.elapsed());
        drop(hang);
        work(3);
        let find = |stage: &str, node: Option<&str>| {
            let mut rows = recording.rows.iter();
            rows.find(|r| r.stage == stage && r.node.as_deref() == node)
                .unwrap_or_else(|| panic!("no {stage} {node:?} in {recording:#?}"))
        };
        let slow = find("execute", Some("a"));
        assert_eq!(slow.count, ticks as u64);
        assert!(slow.avg_ms >= 3. && slow.max_ms >= slow.avg_ms);
        assert_eq!(find("execute", Some("b")).count, ticks as u64);
        let framed = find("execute", Some("c"));
        assert_eq!(framed.count, ticks as u64 + 1);
        assert!(framed.max_ms >= 3.);
        let read = find("execute", Some("d"));
        assert_eq!(read.count, 2 * ticks as u64);
        assert!(read.total_ms >= 3. * ticks as f64);
        assert_eq!(find("display", Some("a")).count, 1);
        let script = find("javascript: advance", None);
        let nodes = ["a", "b", "d", "e"].map(|id| find("execute", Some(id)).total_ms);
        assert!(
            nodes.iter().sum::<f64>() <= script.total_ms,
            "{recording:#?}"
        );
        assert!(find("request: advance", None).total_ms >= script.total_ms);
        assert!(find("hang", None).running);
        find("request: paintSnapshot", None);
    }

    let far = "export default { outputs:{n:number()},
        async execute() { await Bun.sleep(30); return {n:1}; } }";
    live.register_at("far", far, None).unwrap();
    let graph: Graph = serde_json::from_str(r#"{"nodes":[{"id":"far","kind":"far"}]}"#).unwrap();
    live.update(&graph).unwrap();
    let start = Instant::now();
    profiler::start();
    live.step().unwrap();
    assert!(live.settle(Duration::from_secs(10)).unwrap());
    live.step().unwrap();
    let mut rows = profiler::finish(start.elapsed()).rows;
    rows.retain(|r| r.node.is_some());
    let [far] = &rows[..] else {
        panic!("more than one run in {rows:#?}")
    };
    assert_eq!((&*far.stage, far.count), ("background", 1));
    assert!(far.total_ms >= 29.);
}
