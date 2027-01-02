use super::{display::Display, surface::Root};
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
    sync::{Arc, Weak},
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
type CachedPart = (Weak<RawValue>, Weak<dyn Any + Send + Sync>);

#[derive(Default)]
struct Parts {
    json: Numbered<Arc<RawValue>>,
    prints: Prints,
    decoded: HashMap<u64, CachedPart>,
    field_layout: Option<Root>,
    explaining: bool,
    #[cfg(test)]
    attempts: usize,
}

thread_local! {
    static PARTS: RefCell<Parts> = RefCell::default();
}

pub fn print(number: u64) -> Option<Arc<Vec<u8>>> {
    PARTS.with_borrow(|parts| parts.prints.get(&number).cloned())
}

pub fn field_layout(base: &Root) {
    PARTS.with_borrow_mut(|parts| {
        if !parts.decoded.is_empty() {
            parts.field_layout = Some(base.clone());
        }
    });
}

fn find<T: Part>(number: u64) -> Option<Result<Arc<T>, serde_json::Error>> {
    let (json, known, explaining) = PARTS.with_borrow(|parts| {
        let json = parts.json.get(&number)?;
        let known = parts.decoded.get(&number);
        let known = known.filter(|(old, _)| std::ptr::eq(old.as_ptr(), Arc::as_ptr(json)));
        Some((
            json.clone(),
            known.and_then(|(_, part)| part.upgrade()?.downcast().ok()),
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
                let decoded = Arc::downgrade(&part);
                parts
                    .decoded
                    .insert(number, (Arc::downgrade(&json), decoded));
            });
            Ok(part)
        },
        Ok,
    ))
}

#[derive(Default)]
pub struct Displays {
    until_sweep: usize,
    parts: Parts,
    displays: HashMap<String, Weak<Display>>,
}

