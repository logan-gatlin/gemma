use std::collections::{BTreeMap, HashSet};

use crate::{Literal, Ports, Shape};

const CHOICES: usize = 4;

pub fn plural(noun: &str) -> String {
    let before = noun.chars().rev().nth(1);
    match noun.strip_suffix('y') {
        _ if noun.ends_with("es") => noun.into(),
        Some(stem) if before.is_some_and(|c| !"aeiou".contains(c)) => format!("{stem}ies"),
        _ if ["s", "x", "ch", "sh"].iter().any(|end| noun.ends_with(end)) => format!("{noun}es"),
        _ => format!("{noun}s"),
    }
}

pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

pub fn misread(error: &serde_json::Error) -> String {
    let said = match error.is_eof() {
        true => "the end is missing".into(),
        false => error.to_string(),
    };
    let mut said = said
        .rsplit_once(" at line ")
        .map_or(&*said, |(said, _)| said);
    if said.starts_with("unknown ")
        && let Some((unknown, _)) = said.split_once(", expected ")
    {
        said = unknown;
    }
    format!("{said} in line {}", error.line())
}

pub fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match hours {
        0 => format!("{minutes}:{seconds:02}"),
        _ => format!("{hours}:{minutes:02}:{seconds:02}"),
    }
}

pub fn hundredths(seconds: f64) -> (u64, String) {
    let all = (seconds * 100. - 1e-6).ceil() as u64;
    let part = match all % 100 {
        0 => String::new(),
        part => format!(".{part:02}").trim_end_matches('0').to_owned(),
    };
    (all / 100, part)
}

pub fn moment(seconds: f64) -> String {
    let (whole, part) = hundredths(seconds);
    clock(whole) + &part
}

pub fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {}", plural(noun))
    }
}

pub fn short(n: usize) -> String {
    let unit = |by: usize, sign| match (n / by, n % by * 10 / by) {
        (whole @ ..10, tenth @ 1..) => format!("{whole}.{tenth}{sign}"),
        (whole, _) => format!("{whole}{sign}"),
    };
    match n {
        ..1_000 => n.to_string(),
        1_000..1_000_000 => unit(1_000, 'k'),
        _ => unit(1_000_000, 'M'),
    }
}

fn counted(names: Vec<String>) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for name in &names {
        *counts.entry(name).or_default() += 1;
    }
    let mut seen = HashSet::new();
    let first = names.iter().filter(|name| seen.insert(*name));
    first
        .map(|name| match counts[&**name] {
            1 => name.clone(),
            n => format!("{n} × {name}"),
        })
        .collect()
}

fn joined(mut names: Vec<String>, word: &str, most: usize) -> Option<String> {
    if names.len() > most {
        let rest = names.split_off(most - 1);
        names.push(format!("{} more", rest.len()));
    }
    let last = names.pop()?;
    Some(if names.is_empty() {
        last
    } else {
        format!("{} {word} {last}", names.join(", "))
    })
}

pub fn list(names: impl IntoIterator<Item = String>, most: usize) -> Option<String> {
    joined(names.into_iter().collect(), "and", most)
}

pub fn all(names: impl IntoIterator<Item = String>, most: usize) -> Option<String> {
    list(counted(names.into_iter().collect()), most)
}

fn there(item: &Shape) -> Shape {
    let Shape::Union { union } = item else {
        return item.clone();
    };
    let given = union.iter().filter(|shape| **shape != Shape::NULL);
    let mut union: Vec<_> = given.cloned().collect();
    match union.len() {
        1 => union.remove(0),
        _ => Shape::Union { union },
    }
}

struct Noun {
    bare: String,
    one: String,
    single: String,
    many: String,
}

impl Noun {
    fn mass(name: impl Into<String>) -> Self {
        let bare = name.into();
        Self {
            one: bare.clone(),
            single: bare.clone(),
            many: bare.clone(),
            bare,
        }
    }

