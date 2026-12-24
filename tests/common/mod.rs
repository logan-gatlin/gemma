const RELAY: &str = "export default {
    inputs: { value: input(number(), 0) }, outputs: { value: number() },
    execute: ({ forward }) => forward('value'),
}";
const TINT: &str = "export default {
    inputs: { color: input(rgb(), [0, 0, 0]) }, outputs: { color: rgb() },
    execute: ({ forward }) => forward('color'),
}";
const FIXED: &str = "export default {
    config: { value: 0 }, validate: { value: () => true },
    outputs: ({ config }) => ({ value: literal(config.value) }),
    execute: ({ config }) => ({ value: config.value }),
}";

pub fn library_node(kind: &str) -> String {
    match kind {
        "relay" => return RELAY.into(),
        "tint" => return TINT.into(),
        "fixed" => return FIXED.into(),
        _ => {}
    }
    let project = gemma::Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    let named = |key: &String| key == kind || key.split_once('#').is_some_and(|(_, id)| id == kind);
    let (_, file) = project.nodes.iter().find(|(key, _)| named(key)).unwrap();
    format!("export {{ default }} from {file:?};")
}