impl Displays {
    pub fn decode(
        &mut self,
        displays: BTreeMap<String, Arc<RawValue>>,
        parts: Numbered<Arc<RawValue>>,
        prints: Prints,
    ) -> BTreeMap<String, Arc<Display>> {
        self.until_sweep = self.until_sweep.saturating_sub(displays.len());
        self.parts.json = parts;
        self.parts.prints = prints;
        PARTS.set(std::mem::take(&mut self.parts));
        let next = displays
            .into_iter()
            .map(|(id, json)| {
                if let Some(display) = self.displays.get(&id).and_then(Weak::upgrade)
                    && display
                        .source
                        .as_ref()
                        .is_some_and(|old| Arc::ptr_eq(old, &json))
                {
                    return (id, display);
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
                display.source = Some(json);
                display.field_layout = PARTS
                    .with_borrow_mut(|parts| parts.field_layout.take())
                    .filter(|_| display.card.is_some());
                let display = Arc::new(display);
                self.displays.insert(id.clone(), Arc::downgrade(&display));
                (id, display)
            })
            .collect();
        self.parts = PARTS.take();
        self.parts.json = Numbered::default();
        self.parts.prints = Numbered::default();
        if self.until_sweep == 0 {
            self.displays
                .retain(|_, display| display.strong_count() > 0);
            self.parts
                .decoded
                .retain(|_, (_, part)| part.strong_count() > 0);
            self.until_sweep = self.displays.len();
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::surface::Drawing;
    use crate::fixture::Fixture;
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
    fn an_edit_only_delivers_changed_cards_until_a_frame_is_missed() {
        let mut engine = gemma::Engine::for_editor(
            include_str!("../prelude.ts"),
            std::time::Duration::from_secs(2),
        )
        .unwrap();
        engine
            .fixture(
                "meter",
                r#"export default class {
                    level = 1;
                    static test = 'fields level:number; in level; out value:number';
                    execute({ level }) { return { value: level }; }
                    display(_, answer) { return gp.text(String(answer?.value)); }
                }"#,
            )
            .unwrap();
        let mut graph: gemma::Graph = serde_json::from_value(json!({"nodes":{
            "a":{"kind":"meter"}, "b":{"kind":"meter"}
        }}))
        .unwrap();
        let mut live = engine.live(&graph).unwrap();
        let mut presenter = gemma::Presenter::default();
        let ids = Arc::<[String]>::from(["a".into(), "b".into()]);
        let mut draw = |live: &mut gemma::LiveGraph, layout, basis: &gemma::Basis| {
            live.advance_to(std::time::Duration::ZERO, 1).unwrap();
            live.prepare_changes(
                ids.clone(),
                None,
                layout,
                Default::default(),
                basis.ticket(),
            )(&mut presenter)
            .unwrap()
        };
        let mut basis = draw(&mut live, false, &Default::default()).basis;
        graph.nodes[0].name = Some("New name".into());
        live.update(&graph).unwrap();
        let same = draw(&mut live, true, &basis);
        assert!(same.displays.is_empty());
        assert!(basis.update(same.basis));
        graph.nodes[0].config.insert("level".into(), json!(7));
        live.update(&graph).unwrap();
        let lost = draw(&mut live, true, &basis);
        assert_eq!(
            lost.displays.keys().map(String::as_str).collect::<Vec<_>>(),
            ["a"]
        );
        let next = draw(&mut live, false, &basis);
        assert_eq!(next.displays["a"].get(), lost.displays["a"].get());
    }

    #[test]
    fn an_unseen_change_is_sent_again_before_skipping_still_cards() {
        use std::time::Duration;
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.ts"), Duration::from_secs(2))
                .unwrap();
        engine
            .fixture(
                "meter",
                r#"import { field, plate } from "@gemma/ui";
            export default class {
                static test = 'out value:number';
                execute() { return { value: performance.now() >= 50 ? 1 : 0 }; }
                display() { return plate(field(">value")); }
            }"#,
            )
            .unwrap();
        let graph = serde_json::from_value(json!({"nodes":{"n":{"kind":"meter"}}})).unwrap();
        let mut live = engine.live(&graph).unwrap();
        let ids = ["n".into()];
        let mut presenter = gemma::Presenter::default();
        let mut basis = gemma::Basis::default();
        let mut draw = |live: &mut gemma::LiveGraph, ids: &[String], view, basis: &gemma::Basis| {
            live.prepare_changes(ids.into(), None, false, view, basis.ticket())(&mut presenter)
                .unwrap()
        };
        live.advance_to(Duration::ZERO, 8).unwrap();
        let first = draw(&mut live, &ids, Default::default(), &basis);
        let mut other = gemma::Basis::default();
        other.update(first.basis.clone());
        let duplicate = first.basis.clone();
        basis.update(first.basis);
        live.advance_to(Duration::from_millis(25), 8).unwrap();
        let still = draw(&mut live, &ids, Default::default(), &basis);
        assert!(still.displays.is_empty());
        basis.update(still.basis);
        live.advance_to(Duration::from_millis(100), 16).unwrap();
        live.leave(ids.clone());
        let deferred = draw(&mut live, &ids, Default::default(), &basis);
        assert!(!deferred.looked.contains_key("n"));
        assert!(basis.update(deferred.basis));
        let lost = draw(&mut live, &ids, Default::default(), &basis);
        assert_ne!(lost.displays["n"].get(), first.displays["n"].get());
        let next = draw(&mut live, &ids, Default::default(), &basis);
        assert_eq!(next.displays["n"].get(), lost.displays["n"].get());
        basis.update(next.basis);
        let pending = draw(&mut live, &ids, Default::default(), &basis);
        assert!(pending.displays.is_empty());
        assert!(!basis.update(duplicate));
        assert!(!basis.update(pending.basis));
        let recovered = draw(&mut live, &ids, Default::default(), &basis);
        assert!(recovered.displays.contains_key("n"));
        basis.update(recovered.basis);
        let another = draw(&mut live, &ids, Default::default(), &other);
        assert_eq!(another.displays["n"].get(), next.displays["n"].get());
        let own = draw(&mut live, &ids, Default::default(), &basis);
        assert!(own.displays.contains_key("n"));
        basis.update(own.basis);
        let mut dialog = gemma::PreviewView {
            popup: json!({"node":"n","key":"options"}),
            ..Default::default()
        };
        let opened = draw(&mut live, &ids, dialog.clone(), &basis);
        let face: Value = serde_json::from_str(opened.displays["n"].get()).unwrap();
        assert_eq!(face["popup"]["name"], "options");
        basis.update(opened.basis);
        dialog.popup = json!({"node":"elsewhere","key":"options"});
        let closed = draw(&mut live, &ids, dialog, &basis);
        assert_eq!(closed.displays["n"].get(), next.displays["n"].get());
        basis.update(closed.basis);
        let away = draw(&mut live, &[], Default::default(), &basis);
        basis.update(away.basis);
        let back = draw(&mut live, &ids, Default::default(), &basis);
        assert!(back.displays.contains_key("n"));
        basis.update(back.basis);
        let view = gemma::PreviewView {
            motion: true,
            ..Default::default()
        };
        let focused = draw(&mut live, &ids, view.clone(), &basis);
        assert!(focused.displays.contains_key("n"));
        basis.update(focused.basis);
        live.reset().unwrap();
        live.advance_to(Duration::ZERO, 8).unwrap();
        let restarted = draw(&mut live, &ids, view, &basis);
        assert!(restarted.displays.contains_key("n"));
    }

    #[test]
    fn moving_fields_match_the_whole_card_even_after_a_skipped_frame() {
        use std::time::Duration;
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.ts"), Duration::from_secs(2))
                .unwrap();
        engine.fixture("meter", r#"import { field, knob, plate, row } from "@gemma/ui";
            export default class {
                static test = 'out time:{"type":"number","unit":"s"} angle:number';
                execute() { return { time: performance.now() / 1000 + 0.9, angle: performance.now() / 200 }; }
                display() { return plate(row(field("time"), knob("angle"))); }
            }"#).unwrap();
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
    fn replacing_a_picture_drops_its_pixels_before_the_next_sweep() {
        let mut reader = Displays::default();
        let card = display(json!({"image":1}));
        let spec = raw(json!({"width":1,"height":1,"columns":1,"rows":1,"pixels":2}));
        let frames = BTreeMap::from([
            ("still".into(), display(json!({"text":"idle"}))),
            ("n".into(), card),
        ]);
        let mut shown = reader.decode(
            frames.clone(),
            HashMap::from([(1, spec.clone())]).into(),
            HashMap::from([(2, Arc::new(vec![255; 4]))]).into(),
        );
        drop(spec);
        let root = &shown["n"].card.as_ref().unwrap().root;
        let pixels = Arc::downgrade(&root.image.as_ref().unwrap().texture);
        shown.extend(reader.decode(
            [("n".into(), display(json!({"text":"done"})))].into(),
            Numbered::default(),
            Numbered::default(),
        ));
        assert!(pixels.upgrade().is_none());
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
            let read = |root, parts: HashMap<u64, Arc<RawValue>>| {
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