    fn counted(name: &str, single: &str) -> Self {
        Self {
            single: single.into(),
            many: plural(single),
            ..Self::mass(name)
        }
    }

    fn thing(name: &str) -> Self {
        if plural(name) == name {
            return Self::mass(name);
        }
        let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
            "an"
        } else {
            "a"
        };
        Self {
            one: format!("{article} {name}"),
            ..Self::counted(name, name)
        }
    }

    fn set(name: String) -> Self {
        Self {
            single: format!("set of {name}"),
            many: format!("sets of {name}"),
            ..Self::mass(name)
        }
    }

    fn list(items: &str) -> Self {
        Self {
            one: format!("a list of {items}"),
            many: format!("lists of {items}"),
            ..Self::mass(format!("list of {items}"))
        }
    }

    fn of(shape: &Shape) -> Self {
        match shape {
            Shape::Any | Shape::One => Self::counted("anything", "value"),
            Shape::Number => Self::thing("number"),
            Shape::Boolean => Self::counted("true or false", "true or false value"),
            Shape::String | Shape::Address => Self::counted("text", "text"),
            Shape::Sound => Self::thing("sound"),
            Shape::Mesh { .. } => Self::thing("mesh"),
            Shape::Texture => Self::thing("image"),
            Shape::Vector {
                name: Some(name), ..
            }
            | Shape::Record {
                name: Some(name), ..
            } => Self::thing(name),
            Shape::Vector {
                length: Some(n @ 1..),
                ..
            } => Self::set(count(*n as usize, "number")),
            Shape::Array { items, length }
            | Shape::Points { items, length }
            | Shape::Vector { items, length, .. } => {
                let item = Self::of(&there(items));
                match length {
                    Some(0) => Self::thing("empty list"),
                    Some(1) => Self::list(&format!("1 {}", item.single)),
                    Some(n) => Self::list(&format!("{n} {}", item.many)),
                    None => Self::list(&item.many),
                }
            }
            Shape::Record { fields, .. } if fields.is_empty() => Self::thing("record"),
            Shape::Record { fields, .. } => {
                let names = fields.keys().cloned().collect();
                Self::set(joined(names, "and", CHOICES).unwrap_or_default())
            }
            Shape::Optional { optional } => Self::of(optional),
            Shape::Literal { literal } => Self::mass(match literal {
                Literal::String(text) => format!("“{text}”"),
                Literal::Number(n) => n.to_string(),
                Literal::Boolean(on) => on.to_string(),
                Literal::Null => "nothing".into(),
            }),
            Shape::Union { union } => Self::any_of(union),
        }
    }

    fn either(words: Vec<Self>) -> Self {
        let truth = Self::of(&Shape::Boolean);
        let join = |form: fn(&Self) -> &String| {
            let mut seen = HashSet::new();
            let words = words.iter().map(form).cloned();
            let mut words: Vec<_> = words.filter(|word| seen.insert(word.clone())).collect();
            let mut most = CHOICES;
            if let Some(place) = words.iter().position(|word| word == form(&truth)) {
                if words.len() > CHOICES {
                    words[place..].rotate_left(1);
                } else {
                    words.splice(place..=place, ["true".into(), "false".into()]);
                    most += 1;
                }
            }
            joined(words, "or", most).unwrap_or_default()
        };
        Self {
            bare: join(|word| &word.bare),
            one: join(|word| &word.one),
            single: join(|word| &word.single),
            many: join(|word| &word.many),
        }
    }

    fn any_of(union: &[Shape]) -> Self {
        let mut shapes: Vec<&Shape> = vec![];
        let mut next: Vec<_> = union.iter().rev().collect();
        while let Some(shape) = next.pop() {
            match shape {
                Shape::Union { union } => next.extend(union.iter().rev()),
                _ if shapes.contains(&shape) => {}
                _ => shapes.push(shape),
            }
        }
        let open = shapes.iter().find(|shape| matches!(shape, Shape::Any));
        if let Some(shape) = open.or(shapes.first().filter(|_| shapes.len() == 1)) {
            return Self::of(shape);
        }
        let item = |list: &Shape| match list.list() {
            Some((None, items)) => Some(there(items)),
            _ => None,
        };
        let alone = |item: &Shape| {
            let kinds = members(item);
            !kinds.is_empty() && kinds.iter().all(|kind| shapes.contains(kind))
        };
        let repeated = shapes.iter().filter_map(|shape| item(shape));
        let repeated: Vec<_> = repeated.filter(alone).collect();
        let among = |lists: &[Shape], shape: &Shape| {
            let mut kinds = lists.iter().flat_map(members);
            kinds.any(|kind| kind == shape)
        };
        let size = |shape: &Shape| match shape {
            Shape::Number => Some(1),
            Shape::Vector {
                length, name: None, ..
            } => *length,
            _ => None,
        };
        shapes.retain(|shape| {
            !among(&repeated, shape) && !item(shape).is_some_and(|item| repeated.contains(&item))
        });

        let mut words = vec![];
        if !repeated.is_empty() {
            let many = Self::any_of(&repeated).many;
            words.push(Self::mass(format!("one or more {many}")));
        }
        let sizes: Vec<_> = shapes.iter().filter_map(|shape| size(shape)).collect();
        if sizes.len() > 1 {
            shapes.retain(|shape| size(shape).is_none());
            let sizes = sizes.iter().map(u32::to_string).collect();
            let sizes = joined(sizes, "or", CHOICES).unwrap_or_default();
            words.push(Self::set(format!("{sizes} numbers")));
        }
        let open = |shape: &&Shape| match shape {
            Shape::Vector { name: Some(_), .. } => None,
            _ => item(shape),
        };
        let lists: Vec<_> = shapes.iter().filter_map(open).collect();
        shapes.retain(|shape| !among(&lists, shape));
        if lists.len() > 1 {
            shapes.retain(|shape| open(shape).is_none());
            words.push(Self::list(&Self::any_of(&lists).many));
        }
        words.extend(shapes.into_iter().map(Self::of));
        Self::either(words)
    }
}

