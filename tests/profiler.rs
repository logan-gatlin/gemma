use crate::common::in_own_process;
use gemma::{Engine, Graph, Presenter, profiler};
use std::time::Duration;

#[tokio::test]
async fn a_recording_tells_which_node_is_slow() {
    if !in_own_process("profiler::a_recording_tells_which_node_is_slow") {
        return;
    }
    let mut engine = Engine::new().unwrap();
    let source = |ms: u32| {
        format!(
            "export default {{ outputs:{{n:number()}},
              execute() {{ Bun.sleepSync({ms}); return {{n:performance.now()}}; }},
              display: (_,outputs) => gp.text(String(outputs.n)) }}"
        )
    };
    engine.register("slow", source(3)).await.unwrap();
    engine.register("quick", source(0)).await.unwrap();
    let picture = "export default { outputs:{image:texture()}, display: (_, outputs) => (glance(outputs.image), gp.div()),
        execute: () => (performance.now(), ({ image: { width:1,height:1, data: () => { Bun.sleepSync(3); return new Uint8Array(4); } } })) }";
    let reader = "export default { inputs: { image:texture() }, outputs:{n:number()},
        execute: ({ image }) => ({n:image.data[0]}) }";
    engine.register("picture", picture).await.unwrap();
    engine.register("reader", reader).await.unwrap();
    let graph: Graph = serde_json::from_str(
        r#"{"nodes":{
            "a":{"kind":"slow"},
            "b":{"kind":"quick"},
            "c":{"kind":"picture"},
            "d":{"kind":"picture"},
            "e":{"kind":"reader","inputs":{"image":"d.image"}}
        }}"#,
    )
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let owner = profiler::Owner::default();
    live.profile_as(owner);
    let mut presenter = Presenter::default();
    presenter.windows = serde_json::json!({ "monitors": [], "open": {} });
    let ids = ["a", "b", "c", "d"].map(String::from);
    let mut work = |ticks: usize| {
        live.advance_to(Duration::from_secs(60), ticks).unwrap();
        for _ in 0..2 {
            live.prepare_frame(&ids, None, false)(&mut presenter).unwrap();
        }
    };
    work(1);
    let other = profiler::Owner::default();
    let elsewhere = other.start().unwrap();
    work(2);
    assert!(
        elsewhere
            .finish()
            .rows
            .iter()
            .all(|row| row.node.is_none() && !row.stage.starts_with("javascript: "))
    );

    for ticks in [10, 5] {
        let session = owner.start().unwrap();
        assert!(other.start().is_none());
        assert!(other.active().is_none());
        assert!(other.card_span("card: build", "a").is_none());
        work(ticks);
        let hang = profiler::span("hang");
        let recording = session.finish();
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
        if let Some(cpu) = recording
            .rows
            .iter()
            .find(|row| row.stage == "cpu" && row.node.as_deref() == Some("a"))
        {
            assert_eq!(cpu.count, slow.count);
            assert!(cpu.total_ms < slow.total_ms);
        }
        assert_eq!(find("execute", Some("b")).count, ticks as u64);
        let framed = find("execute", Some("c"));
        assert_eq!(framed.count, ticks as u64);
        let preview = find("preview", Some("c"));
        assert_eq!(preview.count, 1);
        assert!(preview.max_ms >= 3.);
        assert!(
            !recording
                .rows
                .iter()
                .any(|row| row.node.as_deref() == Some("d") && row.stage == "preview")
        );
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
    let graph: Graph = serde_json::from_str(r#"{"nodes":{"far":{"kind":"far"}}}"#).unwrap();
    live.update(&graph).unwrap();
    let session = owner.start().unwrap();
    live.step().unwrap();
    assert!(live.settle(Duration::from_secs(10)).unwrap());
    live.step().unwrap();
    let mut rows = session.finish().rows;
    rows.retain(|r| r.node.is_some());
    let [far] = &rows[..] else {
        panic!("more than one run in {rows:#?}")
    };
    assert_eq!((&*far.stage, far.count), ("background", 1));
    assert!(far.total_ms >= 29.);
}
