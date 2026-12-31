use super::{Binding, Shape, TypeForm, Value, ValueType, infer, json};
use crate::{
    Literal,
    shapes::{captures, tuple_index},
};

pub(super) fn expand(ty: &mut Value) {
    if ty["type"] == "template" {
        let mut text = ty["texts"][0].as_str().unwrap().to_owned();
        for (i, part) in ty["parts"].as_array().unwrap().iter().enumerate() {
            match part["type"].as_str() {
                Some("undefined") => text.push_str("undefined"),
                Some("literal") => match &part["literal"] {
                    Value::String(value) => text.push_str(value),
                    value => text.push_str(&value.to_string()),
                },
                _ => return,
            }
            text.push_str(ty["texts"][i + 1].as_str().unwrap());
        }
        *ty = json!({"type":"literal", "literal":text});
        return;
    }
    if ty["variadic"] != true {
        return;
    }
    ty.as_object_mut().unwrap().remove("variadic");
    let at = ty["rest"].as_u64().unwrap() as usize;
    let mut part = ty["parts"][at].take();
    match part["type"].as_str() {
        Some("tuple" | "vector") => {
            let spread = if let Some(n) = part["length"].as_u64() {
                vec![part["items"].clone(); n as usize]
            } else {
                std::mem::take(part["parts"].as_array_mut().unwrap())
            };
            ty["parts"].as_array_mut().unwrap().splice(at..=at, spread);
            if let Some(i) = part["rest"].as_u64() {
                ty["rest"] = (at + i as usize).into();
            } else {
                ty.as_object_mut().unwrap().remove("rest");
            }
        }
        Some("array") => ty["parts"][at] = part["items"].take(),
        _ => ty["parts"][at] = json!(Shape::Any),
    }
}

pub(super) fn unfold(ty: &Value) -> Value {
    fn visit(value: &mut Value, ty: &Value) {
        if value["id"] == ty["id"] {
            if value["type"] == "reference" {
                *value = ty.clone();
                return;
            }
            if value["type"] == "recursive" {
                return;
            }
        }
        match value {
            Value::Object(parts) => parts.values_mut().for_each(|v| visit(v, ty)),
            Value::Array(parts) => parts.iter_mut().for_each(|v| visit(v, ty)),
            _ => {}
        }
    }
    let mut body = ty["body"].clone();
    visit(&mut body, ty);
    body
}

pub(super) fn arguments(
    pattern: &ValueType,
    actual: &Shape,
    written: Option<&Value>,
    bounds: &[Binding],
    bindings: &mut [Binding],
) {
    let part = |i: usize| written?.get("parts")?.get(i);
    match (&pattern.form, actual) {
        (
            TypeForm::Tuple {
                parts,
                rest,
                variadic,
                ..
            },
            _,
        ) => {
            let length = match actual {
                Shape::Tuple { parts, .. } => parts.len(),
                Shape::Vector {
                    length: Some(n), ..
                } => *n as usize,
                Shape::Array { .. } => parts.len(),
                _ => return,
            };
            if let Some(start) = *rest
                && *variadic
                && length + 1 >= parts.len()
            {
                let end = length + 1 - (parts.len() - start);
                let tail = match actual {
                    Shape::Array { .. } => actual.clone(),
                    _ => Shape::Tuple {
                        parts: (start..end)
                            .filter_map(|i| actual.tuple_part(i, length).map(|(k, _)| k.clone()))
                            .collect(),
                        rest: match actual {
                            Shape::Tuple { rest: Some(at), .. } if (start..end).contains(at) => {
                                Some(*at - start)
                            }
                            _ => None,
                        },
                        readonly: false,
                    },
                };
                infer(&parts[start], &tail, None, bounds, bindings);
            }
            for i in 0..length {
                let index = tuple_index(parts.len(), *rest, i, length);
                if *variadic && Some(index) == *rest {
                    continue;
                }
                if let Some(expected) = parts.get(index)
                    && let Some((given, at)) = actual.tuple_part(i, length)
                {
                    infer(
                        expected,
                        given,
                        part(at).or_else(|| written?.get("items")),
                        bounds,
                        bindings,
                    );
                }
            }
        }
        (
            TypeForm::Template { parts, texts },
            Shape::Literal {
                literal: Literal::String(value),
            },
        ) => {
            if let Some(values) = captures(texts, value) {
                for (expected, value) in parts.iter().zip(values) {
                    let item = Shape::Literal {
                        literal: Literal::String(value.into()),
                    };
                    if let TypeForm::Variable { id } = expected.form
                        && let Some(binding) = bindings.get_mut(id)
                    {
                        let accepts = |shape: &Shape| {
                            bounds[id].members.is_empty()
                                || bounds[id]
                                    .members
                                    .iter()
                                    .any(|(bound, _)| shape.extends(bound))
                        };
                        if accepts(&item) {
                            binding.add(&item, None);
                        } else if let Ok(literal) = serde_json::from_str::<Literal>(value)
                            && accepts(&Shape::Literal {
                                literal: literal.clone(),
                            })
                        {
                            binding.add(&Shape::Literal { literal }, None);
                        }
                    } else {
                        infer(expected, &item, None, bounds, bindings);
                    }
                }
            }
        }
        (TypeForm::Map { parts, .. }, Shape::Map { parts: args, .. })
        | (TypeForm::Set { parts, .. }, Shape::Set { parts: args, .. })
        | (TypeForm::Typed { parts, .. }, Shape::Typed { parts: args, .. })
        | (TypeForm::Template { parts, .. }, Shape::Template { parts: args, .. }) => {
            for (i, (expected, given)) in parts.iter().zip(args).enumerate() {
                infer(expected, given, part(i), bounds, bindings);
            }
        }
        _ => {}
    }
}

#[test]
fn a_template_inside_a_pair_binds_the_literal_in_its_hole() {
    let tag = json!({"type":"template","texts":["#", ""],"parts":[{"type":"variable","id":0}]});
    let pair: ValueType = serde_json::from_value(json!({
        "type":"tuple","parts":[Shape::Boolean, tag]
    }))
    .unwrap();
    let actual = Shape::Tuple {
        parts: vec![
            Shape::Boolean,
            Shape::Literal {
                literal: Literal::String("#12".into()),
            },
        ],
        rest: None,
        readonly: false,
    };
    let mut bound = Binding::default();
    bound.add(&Shape::Number, None);
    let mut bindings = [Binding::default()];
    infer(&pair, &actual, None, &[bound], &mut bindings);
    assert_eq!(bindings[0].written().unwrap()["literal"], 12);
    assert_eq!(super::project(&pair, &bindings).0, actual);
}
