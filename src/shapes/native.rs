use super::{Literal, Match, Shape};
use std::ptr;

impl Shape {
    fn resolve<'a>(&'a self, mut path: impl Iterator<Item = &'a Shape>) -> Option<&'a Shape> {
        let Self::Reference { id } = self else {
            return Some(self);
        };
        path.find(|part| matches!(part, Self::Recursive { id: other, .. } if id == other))
    }

    fn body(&self) -> &Self {
        match self {
            Self::Recursive { body, .. } => body,
            _ => self,
        }
    }

    pub(super) fn recursive_match(
        &self,
        output: &Self,
        port: bool,
        rule: Match,
        trail: &[(&Self, &Self)],
    ) -> bool {
        let Some(want) = self.resolve(trail.iter().rev().map(|pair| pair.0)) else {
            return false;
        };
        let Some(given) = output.resolve(trail.iter().rev().map(|pair| pair.1)) else {
            return false;
        };
        if trail
            .iter()
            .any(|&(a, b)| ptr::eq(a, want) && ptr::eq(b, given))
        {
            return true;
        }
        let mut path = trail.to_vec();
        path.push((want, given));
        want.body().matches_in(given.body(), port, rule, &path)
    }

    pub(crate) fn tuple_part(&self, i: usize, length: usize) -> Option<(&Self, usize)> {
        match self {
            Self::Tuple { parts, rest, .. } => {
                let index = tuple_index(parts.len(), *rest, i, length);
                Some((parts.get(index)?, index))
            }
            Self::Vector { items, .. } | Self::Array { items, .. } => Some((items, i)),
            _ => None,
        }
    }

    fn lengths(&self) -> Option<(usize, Option<usize>)> {
        match self {
            Self::Tuple { parts, rest, .. } => {
                let required = parts
                    .iter()
                    .filter(|part| !matches!(part, Self::Optional { .. }))
                    .count();
                Some((
                    required - usize::from(rest.is_some()),
                    rest.is_none().then_some(parts.len()),
                ))
            }
            Self::Vector { length, .. } | Self::Array { length, .. } => Some((
                length.unwrap_or_default() as usize,
                length.map(|n| n as usize),
            )),
            _ => None,
        }
    }
}

pub(crate) fn tuple_index(count: usize, rest: Option<usize>, i: usize, length: usize) -> usize {
    match rest {
        Some(at) if i >= at => at.max(count.saturating_sub(length - i)),
        _ => i,
    }
}

pub(super) fn tuple(want: &Shape, given: &Shape, rule: Match, trail: &[(&Shape, &Shape)]) -> bool {
    if matches!(given, Shape::Tuple { readonly: true, .. })
        && matches!(
            want,
            Shape::Tuple {
                readonly: false,
                ..
            }
        )
    {
        return false;
    }
    let (Some((least, most)), Some((min, max))) = (want.lengths(), given.lengths()) else {
        return false;
    };
    if min < least || most.is_some_and(|n| max.is_none_or(|m| m > n)) {
        return false;
    }
    let fixed = |shape: &Shape| match shape {
        Shape::Tuple { parts, .. } => parts.len() - 1,
        _ => 0,
    };
    let limit = max.unwrap_or_else(|| fixed(want) + fixed(given) + 1);
    (min..=limit).all(|length| {
        (0..length).all(|i| {
            let (Some((a, _)), Some((b, _))) =
                (want.tuple_part(i, length), given.tuple_part(i, length))
            else {
                return false;
            };
            let (a, optional) = match a {
                Shape::Optional { optional } => (&**optional, true),
                _ => (a, false),
            };
            let b = match b {
                Shape::Optional { optional: item }
                    if optional || a.matches_in(&Shape::Undefined, false, rule, trail) =>
                {
                    item
                }
                Shape::Optional { .. } => return false,
                _ => b,
            };
            a.matches_in(b, optional, rule, trail)
        })
    })
}

pub(crate) fn captures<'a>(texts: &[String], text: &'a str) -> Option<Vec<&'a str>> {
    let mut tail = text
        .strip_prefix(texts.first()?.as_str())?
        .strip_suffix(texts.last()?.as_str())?;
    let mut values = vec![];
    for sep in &texts[1..texts.len() - 1] {
        let at = if sep.is_empty() {
            tail.chars().next()?.len_utf8()
        } else {
            tail.find(sep)?
        };
        values.push(&tail[..at]);
        tail = &tail[at + sep.len()..];
    }
    values.push(tail);
    Some(values)
}