pub fn kind(shape: &Shape) -> String {
    Noun::of(shape).bare
}

pub fn a_kind(shape: &Shape) -> String {
    Noun::of(shape).one
}

fn lacking<'a>(expected: &'a Shape, actual: &Shape) -> Option<&'a str> {
    let missing = |fields: &'a Ports, whole: fn(Ports) -> Shape| {
        let taken = |(key, shape): &(&String, &Shape)| {
            let part = Ports::from([((*key).clone(), (*shape).clone())]);
            whole(part).accepts(actual)
        };
        fields.iter().find(|field| !taken(field))
    };
    let field = match (expected, actual) {
        (Shape::Union { union }, _) => {
            return union.iter().find_map(|shape| lacking(shape, actual));
        }
        (Shape::Mesh { mesh }, Shape::Mesh { .. }) => missing(mesh, |mesh| Shape::Mesh { mesh }),
        (
            Shape::Record {
                fields,
                name: Some(name),
                ..
            },
            Shape::Record {
                name: Some(given), ..
            },
        ) if name == given => missing(fields, |fields| Shape::Record {
            fields,
            name: None,
            word: None,
        }),
        _ => match (expected.list(), actual.list()) {
            (Some((_, items)), Some((_, given))) => return lacking(items, given),
            (Some((_, items)), None) => return lacking(items, actual),
            (None, Some((_, given))) => return lacking(expected, given),
            _ => None,
        },
    };
    field.map(|(key, _)| key.as_str())
}

fn members(shape: &Shape) -> Vec<&Shape> {
    match shape {
        Shape::Union { union } => union.iter().flat_map(members).collect(),
        Shape::Optional { optional } => members(optional),
        &Shape::NULL => vec![],
        _ => vec![shape],
    }
}

struct Only {
    noun: Noun,
    alone: bool,
    listed: bool,
}

