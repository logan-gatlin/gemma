use super::display::Display;
use gemma::Numbered;
use serde::{
    Deserialize, Deserializer,
    de::{self, value},
};
use serde_json::{Value, value::RawValue};
use std::{
    any::Any,
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    fmt,
    marker::PhantomData,
    ops::Deref,
    sync::Arc,
};

pub trait Part: Send + Sync + Sized + 'static {
    const EXPECTED: &'static str;

    fn decode<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error>;

    fn sequence<'de, A: de::SeqAccess<'de>>(seq: A) -> Result<Arc<Self>, A::Error> {
        Self::decode(value::SeqAccessDeserializer::new(seq)).map(Arc::new)
    }
}

#[derive(Default)]
pub struct Shared<T>(pub Arc<T>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<'de, T: Part> Deserialize<'de> for Shared<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor<T>(PhantomData<T>);

        impl<'de, T: Part> de::Visitor<'de> for Visitor<T> {
            type Value = Arc<T>;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str(T::EXPECTED)
            }

            fn visit_u64<E: de::Error>(self, number: u64) -> Result<Arc<T>, E> {
                find(number)
                    .ok_or_else(|| E::invalid_type(de::Unexpected::Unsigned(number), &self))?
                    .map_err(E::custom)
            }

            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Arc<T>, A::Error> {
                T::decode(value::MapAccessDeserializer::new(map)).map(Arc::new)
            }

            fn visit_seq<A: de::SeqAccess<'de>>(self, seq: A) -> Result<Arc<T>, A::Error> {
                T::sequence(seq)
            }
        }

        d.deserialize_any(Visitor(PhantomData)).map(Self)
    }
}

type Prints = Numbered<Arc<Vec<u8>>>;

#[derive(Default)]
struct Parts {
    json: Numbered<Arc<RawValue>>,
    prints: Prints,
    decoded: HashMap<u32, (Arc<RawValue>, Arc<dyn Any + Send + Sync>)>,
    explaining: bool,
    #[cfg(test)]
    attempts: usize,
}

thread_local! {
    static PARTS: RefCell<Parts> = RefCell::default();
}

pub fn print(number: u32) -> Option<Arc<Vec<u8>>> {
    PARTS.with_borrow(|parts| parts.prints.get(&number).cloned())
}

fn find<T: Part>(number: u64) -> Option<Result<Arc<T>, serde_json::Error>> {
    let number = u32::try_from(number).ok()?;
    let (json, known, explaining) = PARTS.with_borrow(|parts| {
        let json = parts.json.get(&number)?;
        let known = parts.decoded.get(&number);
        let known = known.filter(|(old, _)| Arc::ptr_eq(old, json));
        Some((
            json.clone(),
            known.and_then(|(_, part)| part.clone().downcast().ok()),
            parts.explaining,
        ))
    })?;
    Some(known.map_or_else(
        || {
            #[cfg(test)]
            PARTS.with_borrow_mut(|parts| parts.attempts += 1);
            let part = if explaining {
                T::decode(serde_json::from_str::<Value>(json.get())?)
            } else {
                T::decode(&mut serde_json::Deserializer::from_str(json.get()))
            }
            .map(Arc::new)?;
            PARTS.with_borrow_mut(|parts| {
                parts.decoded.insert(number, (json, part.clone()));
            });
            Ok(part)
        },
        Ok,
    ))
}

#[derive(Default)]
pub struct Displays {
    parts: Parts,
    displays: HashMap<String, (Arc<RawValue>, Arc<Display>)>,
}