fn hole(kind: &Shape, text: &str, rule: Match) -> bool {
    match kind {
        Shape::String | Shape::Address => true,
        Shape::Number | Shape::Bigint => {
            let s = if *kind == Shape::Number {
                text.trim()
            } else {
                text.strip_prefix('-').unwrap_or(text)
            };
            if let Some(radix) = match s.get(..2) {
                Some("0x" | "0X") => Some(16),
                Some("0b" | "0B") => Some(2),
                Some("0o" | "0O") => Some(8),
                _ => None,
            } {
                return s.len() > 2 && s[2..].chars().all(|c| c.is_digit(radix));
            }
            if *kind == Shape::Number {
                return !text.is_empty()
                    && (s.is_empty() || s.parse::<f64>().is_ok_and(f64::is_finite));
            }
            s == "0"
                || !s.is_empty() && !s.starts_with('0') && s.bytes().all(|c| c.is_ascii_digit())
        }
        Shape::Boolean => matches!(text, "true" | "false"),
        Shape::Undefined => text == "undefined",
        Shape::Literal { literal } => match literal {
            Literal::String(value) => value == text,
            _ => serde_json::to_string(literal).unwrap() == text,
        },
        Shape::Union { union } => union.iter().any(|part| hole(part, text, rule)),
        _ => kind.matches(
            &Shape::Literal {
                literal: Literal::String(text.into()),
            },
            false,
            rule,
        ),
    }
}

pub(super) fn template(texts: &[String], parts: &[Shape], given: &Shape, rule: Match) -> bool {
    match given {
        Shape::Literal {
            literal: Literal::String(value),
        } => captures(texts, value).is_some_and(|values| {
            parts
                .iter()
                .zip(values)
                .all(|(part, text)| hole(part, text, rule))
        }),
        Shape::Template {
            texts: fixed,
            parts: holes,
        } => {
            let Some(first) = fixed[0].strip_prefix(&texts[0]) else {
                return false;
            };
            let Some(last) = fixed.last().unwrap().strip_suffix(texts.last().unwrap()) else {
                return false;
            };
            if parts == [Shape::String] {
                return true;
            }
            parts.len() == holes.len()
                && texts[1..parts.len()] == fixed[1..parts.len()]
                && parts
                    .iter()
                    .zip(holes)
                    .enumerate()
                    .all(|(i, (want, actual))| {
                        *want == Shape::String
                            || (i > 0 || first.is_empty())
                                && (i + 1 < parts.len() || last.is_empty())
                                && want.matches(actual, false, rule)
                    })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn comparing_trees_checks_the_fields_after_a_recursive_edge() {
        let tree = |id: usize, value: Shape| -> Shape {
            serde_json::from_value(
                json!({"type":"recursive","id":id,"body":{"type":"struct","fields":{
                    "children":{"type":"array","items":{"type":"reference","id":id}},
                    "value":value
                }}}),
            )
            .unwrap()
        };
        let strings = tree(1, Shape::String);
        assert!(strings.accepts(&tree(0, Shape::String)));
        assert!(!strings.accepts(&tree(1, Shape::Number)));
        assert!(!strings.sure_of(&tree(0, Shape::Any)));
    }

    #[test]
    fn a_template_restricts_text_in_the_middle_of_a_tuple() {
        let pattern = Shape::Template {
            texts: vec!["#".into(), "".into()],
            parts: vec![Shape::String],
        };
        let literal = |s: &str| Shape::Literal {
            literal: Literal::String(s.into()),
        };
        let tuple = |parts, rest| Shape::Tuple {
            parts,
            rest,
            readonly: false,
        };
        let input = tuple(
            vec![Shape::Boolean, pattern.clone(), Shape::Number],
            Some(1),
        );
        assert!(Shape::String.accepts(&pattern));
        assert!(input.accepts(&tuple(vec![Shape::Boolean, Shape::Number], None)));
        assert!(input.accepts(&tuple(
            vec![Shape::Boolean, literal("#a"), literal("#b"), Shape::Number],
            None
        )));
        for wrong in [Shape::String, literal("a")] {
            assert!(!input.accepts(&tuple(vec![Shape::Boolean, wrong, Shape::Number], None)));
        }
    }
}
