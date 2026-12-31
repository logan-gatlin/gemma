use gemma::signatures::{
    Declaration, Execution, NodeSignature, Several, TypeForm, TypeVariable, Types, ValueType,
};
use gemma::{Engine, Error, LiveGraph};
use std::path::Path;

fn parts(text: &str, separator: char) -> impl Iterator<Item = &str> {
    let mut depth = 0;
    let boundary = move |c| match c {
        '(' => {
            depth += 1;
            false
        }
        ')' => {
            depth -= 1;
            false
        }
        _ => c == separator && depth == 0,
    };
    text.split(boundary)
}

fn fields(text: &str, variables: &mut Vec<TypeVariable>) -> Types {
    parts(text, ',')
        .map(|part| {
            let (key, spec) = part.split_once(':').unwrap();
            let kind = value(spec, variables);
            if let Some(key) = key.strip_suffix('?') {
                let kind = ValueType {
                    form: TypeForm::Optional {
                        optional: Box::new(kind),
                    },
                    ..Default::default()
                };
                return (key.to_owned(), kind);
            }
            (key.to_owned(), kind)
        })
        .collect()
}

fn value(text: &str, variables: &mut Vec<TypeVariable>) -> ValueType {
    use TypeForm::*;
    if text.starts_with('{') {
        return serde_json::from_str(text).unwrap();
    }
    let number = || {
        Box::new(ValueType {
            form: Number,
            ..Default::default()
        })
    };
    let mut kind = ValueType::default();
    kind.form = if parts(text, '|').nth(1).is_some() {
        let union = parts(text, '|')
            .map(|item| value(item, variables))
            .collect();
        Union { union }
    } else if let Some(item) = text.strip_suffix("[]") {
        let item = value(item, variables);
        Array {
            items: Box::new(item),
            length: None,
        }
    } else if let Some(port) = text.strip_prefix('@') {
        let (file, name) = port.rsplit_once('.').unwrap();
        let path = gemma::libraries().unwrap().join(file).with_extension("ts");
        let node = gemma::signatures::shipped(&path).unwrap().unwrap();
        return node.outputs[name].kind.clone();
    } else if let Some(body) = text.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        return value(body, variables);
    } else if let Some(body) = text.strip_prefix("mesh(").and_then(|s| s.strip_suffix(')')) {
        Mesh {
            mesh: fields(body, variables),
        }
    } else if let Some(body) = text
        .strip_prefix("record(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let body = match body.split_once(',') {
            Some((name, rest)) if !name.contains(':') => {
                kind.name = Some(name.into());
                rest
            }
            _ => body,
        };
        Record {
            fields: fields(body, variables),
            index: None,
        }
    } else if let Some(body) = text
        .strip_prefix("points(")
        .and_then(|s| s.strip_suffix(')'))
    {
        Points {
            items: Box::new(ValueType {
                form: Record {
                    fields: fields(body, variables),
                    index: None,
                },
                ..Default::default()
            }),
            length: None,
        }
    } else if let Some(list) = text
        .strip_prefix("number(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let mut limits = list
            .split(',')
            .map(|s| (!s.is_empty()).then(|| s.parse().unwrap()));
        kind.min = limits.next().flatten();
        kind.max = limits.next().flatten();
        kind.step = limits.next().flatten();
        Number
    } else if let Some(address) = text
        .strip_prefix("address(")
        .or_else(|| text.strip_prefix("save("))
        .and_then(|s| s.strip_suffix(')'))
    {
        Address {
            address: address.into(),
            save: text.starts_with("save("),
        }
    } else {
        match text {
            "number" => Number,
            "boolean" => Boolean,
            "string" => String,
            "unknown" => Any,
            "null" => Literal {
                literal: gemma::Literal::Null,
            },
            "undefined" => Undefined,
            "texture" => Texture,
            "sound" => Sound,
            "color" => {
                kind.name = Some("color".into());
                kind.min = Some(0.);
                kind.max = Some(1.);
                Color {
                    items: number(),
                    length: Some(4),
                }
            }
            "vector1" | "vector2" | "vector3" | "vector4" => Vector {
                items: number(),
                length: Some(text[6..].parse().unwrap()),
            },
            name if name.len() == 1 && name.as_bytes()[0].is_ascii_uppercase() => {
                let id = variables
                    .iter()
                    .position(|v| v.name == name)
                    .unwrap_or_else(|| {
                        variables.push(TypeVariable {
                            name: name.into(),
                            bound: None,
                            fallback: None,
                        });
                        variables.len() - 1
                    });
                Variable { id }
            }
            _ => panic!("Unknown fixture type {text}"),
        }
    };
    kind
}

pub fn signature(source: &str) -> Option<NodeSignature> {
    let (_, rest) = source.split_once("static test")?;
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    let quote = rest.chars().next()?;
    assert!(matches!(quote, '\'' | '"' | '`'));
    let (ports, _) = rest[1..].split_once(quote).unwrap();
    let compact: String = source.split_whitespace().collect();
    let execute = if compact.contains("async*execute(") {
        Execution::Generator
    } else if compact.contains("asyncexecute(") {
        Execution::Async
    } else if compact.contains("execute(") {
        Execution::Sync
    } else {
        Execution::None
    };
    let mut node = NodeSignature {
        execute,
        ..Default::default()
    };
    for section in ports.split(';') {
        let mut parts = section.split_whitespace();
        let Some(side) = parts.next() else { continue };
        for part in parts {
            let (name, spec) = part.split_once(':').unwrap_or((part, ""));
            if side == "vars" {
                let bound = value(spec, &mut node.variables);
                node.variables.push(TypeVariable {
                    name: name.to_owned(),
                    bound: Some(bound),
                    fallback: None,
                });
                continue;
            }
            let optional = name.ends_with('?');
            let name = name.trim_end_matches('?');
            let (key, several) = match name.split_once('*') {
                Some((key, n)) => (
                    key,
                    Some(Several {
                        id: None,
                        min: if n.is_empty() { 0 } else { n.parse().unwrap() },
                    }),
                ),
                None => (name, None),
            };
            let field = (side == "in").then(|| node.fields.get(key)).flatten();
            let kind = if spec.is_empty() {
                field
                    .unwrap_or_else(|| panic!("Missing type for {part}"))
                    .kind
                    .clone()
            } else {
                value(spec, &mut node.variables)
            };
            let decl = Declaration {
                kind,
                optional,
                several,
                field: field.map(|_| key.to_owned()),
                initialized: matches!(side, "fields" | "args") && !optional,
                ..Default::default()
            };
            let columns = match side {
                "args" => &mut node.args,
                "fields" => &mut node.fields,
                "in" => &mut node.inputs,
                "out" => &mut node.outputs,
                _ => panic!("Unknown fixture section {side}"),
            };
            assert!(
                columns.insert(key.to_owned(), decl).is_none(),
                "Repeated {part}"
            );
        }
    }
    Some(node)
}

pub trait Fixture {
    fn fixture(&mut self, name: &str, code: impl AsRef<str>) -> Result<(), Error> {
        self.fixture_at(name, code.as_ref(), None)
    }

    fn fixture_at(&mut self, name: &str, code: &str, path: Option<&Path>) -> Result<(), Error>;
}

macro_rules! fixtures {
    ($class:ty) => {
        impl Fixture for $class {
            fn fixture_at(
                &mut self,
                name: &str,
                code: &str,
                path: Option<&Path>,
            ) -> Result<(), Error> {
                self.register_signed_at(name, code, path, signature(code).as_ref())
            }
        }
    };
}

fixtures!(Engine);
fixtures!(LiveGraph);
