use crate::{project::libraries, words::misread};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::LazyLock,
};

pub type Code = BTreeMap<PathBuf, Vec<u8>>;
pub type Texts = BTreeMap<String, String>;

const ORDER: &str = "ui/order.json";
pub const CORE: [(&str, &str); 6] = [
    ("core", "libraries/core/index.ts"),
    ("internal", "libraries/core/internal.ts"),
    ("transfer", "libraries/core/transfer.ts"),
    ("blocks", "libraries/core/blocks.ts"),
    ("files", "libraries/core/files.json"),
    ("r128", "libraries/core/r128.ts"),
];
const TOOLKIT: &str = "
    busy: () => currentCard().context.busy,
    clock,
    editedNumber,
    editedWords,
    editField,
    controlsOf,
    gp,
    grid,
    hand,
    kit,
    lineIn,
    loose: instruments.loose,
    openEdit,
    palette: colors.palette,
    press,
    portCap,
    readHex: colors.read,
    readPath,
    recordKey,
    runKey,
    sendLamp,
    fieldActions,
    showing,
    slotBox,
    standard,
    stays,
    whole,
    wish,
    windows: () => currentCard().context.windows,
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scripts {
    pub engine: Texts,
    pub libraries: Option<PathBuf>,
    pub apart: bool,
}

impl Scripts {
    pub fn embedded() -> Self {
        Self {
            engine: Kit::shipped().engine.clone(),
            libraries: libraries().map(Path::to_owned),
            apart: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Kit {
    pub engine: Texts,
    pub prelude: String,
    pub page: Texts,
    toolkit: Texts,
    order: Vec<String>,
}

fn stem(path: &Path, folder: &str) -> Option<String> {
    let (name, ending) = (path.file_stem()?.to_str()?, path.extension()?);
    let script = ending == "ts" && !name.contains('.');
    (script && path.parent() == Some(Path::new(folder))).then(|| name.to_owned())
}

impl Kit {
    pub fn shipped() -> &'static Self {
        static SHIPPED: LazyLock<Kit> = LazyLock::new(|| {
            Kit::parse(&shipped::code()).unwrap_or_else(|error| panic!("{error}"))
        });
        &SHIPPED
    }

    pub fn of(code: &Code) -> Result<Self, String> {
        let mut kit = Self::parse(code)?;
        let shipped = Self::shipped();
        if !code.contains_key(Path::new(ORDER)) {
            kit.toolkit.clone_from(&shipped.toolkit);
            kit.order.clone_from(&shipped.order);
        }
        #[cfg(not(target_family = "wasm"))]
        for (name, _) in CORE {
            let text = || shipped.engine[name].clone();
            kit.engine.entry(name.into()).or_insert_with(text);
        }
        if !code.contains_key(Path::new("src/prelude.ts")) {
            kit.prelude.clone_from(&shipped.prelude);
        }
        Ok(kit)
    }

    fn parse(code: &Code) -> Result<Self, String> {
        let mut kit = Self::default();
        for (path, bytes) in code {
            let read = || {
                let text = std::str::from_utf8(bytes);
                text.map(str::to_owned)
                    .map_err(|e| format!("{}: {e}", path.display()))
            };
            if path == Path::new(ORDER) {
                let order = serde_json::from_slice(bytes);
                kit.order = order.map_err(|e| format!("{ORDER}: {}", misread(&e)))?;
            } else if let Some((name, _)) = CORE.iter().find(|(_, at)| path == Path::new(at)) {
                kit.engine.insert((*name).into(), read()?);
            } else if path == Path::new("src/prelude.ts") {
                kit.prelude = read()?;
            } else if let Some(name) = stem(path, "src") {
                kit.engine.insert(name, read()?);
            } else if let Some(name) = stem(path, "page") {
                kit.page.insert(name, read()?);
            } else if let Some(name) = stem(path, "ui") {
                kit.toolkit.insert(format!("{name}.ts"), read()?);
            }
        }
        Ok(kit)
    }

    pub fn ui(&self) -> String {
        use crate::ui_metrics::*;
        let paint = |color: u32| format!("#{color:06x}");
        let host = serde_json::json!({
            "fieldSize": {"width": FIELD, "height": CONTROL_HEIGHT},
            "spacing": {"joined": 0, "tight": TIGHT_GAP, "normal": GAP, "section": SECTION_GAP},
            "jack": PORT_STEP,
            "corners": {"display": DISPLAY_RADIUS, "control": CONTROL_RADIUS, "detail": DETAIL_RADIUS},
            "ink": paint(INK), "legend": paint(LEGEND), "ivory": paint(IVORY),
            "glass": paint(GLASS), "mint": paint(MINT), "amber": paint(AMBER), "red": paint(RED),
            "checks": CHECKS.map(paint),
        });
        let mut source = format!("const host = {host};\n");
        let mut append = |name: &str, body: &str| {
            source.push_str("// @gemma-ui ");
            source.push_str(&name.replace(['\r', '\n'], " "));
            source.push('\n');
            source.push_str(body);
            source.push('\n');
        };
        let new = self
            .toolkit
            .keys()
            .filter(|name| !self.order.contains(name));
        for name in self.order.iter().chain(new) {
            if let Some(body) = self.toolkit.get(name) {
                append(name, body);
            }
        }
        source
    }
}

pub fn embedded_prelude() -> &'static str {
    &Kit::shipped().prelude
}

pub fn embedded_ui() -> &'static str {
    static SHIPPED: LazyLock<String> = LazyLock::new(|| Kit::shipped().ui());
    &SHIPPED
}

