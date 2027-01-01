use super::{
    plate::{Found, Pushes},
    *,
};
use std::hash::{DefaultHasher, Hash, Hasher};

pub(in crate::editor) type Kept = ([u64; 2], Vec<(Pushes, Arc<Found>)>);

pub(in crate::editor) struct Survey {
    card: Card,
    marks: [u64; 2],
    found: Vec<(Pushes, Arc<Found>)>,
}

fn mark(parts: impl Hash) -> u64 {
    let mut mark = DefaultHasher::new();
    parts.hash(&mut mark);
    mark.finish()
}

impl CardLayout {
    fn words(&self) -> u64 {
        let legends = self.legends.iter();
        let legends = legends.map(|own| (own.input, own.index, &own.lines));
        mark((&self.title, legends.collect::<Vec<_>>()))
    }

    fn rooms(&self) -> u64 {
        let bays = self.bays.iter().map(|bay| {
            let gpui::Size { width, height } = bay.room.size;
            (
                &bay.mount.field,
                [width, height].map(|v| f32::from(v).to_bits()),
            )
        });
        mark(bays.collect::<Vec<_>>())
    }

    pub fn recall<'a>(&mut self, known: impl IntoIterator<Item = &'a Arc<Survey>>) {
        let Some((card, _)) = &self.pending else {
            return;
        };
        let words = self.words();
        let mut known = known.into_iter();
        let fits = known.find(|old| old.marks[0] == words && old.reads(card));
        self.survey = fits.cloned();
    }
}

impl Survey {
    pub(super) fn begin(layout: &mut CardLayout, card: Card) -> Self {
        let marks = [layout.words(), layout.rooms()];
        let known = layout.survey.take().filter(|old| old.marks == marks);
        Self {
            card,
            marks,
            found: known.map_or_else(Vec::new, |old| old.found.clone()),
        }
    }

    pub(super) fn find(
        &mut self,
        asked: Asked<'_>,
        measure: &mut dyn FnMut(Asked<'_>) -> Found,
    ) -> Arc<Found> {
        let mut found = self.found.iter();
        if let Some((_, found)) = found.find(|(pushes, _)| pushes == asked.pushes) {
            return found.clone();
        }
        let pushes = asked.pushes.clone();
        let found = Arc::new(measure(asked));
        self.found.push((pushes, found.clone()));
        found
    }

    pub fn reads(&self, card: &Card) -> bool {
        self.card.root.same_layout(&card.root)
            && self.card.face.is_some() == card.face.is_some()
            && self
                .card
                .face
                .iter()
                .zip(&card.face)
                .all(|(a, b)| a.same_layout(b))
    }

    pub fn kept(&self) -> Kept {
        (self.marks, self.found.clone())
    }

    pub fn of(card: Card, (marks, found): Kept) -> Self {
        Self { card, marks, found }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_card_is_measured_again_only_when_something_on_it_has_changed() {
        let spec = json!({"config":{}, "inputs":{"x":{"type":"number"}}, "outputs":{}});
        let spec: gemma::Interface = serde_json::from_value(spec).unwrap();
        let card = |parts: usize| -> Card {
            let parts = vec![json!({}); parts];
            serde_json::from_value(json!({"root":{"children":parts}})).unwrap()
        };
        let measured = |title: &str, card: &Card, known: Option<&CardLayout>| {
            let width = |text: &str, _| px(text.len() as f32);
            let mut layout = CardLayout::measured(&spec, Some(card), title, &width);
            layout.recall(known.and_then(|known| known.survey.as_ref()));
            let mut times = 0;
            layout.resolve_nested(&spec, &width, |_| {
                times += 1;
                Found {
                    size: size(px(320.), px(160.)),
                    rects: HashMap::new(),
                }
            });
            (times, layout)
        };
        let (_, first) = measured("One", &card(1), None);
        let (times, again) = measured("One", &card(1), Some(&first));
        assert_eq!((times, again.bounds), (0, first.bounds));
        assert!(measured("Two", &card(1), Some(&first)).0 > 0);
        assert!(measured("One", &card(2), Some(&first)).0 > 0);
    }
}