impl Only {
    fn of(shape: &Shape) -> Option<Self> {
        let mut found: Option<Self> = None;
        for member in members(shape) {
            let only = match member {
                Shape::Any | Shape::One => return None,
                Shape::Array { items, .. }
                | Shape::Points { items, .. }
                | Shape::Vector {
                    items, name: None, ..
                } => Self {
                    alone: false,
                    listed: true,
                    ..Self::of(items)?
                },
                _ => Self {
                    noun: Noun::of(member),
                    alone: true,
                    listed: false,
                },
            };
            match &mut found {
                Some(same) if same.noun.many != only.noun.many => return None,
                Some(same) => {
                    same.alone |= only.alone;
                    same.listed |= only.listed;
                }
                None => found = Some(only),
            }
        }
        found
    }
}

fn wanted(shape: &Shape) -> Option<String> {
    let only = Only::of(shape)?;
    Some(match (only.alone, only.listed) {
        (true, true) => only.noun.many,
        (true, false) => only.noun.one,
        _ => a_kind(shape),
    })
}

fn arrival(expected: &Shape, actual: &Shape) -> Noun {
    let refused = |shape| {
        members(shape)
            .into_iter()
            .find(|kind| !expected.takes(kind))
    };
    let wanted = members(expected);
    let given = refused(actual).unwrap_or(actual);
    match given {
        Shape::Array { items, .. } | Shape::Points { items, .. } => {
            let sized = |kind: &&Shape| kind.list().is_some_and(|(_, part)| part.accepts(items));
            match refused(items).filter(|_| !wanted.iter().any(sized)) {
                Some(item) => Noun::mass(arrival(expected, item).many),
                None => Noun::of(given),
            }
        }
        Shape::Record { name: None, .. } => Noun::thing("record"),
        Shape::Literal { literal }
            if !wanted
                .iter()
                .any(|kind| matches!(kind, Shape::Literal { .. })) =>
        {
            Noun::of(&match literal {
                Literal::String(_) => Shape::String,
                Literal::Number(_) => Shape::Number,
                Literal::Boolean(_) => Shape::Boolean,
                Literal::Null => Shape::NULL,
            })
        }
        _ => Noun::of(given),
    }
}

pub fn refusal(taker: &str, port: &str, expected: &Shape, actual: &Shape) -> String {
    if let Some(part) = lacking(expected, actual) {
        let mut whole = actual;
        while let Some((_, items)) = whole.list() {
            whole = items;
        }
        return format!("{taker} needs {} with “{part}”.", a_kind(whole));
    }
    let given = arrival(expected, actual).one;
    match wanted(expected) {
        Some(wanted) => format!("{port} takes {wanted}, not {given}."),
        None => format!("{taker} can't use {given} here."),
    }
}