pub fn toolkit() -> String {
    let ui = wrapped(embedded_ui());
    format!("export default function (current\n) {{\n{ui}\n}}\n")
}

pub fn wrapped(ui: &str) -> String {
    format!("\"use strict\";\n{ui}\nreturn {{ {TOOLKIT} }};")
}

#[cfg(target_family = "wasm")]
mod shipped {
    pub fn code() -> super::Code {
        super::Code::new()
    }
}

#[cfg(all(debug_assertions, not(target_family = "wasm")))]
mod shipped {
    use super::Code;
    use std::{fs, path::Path};

    pub fn code() -> Code {
        let program = std::env::current_exe().unwrap_or_default();
        let folders = [Path::new(env!("CARGO_MANIFEST_DIR"))].into_iter();
        let mut folders = folders.chain(program.parent());
        let root = folders.find(|dir| dir.join("src/bun.ts").is_file());
        let root = root.expect("the scripts of the engine");
        let mut code = Code::new();
        for folder in ["src", "ui", "page", "libraries/core"] {
            let entries = fs::read_dir(root.join(folder)).into_iter().flatten();
            for path in entries.flatten().map(|entry| entry.path()) {
                if path
                    .extension()
                    .is_some_and(|kind| kind == "ts" || kind == "json")
                    && let Ok(bytes) = fs::read(&path)
                {
                    code.insert(path.strip_prefix(root).unwrap().to_owned(), bytes);
                }
            }
        }
        code
    }
}

#[cfg(not(any(debug_assertions, target_family = "wasm")))]
mod shipped {
    use super::{Code, PathBuf};
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "src/"]
    #[prefix = "src/"]
    #[include = "*.ts"]
    struct Engine;

    #[derive(RustEmbed)]
    #[folder = "page/"]
    #[prefix = "page/"]
    struct Page;

    #[derive(RustEmbed)]
    #[folder = "ui/"]
    #[prefix = "ui/"]
    struct Toolkit;

    #[derive(RustEmbed)]
    #[folder = "libraries/core/"]
    #[prefix = "libraries/core/"]
    #[include = "*.ts"]
    #[include = "files.json"]
    struct Core;

    pub fn code() -> Code {
        let files = (Engine::iter().map(|name| (Engine::get(&name), name)))
            .chain(Page::iter().map(|name| (Page::get(&name), name)))
            .chain(Toolkit::iter().map(|name| (Toolkit::get(&name), name)))
            .chain(Core::iter().map(|name| (Core::get(&name), name)));
        files
            .filter_map(|(file, name)| Some((PathBuf::from(&*name), file?.data.into_owned())))
            .collect()
    }
}
