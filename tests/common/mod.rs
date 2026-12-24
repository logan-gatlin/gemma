use gemma::Project;
use std::{path::Path, sync::LazyLock};

const RELAY: &str = "export default {
    inputs: { value: input(number(), 0) }, outputs: { value: number() },
    execute: ({ forward }) => forward('value'),
}";
const TINT: &str = "export default {
    inputs: { color: input({ components: ['r', 'g', 'b'] }, [0, 0, 0]) }, outputs: { color: color(3) },
    execute: ({ forward }) => forward('color'),
}";
const FIXED: &str = "export default {
    config: { value: 0 }, validate: { value: () => true },
    outputs: ({ config }) => ({ value: literal(config.value) }),
    execute: ({ config }) => ({ value: config.value }),
}";

pub fn shipped() -> &'static Project {
    static SHIPPED: LazyLock<Project> = LazyLock::new(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        Project::restore(root).unwrap();
        Project::open(root).unwrap()
    });
    &SHIPPED
}

pub fn graphics() -> bool {
    let wanted = std::env::var_os("GEMMA_NO_GRAPHICS").is_none();
    if !wanted {
        eprintln!("NOT CHECKED, because GEMMA_NO_GRAPHICS is set");
    }
    wanted
}

pub fn needs_graphics(error: impl std::fmt::Display) -> ! {
    panic!("{error}\nGEMMA_NO_GRAPHICS=1 leaves out the tests that need a graphics card.")
}

pub fn library_node(kind: &str) -> String {
    match kind {
        "relay" => return RELAY.into(),
        "tint" => return TINT.into(),
        "fixed" => return FIXED.into(),
        _ => {}
    }
    let named = |key: &String| key == kind || key.split_once('#').is_some_and(|(_, id)| id == kind);
    let (_, file) = shipped().nodes.iter().find(|(key, _)| named(key)).unwrap();
    format!("export {{ default }} from {file:?};")
}

pub fn in_own_process(test: &str) -> bool {
    if std::env::var_os("GEMMA_OWN_PROCESS").is_some() {
        return true;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env("GEMMA_OWN_PROCESS", "1")
        .output()
        .unwrap();
    let said = [output.stdout, output.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{said}"
    );
    false
}