pub fn kind_of(name: &str, shape: &Shape) -> Option<String> {
    let mut shape = shape.clone();
    if let Shape::Union { union } = &mut shape {
        union.retain(|shape| *shape != Shape::NULL);
    }
    let kind = kind(&shape);
    (shape != Shape::NULL && !kind.eq_ignore_ascii_case(name)).then_some(kind)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mention {
    One(Shape),
    Many(Shape),
}

fn mentioned(shape: &str) -> serde_json::Result<String> {
    let shape: String = serde_json::from_str(&format!("\"{shape}\""))?;
    let words = match serde_json::from_str(&shape)? {
        Mention::One(shape) => Noun::of(&shape).one,
        Mention::Many(shape) => Noun::of(&shape).many,
    };
    let words = serde_json::to_string(&words)?;
    Ok(words[1..words.len() - 1].to_owned())
}

pub(crate) fn spell(json: Vec<u8>) -> Vec<u8> {
    const MARKS: [char; 2] = ['\u{e000}', '\u{e001}'];
    let Ok(mut rest) = std::str::from_utf8(&json) else {
        return json;
    };
    if !rest.contains(MARKS[0]) {
        return json;
    }
    let mut said = String::with_capacity(rest.len());
    while let Some((before, after)) = rest.split_once(MARKS[0]) {
        said.push_str(before);
        let words = after.split_once(MARKS[1]);
        let words = words.and_then(|(shape, after)| Some((mentioned(shape).ok()?, after)));
        rest = match &words {
            Some((words, after)) => {
                said.push_str(words);
                after
            }
            None => {
                said.push(MARKS[0]);
                after
            }
        };
    }
    said.push_str(rest);
    said.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn many_names_fit_on_one_line() {
        let list = |names: &[&str]| all(names.iter().map(|name| (*name).into()), 3);
        assert_eq!(list(&[]), None);
        assert_eq!(list(&["Image"]).unwrap(), "Image");
        assert_eq!(list(&["Mix", "Image", "Mix"]).unwrap(), "2 × Mix and Image");
        assert_eq!(list(&["A", "B", "C"]).unwrap(), "A, B and C");
        assert_eq!(list(&["A", "B", "C", "D"]).unwrap(), "A, B and 2 more");
    }

    #[test]
    fn shapes_in_a_text_become_words() {
        let mark = |form: &str, shape| {
            let shape = json!({ form: shape });
            format!("\u{e000}{shape}\u{e001}")
        };
        let place = json!({"type": "struct", "fields": {"a\"b": {"type": "number"}}});
        for (text, words) in [
            ("no shape \u{e000}".into(), "no shape \u{e000}".into()),
            ("\u{e000}\u{e001}".into(), "\u{e000}\u{e001}".into()),
            (
                format!(
                    "{} or {}",
                    mark("one", json!({"type": "number"})),
                    mark("many", place)
                ),
                "a number or sets of a\"b".to_owned(),
            ),
        ] {
            let json = serde_json::to_vec(&json!({ "text": text })).unwrap();
            let said: serde_json::Value = serde_json::from_slice(&spell(json)).unwrap();
            assert_eq!(said, json!({ "text": words }));
        }
    }

    #[test]
    fn misread_files_tell_what_is_wrong_and_in_which_line() {
        let said = |text| misread(&serde_json::from_str::<crate::Endpoint>(text).unwrap_err());
        assert_eq!(said("{\n\"node\":"), "the end is missing in line 2");
        assert_eq!(said("{\n\"node\" 1}"), "expected `:` in line 2");
        let wrong = "unknown field `nose` in line 1";
        assert_eq!(said(r#"{"nose":1}"#), wrong);
    }

    #[test]
    fn long_counts_stay_short() {
        let shown = [7, 999, 1000, 1536, 12_345, 999_999, 16_777_216].map(short);
        assert_eq!(shown, ["7", "999", "1k", "1.5k", "12k", "999k", "16M"]);
    }

    #[test]
    fn a_refusal_names_what_came_and_not_every_type() {
        let list = |items| json!({"type": "array", "items": items});
        let color = |length| json!({"type": "vector", "length": length, "items": {"type": "number"}, "name": "color"});
        let numbers =
            |length| json!({"type": "vector", "length": length, "items": {"type": "number"}});
        let any = |union: &[serde_json::Value]| json!({ "type": "union", "union": union });
        let null = json!({"type": "literal", "literal": null});
        let small = json!({"type": "texture"});
        let mesh = |parts: &[&str]| {
            let parts = parts
                .iter()
                .map(|part| (part.to_string(), list(json!({"type": "number"}))));
            json!({"type": "mesh", "mesh": parts.collect::<serde_json::Map<_, _>>()})
        };
        let (number, text) = (json!({"type": "number"}), json!({"type": "string"}));
        let paint = any(&[color(3), color(4)]);
        let several = any(&[
            number.clone(),
            numbers(2),
            numbers(3),
            json!({"type": "boolean"}),
            paint.clone(),
        ]);
        for (takes, gives, said) in [
            (&number, &text, "Rate takes a number, not text."),
            (
                &several,
                &list(text.clone()),
                "Smooth can't use texts here.",
            ),
            (
                &several,
                &list(any(&[number.clone(), text.clone(), null])),
                "Smooth can't use texts here.",
            ),
            (
                &several,
                &list(list(small.clone())),
                "Smooth can't use images here.",
            ),
            (
                &several,
                &json!({"type": "literal", "literal": "a"}),
                "Smooth can't use text here.",
            ),
            (
                &paint,
                &list(number.clone()),
                "Rate takes a color, not a list of numbers.",
            ),
            (&paint, &numbers(2), "Rate takes a color, not 2 numbers."),
            (
                &list(paint.clone()),
                &list(small),
                "Rate takes a list of colors, not images.",
            ),
            (
                &any(&[number.clone(), list(number.clone())]),
                &list(paint.clone()),
                "Rate takes numbers, not a list of colors.",
            ),
            (
                &any(&[number.clone(), numbers(2)]),
                &json!({"type": "struct", "fields": {"x": {"type": "number"}}}),
                "Rate takes numbers, not a record.",
            ),
            (
                &mesh(&["at", "normals"]),
                &list(mesh(&["at"])),
                "Smooth needs a mesh with “normals”.",
            ),
        ] {
            let [takes, gives] =
                [takes, gives].map(|shape| serde_json::from_value(shape.clone()).unwrap());
            assert_eq!(refusal("Smooth", "Rate", &takes, &gives), said);
        }
    }

    #[test]
    fn types_read_like_words() {
        let numbers =
            |length| json!({"type": "vector", "length": length, "items": {"type": "number"}});
        let color = |length| json!({"type": "vector", "length": length, "items": {"type": "number"}, "name": "color"});
        let list = |items| json!({"type": "array", "items": items});
        let sized = |length, items| json!({"type": "array", "length": length, "items": items});
        let choice = |names: &[&str]| {
            let names = names
                .iter()
                .map(|name| json!({ "type": "literal", "literal": name }));
            json!({"type": "union", "union": names.collect::<Vec<_>>()})
        };
        let picture = json!({"type": "texture"});
        let place = json!({"type": "struct", "fields": {"x": {"type": "number"}, "y": {"type": "number"}}, "name": "place"});
        let named =
            |name| json!({"type": "struct", "fields": {"at": numbers(json!(3))}, "name": name});
        let (lines, object, lens) = (named("lines"), named("object"), named("lens"));
        let mesh = json!({"type": "mesh", "mesh": {"position": numbers(json!(3))}});
        for (shape, bare, one) in [
            (json!({"type": "number"}), "number", "a number"),
            (json!({"type": "boolean"}), "true or false", "true or false"),
            (numbers(json!(3)), "3 numbers", "3 numbers"),
            (
                list(json!({"type": "number"})),
                "list of numbers",
                "a list of numbers",
            ),
            (
                sized(3, json!({"type": "number"})),
                "list of 3 numbers",
                "a list of 3 numbers",
            ),
            (
                sized(2, json!({"type": "string"})),
                "list of 2 texts",
                "a list of 2 texts",
            ),
            (
                sized(1, json!({"type": "boolean"})),
                "list of 1 true or false value",
                "a list of 1 true or false value",
            ),
            (
                sized(1, numbers(json!(3))),
                "list of 1 set of 3 numbers",
                "a list of 1 set of 3 numbers",
            ),
            (
                list(numbers(json!(2))),
                "list of sets of 2 numbers",
                "a list of sets of 2 numbers",
            ),
            (
                json!({"type": "union", "union": [color(3), color(4)]}),
                "color",
                "a color",
            ),
            (
                json!({"type": "union", "union": [color(3), color(4), list(json!({"type": "union", "union": [color(3), color(4), {"type": "literal", "literal": null}]}))]}),
                "one or more colors",
                "one or more colors",
            ),
            (
                json!({"type": "union", "union": [{"type": "number"}, numbers(json!(2)), numbers(json!(3))]}),
                "1, 2 or 3 numbers",
                "1, 2 or 3 numbers",
            ),
            (
                json!({"type": "union", "union": [picture, list(json!({"type": "union", "union": [picture, {"type": "literal", "literal": null}]}))]}),
                "one or more images",
                "one or more images",
            ),
            (
                json!({"type": "union", "union": [{"type": "number"}, {"type": "boolean"}, {"type": "literal", "literal": null}]}),
                "number, true, false or nothing",
                "a number, true, false or nothing",
            ),
            (
                json!({"type": "union", "union": [{"type": "number"}, picture, {"type": "string"}, {"type": "boolean"}]}),
                "number, image, text, true or false",
                "a number, an image, text, true or false",
            ),
            (
                list(
                    json!({"type": "union", "union": [{"type": "number"}, {"type": "boolean"}, {"type": "string"}, picture, {"type": "sound"}]}),
                ),
                "list of numbers, texts, images or 2 more",
                "a list of numbers, texts, images or 2 more",
            ),
            (
                json!({"type": "union", "union": [place, list(place.clone())]}),
                "one or more places",
                "one or more places",
            ),
            (
                list(
                    json!({"type": "union", "union": [mesh, lines, object, {"type": "literal", "literal": null}]}),
                ),
                "list of meshes, lines or objects",
                "a list of meshes, lines or objects",
            ),
            (
                json!({"type": "union", "union": [{"type": "any"}, list(json!({"type": "struct", "fields": {}}))]}),
                "anything",
                "anything",
            ),
            (
                list(json!({"type": "struct", "fields": {}})),
                "list of records",
                "a list of records",
            ),
            (
                json!({"type": "union", "union": [lines, object]}),
                "lines or object",
                "lines or an object",
            ),
            (
                json!({"type": "optional", "optional": {"type": "union", "union": [lens, list(lens.clone())]}}),
                "one or more lenses",
                "one or more lenses",
            ),
            (
                json!({"type": "union", "union": [list(place.clone()), list(json!({"type": "union", "union": [lens, {"type": "literal", "literal": null}]}))]}),
                "list of places or lenses",
                "a list of places or lenses",
            ),
            (
                list(
                    json!({"type": "union", "union": [place, {"type": "number"}, numbers(json!(null))]}),
                ),
                "list of one or more numbers or places",
                "a list of one or more numbers or places",
            ),
            (
                json!({"type": "union", "union": [lens, list(json!({"type": "union", "union": [lens, object]})), list(place)]}),
                "list of lenses, objects or places",
                "a list of lenses, objects or places",
            ),
            (
                choice(&["a", "b", "c", "d", "e"]),
                "“a”, “b”, “c” or 2 more",
                "“a”, “b”, “c” or 2 more",
            ),
        ] {
            let shape: Shape = serde_json::from_value(shape).unwrap();
            assert_eq!((&*kind(&shape), &*a_kind(&shape)), (bare, one));
        }
        let camera = |depth| {
            let shape = json!({"type": "struct", "fields": {"at": numbers(json!(3)), "depth": depth}, "name": "camera"});
            serde_json::from_value::<Shape>(shape).unwrap()
        };
        let given = [
            camera(json!({"type": "number"})),
            camera(json!({"type": "boolean"})),
        ];
        assert_eq!(lacking(&given[0], &given[1]), Some("depth"));
        assert_eq!(lacking(&given[0], &given[0]), None);
        let picture = serde_json::from_value(picture).unwrap();
        assert_eq!(kind_of("Image", &picture), None);
        assert_eq!(kind_of("Shape", &picture).unwrap(), "image");
        let size = json!({ "type": "union", "union": [{"type": "number"}, { "type": "literal", "literal": null }] });
        let size = serde_json::from_value(size).unwrap();
        assert_eq!(kind_of("Size", &size).unwrap(), "number");
        assert_eq!(kind_of("Selected", &Shape::NULL), None);
        assert_eq!(plural("entry"), "entries");
        assert_eq!(plural("lens"), "lenses");
        assert_eq!(plural("lines"), "lines");
        assert_eq!(plural("array"), "arrays");
    }
}