impl Displays {
    pub fn decode(
        &mut self,
        displays: BTreeMap<String, Arc<RawValue>>,
        parts: Numbered<Arc<RawValue>>,
        prints: Prints,
    ) -> BTreeMap<String, Arc<Display>> {
        self.parts.json = parts;
        self.parts.prints = prints;
        PARTS.set(std::mem::take(&mut self.parts));
        let next = displays
            .into_iter()
            .map(|(id, json)| {
                if let Some((old, display)) = self.displays.get(&id)
                    && Arc::ptr_eq(old, &json)
                {
                    return (id, display.clone());
                }
                let mut display = serde_json::from_str(json.get())
                    .or_else(|_| {
                        PARTS.with_borrow_mut(|parts| parts.explaining = true);
                        let result =
                            serde_json::from_str(json.get()).and_then(serde_json::from_value);
                        PARTS.with_borrow_mut(|parts| parts.explaining = false);
                        result
                    })
                    .unwrap_or_else(|e| Display::failed(&e));
                display.source = Some(json.clone());
                let display = Arc::new(display);
                self.displays.insert(id.clone(), (json, display.clone()));
                (id, display)
            })
            .collect();
        self.parts = PARTS.take();
        self.parts.json = Numbered::default();
        self.parts.prints = Numbered::default();
        self.displays
            .retain(|_, (json, _)| Arc::strong_count(json) > 2);
        self.parts
            .decoded
            .retain(|_, (json, _)| Arc::strong_count(json) > 1);
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::surface::Drawing;
    use serde_json::json;

    fn raw(value: Value) -> Arc<RawValue> {
        serde_json::value::to_raw_value(&value).unwrap().into()
    }

    fn display(root: Value) -> Arc<RawValue> {
        raw(json!({"card":{"root":root}}))
    }

    fn drawing(display: &Display) -> &Drawing {
        let surface = display.card.as_ref().unwrap();
        surface.root.canvas.as_ref().unwrap()
    }

    #[test]
    fn moving_fields_match_the_whole_card_even_after_a_skipped_frame() {
        use std::time::Duration;
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.ts"), Duration::from_secs(2))
                .unwrap();
        engine.register_at("meter", r#"import { field, knob, plate, row } from "@gemma/ui";
            export default {
                outputs: { time: number({ unit: "s" }), angle: number() },
                execute: () => ({ time: performance.now() / 1000 + 0.9, angle: performance.now() / 200 }),
                display: () => plate(row(field("time"), knob("angle")))
            }"#, None).unwrap();
        let graph = serde_json::from_value(json!({"nodes":{"n":{"kind":"meter"}}})).unwrap();
        let mut live = engine.live(&graph).unwrap();
        let ids = ["n".into()];
        let mut presenter = gemma::Presenter::default();
        let mut displays = Displays::default();
        let mut reference = gemma::Presenter::default();
        for time in [0, 25, 50, 100, 125] {
            live.advance_to(Duration::from_millis(time), 32).unwrap();
            let frame = live.prepare_frame(&ids, None, false)(&mut presenter).unwrap();
            if time == 25 {
                continue;
            }
            let next = displays.decode(frame.displays, frame.parts, frame.prints);
            let whole = live.prepare_preview(&ids, None, false)(&mut reference).unwrap();
            let expected: Display = serde_json::from_value(whole.displays["n"].clone()).unwrap();
            let card = &next["n"];
            assert_eq!(card.error, None);
            assert!(
                card.card.is_some() && card.card == expected.card,
                "{time} ms"
            );
        }
    }

    #[test]
    fn numbered_parts_are_decoded_once_and_shared_between_frames() {
        let path = |d: &str| raw(json!({"op":"path","d":d,"stroke":"#ffffff"}));
        let canvas = |needle: u32| {
            display(json!({"style":3,"canvas":{"width":10,"height":10,"commands":[1,needle]}}))
        };
        let mut parts = HashMap::from([
            (1, path("M0 0L9 9")),
            (2, path("M0 0L1 5")),
            (3, raw(json!({"opacity":0.5}))),
            (
                5,
                raw(json!({"canvas":{"width":10,"height":10,"commands":[1]}})),
            ),
        ]);
        let mut displays = Displays::default();
        let first = canvas(2);
        let still = display(json!(5));
        let frame = [("a".to_owned(), first), ("b".into(), still.clone())];
        let one = displays.decode(frame.into(), parts.clone().into(), Numbered::default());
        assert_eq!(drawing(&one["a"]).commands.len(), 2);
        assert!(Arc::ptr_eq(
            &drawing(&one["a"]).commands[0].0,
            &drawing(&one["b"]).commands[0].0
        ));

        parts.remove(&2);
        parts.insert(4, path("M0 0L2 5"));
        let frame = [("a".to_owned(), canvas(4)), ("b".into(), still)];
        let two = displays.decode(frame.into(), parts.clone().into(), Numbered::default());
        assert!(Arc::ptr_eq(&one["b"], &two["b"]));
        let (before, after) = (drawing(&one["a"]), drawing(&two["a"]));
        assert!(Arc::ptr_eq(&before.commands[0].0, &after.commands[0].0));
        assert!(before.commands[1] != after.commands[1]);

        parts.insert(1, path("M5 5L6 6"));
        let three = displays.decode(
            [("a".to_owned(), canvas(4))].into(),
            parts.into(),
            Numbered::default(),
        );
        assert!(drawing(&three["a"]).commands[0] != before.commands[0]);
    }

    #[test]
    fn a_bad_style_costs_at_most_two_reads_per_box() {
        for depth in [1, 8, 15] {
            let mut parts = HashMap::from([
                (0, raw(json!({"opacity":-1}))),
                (1, raw(json!({"style":0}))),
            ]);
            for id in 2..=depth + 1 {
                parts.insert(id, raw(json!({"children":[id - 1]})));
            }
            let mut reader = Displays::default();
            let frame = reader.decode(
                [("n".into(), display(json!(depth + 1)))].into(),
                parts.into(),
                Numbered::default(),
            );
            assert_eq!(
                frame["n"].error.as_deref(),
                Some("invalid GPUI layout, opacity, or text size")
            );
            assert!(reader.parts.attempts <= 2 * (depth as usize + 2));
        }
    }

    #[test]
    fn a_bad_part_reads_like_the_same_mistake_written_in_place() {
        for (part, root) in [
            (
                json!({"opacity":-1}),
                (|style: Value| json!({"style":style})) as fn(Value) -> Value,
            ),
            (json!({"dipslay":"Flex"}), |style| json!({"hover":style})),
            (json!({"txet":"a"}), |root| root),
            (json!(5), |style| json!({"style":style})),
            (json!("wide"), |style| json!({"style":style})),
            (
                json!({"op":"path","d":"M0 0L23"}),
                |command| json!({"canvas":{"width":1,"height":1,"commands":[command]}}),
            ),
            (
                json!({"op":"rect","x":0,"y":0,"width":-1,"height":2}),
                |command| json!({"canvas":{"width":1,"height":1,"commands":[command]}}),
            ),
            (
                json!({"markup":"<svg/>","width":0,"height":2}),
                |image| json!({"image":image}),
            ),
        ] {
            let read = |root, parts: HashMap<u32, Arc<RawValue>>| {
                Displays::default().decode(
                    [("n".to_owned(), display(root))].into(),
                    parts.into(),
                    Numbered::default(),
                )["n"]
                    .error
                    .clone()
                    .unwrap()
            };
            let numbered = read(root(json!(1)), [(1, raw(part.clone()))].into());
            let direct: Result<Display, _> =
                serde_json::from_str::<Value>(display(root(part)).get())
                    .and_then(serde_json::from_value);
            let direct = direct.err().unwrap();
            assert_eq!(numbered, direct.to_string());
        }
    }
}
