use crate::shapes::Literal;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

pub type Types = IndexMap<String, ValueType>;
pub type Declarations = IndexMap<String, Declaration>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Side {
    Ports { ports: Declarations },
    Row { row: usize },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlotDecl {
    pub rack: bool,
    pub inputs: Side,
    pub outputs: Side,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeSignature {
    pub slots: IndexMap<String, SlotDecl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_row: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_row: Option<usize>,
    pub args: Declarations,
    pub fields: Declarations,
    pub inputs: Declarations,
    pub outputs: Declarations,
    pub execute: Execution,
    pub variables: Vec<TypeVariable>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Execution {
    #[default]
    None,
    Sync,
    Async,
    Generator,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TypeVariable {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bound: Option<ValueType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<ValueType>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Several {
    pub min: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Declaration {
    pub kind: ValueType,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub absent: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub initialized: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub several: Option<Several>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ValueType {
    #[serde(flatten)]
    pub form: TypeForm,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nullable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub names: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<Vec<[String; 2]>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum TypeForm {
    #[default]
    Any,
    Undefined,
    Number,
    Boolean,
    String,
    Sound,
    Texture,
    Date,
    Bigint,
    Buffer {
        shared: bool,
    },
    Typed {
        array: String,
        parts: Vec<ValueType>,
    },
    Map {
        parts: Vec<ValueType>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        readonly: bool,
    },
    Set {
        parts: Vec<ValueType>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        readonly: bool,
    },
    Tuple {
        parts: Vec<ValueType>,
        #[serde(skip_serializing_if = "Option::is_none")]
        rest: Option<usize>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        variadic: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        readonly: bool,
    },
    Template {
        texts: Vec<String>,
        parts: Vec<ValueType>,
    },
    Recursive {
        id: usize,
        body: Box<ValueType>,
    },
    Reference {
        id: usize,
    },
    Drawing {
        fields: Types,
    },
    Path {
        fields: Types,
    },
    Address {
        address: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        save: bool,
    },
    Literal {
        literal: Literal,
    },
    Variable {
        id: usize,
    },
    Conditional {
        id: usize,
        extends: Box<ValueType>,
        yes: Box<ValueType>,
        no: Box<ValueType>,
    },
    Array {
        items: Box<ValueType>,
        #[serde(skip_serializing_if = "Option::is_none")]
        length: Option<u32>,
    },
    Vector {
        items: Box<ValueType>,
        #[serde(skip_serializing_if = "Option::is_none")]
        length: Option<u32>,
    },
    Color {
        items: Box<ValueType>,
        #[serde(skip_serializing_if = "Option::is_none")]
        length: Option<u32>,
    },
    Points {
        items: Box<ValueType>,
        #[serde(skip_serializing_if = "Option::is_none")]
        length: Option<u32>,
    },
    Mesh {
        mesh: Types,
    },
    #[serde(rename = "struct")]
    Record {
        fields: Types,
        #[serde(skip_serializing_if = "Option::is_none")]
        index: Option<Box<ValueType>>,
    },
    Transform {
        fields: Types,
        #[serde(skip_serializing_if = "Option::is_none")]
        index: Option<Box<ValueType>>,
    },
    Choice {
        union: Vec<ValueType>,
    },
    Union {
        union: Vec<ValueType>,
    },
    Optional {
        optional: Box<ValueType>,
    },
}

#[test]
fn signature_preserves_the_written_order_and_the_variable() {
    let fixture = include_str!("../tests/fixtures/signature.json");
    let node: NodeSignature = serde_json::from_str(fixture).unwrap();
    assert!(node.inputs.keys().map(String::as_str).eq(["list", "count"]));
    let data: serde_json::Value = serde_json::from_str(fixture).unwrap();
    assert_eq!(serde_json::to_value(node).unwrap(), data);
}

#[cfg(not(target_family = "wasm"))]
pub(crate) use library::lookup;
#[cfg(not(target_family = "wasm"))]
pub use library::{Shader, shaders, shipped};

#[cfg(not(target_family = "wasm"))]
fn shot(path: &std::path::Path) -> Option<&std::path::Path> {
    if crate::SHIPPED {
        return None;
    }
    let key = path.strip_prefix(crate::libraries()?.parent()?).ok()?;
    key.starts_with("src/shot").then_some(key)
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn forwarded(source: &str) -> Option<std::path::PathBuf> {
    let path = source
        .trim()
        .strip_prefix("export { default } from ")?
        .strip_suffix(';')?;
    let path: std::path::PathBuf = serde_json::from_str(path).ok()?;
    (path.starts_with(crate::libraries()?) || shot(&path).is_some()).then_some(path)
}

#[cfg(not(target_family = "wasm"))]
mod library {
    use super::NodeSignature;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use gemma_shared::Real as _;
    use serde::Deserialize;
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    use std::{collections::BTreeMap, fs, path::Path, sync::OnceLock};

    #[derive(Deserialize)]
    struct Entry {
        kind: String,
        digest: String,
        source: Option<String>,
        preset: Option<String>,
        #[serde(deserialize_with = "Option::<NodeSignature>::deserialize")]
        signature: Option<NodeSignature>,
    }

    #[derive(Deserialize)]
    struct Library {
        entries: BTreeMap<String, Entry>,
    }

    fn expand(value: &mut Value, fields: &[Value]) -> Result<(), String> {
        match value {
            Value::Array(items) => {
                for item in items {
                    expand(item, fields)?;
                }
            }
            Value::Object(map) => {
                if matches!(
                    map.get("type").and_then(Value::as_str),
                    Some("drawing" | "path")
                ) && let Some(id) = map.get("fields").and_then(Value::as_u64)
                {
                    map["fields"] = fields
                        .get(id as usize)
                        .ok_or_else(|| format!("Missing shared fields {id}."))?
                        .clone();
                } else {
                    for field in map.values_mut() {
                        expand(field, fields)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn load(root: &Path) -> Result<Library, String> {
        let file = if crate::SHIPPED {
            root.join("signatures.json")
        } else {
            let project = Path::new(env!("CARGO_MANIFEST_DIR"));
            let output = crate::bun_command()
                .current_dir(project)
                .arg("reader/prepare.ts")
                .output()
                .map_err(|e| format!("Could not read the node types. {e}"))?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).into_owned());
            }
            project.join("target/signatures.json")
        };
        let bytes = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut data: Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        let shared = data["shared"].take();
        if let Some(fields) = shared.as_array().filter(|fields| !fields.is_empty()) {
            expand(&mut data["entries"], fields)?;
        }
        serde_json::from_value(data).map_err(|e| format!("{}: {e}", file.display()))
    }

    fn table(root: &Path) -> Result<&'static Library, String> {
        static LIBRARY: OnceLock<Result<Library, String>> = OnceLock::new();
        LIBRARY
            .get_or_init(|| load(root))
            .as_ref()
            .map_err(Clone::clone)
    }

    pub struct Shader<'a> {
        pub path: &'a str,
        pub kind: &'a str,
        pub preset: &'a str,
        pub source: &'a str,
        pub signature: &'a NodeSignature,
    }

    pub fn shaders() -> Result<Vec<Shader<'static>>, String> {
        let Some(root) = crate::libraries() else {
            return Ok(vec![]);
        };
        let mut all = vec![];
        for (path, entry) in &table(root)?.entries {
            let Some(source) = &entry.source else {
                continue;
            };
            let missing = || format!("Incomplete saved shader at {path}.");
            all.push(Shader {
                path,
                kind: &entry.kind,
                preset: entry.preset.as_deref().ok_or_else(missing)?,
                source,
                signature: entry.signature.as_ref().ok_or_else(missing)?,
            });
        }
        Ok(all)
    }

    pub fn shipped(path: &Path) -> Result<Option<&'static NodeSignature>, String> {
        lookup(path, None)
    }

    pub(crate) fn lookup(
        path: &Path,
        registered: Option<&str>,
    ) -> Result<Option<&'static NodeSignature>, String> {
        let Some(root) = crate::libraries() else {
            return Ok(None);
        };
        let full = if path.starts_with(root) {
            path.to_owned()
        } else {
            path.real().unwrap_or_else(|_| path.to_owned())
        };
        let Some(key) = full.strip_prefix(root).ok().or_else(|| super::shot(&full)) else {
            return Ok(None);
        };
        let library = table(root)?;
        let key = key.to_string_lossy().replace('\\', "/");
        let Some(entry) = library.entries.get(&key) else {
            if registered.is_some() && !full.exists() {
                return Ok(None);
            }
            return Err(format!("No compiled node types for {key}."));
        };
        let digest = match &entry.source {
            Some(source) => Sha256::digest(registered.unwrap_or(source)),
            None => Sha256::digest(fs::read(&full).map_err(|e| format!("{key}: {e}"))?),
        };
        if STANDARD.encode(digest) != entry.digest {
            return Err(format!(
                "The compiled node types for {key} are out of date."
            ));
        }
        Ok(entry.signature.as_ref())
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
#[test]
fn generated_shader_signature_is_available_by_source_path() {
    let shaders = shaders().unwrap();
    let node = shaders
        .iter()
        .find(|node| node.kind == "@gemma/graphics#shader-twirl")
        .unwrap();
    assert!(node.source.contains("class Shader"));
    assert_eq!(
        node.signature.inputs["rotation"].field.as_deref(),
        Some("rotation")
    );
    let library = crate::libraries().unwrap();
    assert_eq!(
        shipped(&library.join(node.path)).unwrap(),
        Some(node.signature)
    );
    assert!(shipped(&library.join("motion/not-a-node.ts")).is_err());
}
