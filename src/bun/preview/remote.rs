use super::{Bun, Plan, PreviewView, Sheet};
use crate::{Connection, Endpoint};
use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::Arc,
};

pub(super) struct Row {
    values: Arc<RawValue>,
    media: Vec<Arc<Medium>>,
}

struct Medium {
    number: u64,
    data: Arc<RawValue>,
    blocks: Vec<Arc<Vec<u8>>>,
}

type Gesture = Arc<dyn Fn(Value) -> Result<Value, String> + Send + Sync>;

#[derive(Clone, Default)]
pub struct RemoteCards {
    gestures: HashMap<String, Gesture>,
    pub(super) rows: HashMap<String, Arc<Row>>,
    pub(super) errors: BTreeMap<String, String>,
    pub(super) flowing: HashSet<Endpoint>,
    pub(super) sample: Option<(Connection, String)>,
}

#[derive(Serialize, Deserialize)]
struct Changes {
    rows: Vec<(String, Arc<RawValue>, Vec<u64>)>,
    media: Vec<(u64, Arc<RawValue>, Vec<usize>)>,
    errors: BTreeMap<String, String>,
    flowing: HashSet<Endpoint>,
    sample: Option<(Connection, String)>,
}

impl RemoteCards {
    pub const LIMIT: usize = 2 << 20;
    pub const BUDGET: usize = 96 << 10;

    pub fn gestures(
        &mut self,
        ids: &[String],
        send: impl Fn(Value) -> Result<Value, String> + Send + Sync + 'static,
    ) {
        let send: Gesture = Arc::new(send);
        for id in ids {
            self.gestures.insert(id.clone(), send.clone());
        }
    }

    pub(super) fn keep(&mut self, plan: &Plan, before: &Plan) {
        plan.keep(&mut self.rows, before);
    }

    pub(super) fn sheet(&self, visible: &[String]) -> Sheet {
        let mut sheet = Sheet::default();
        for id in visible {
            let Some(row) = self.rows.get(id) else {
                continue;
            };
            sheet.displays.insert(id.clone(), row.values.clone());
            sheet.looked.insert(id.clone(), true);
            for part in &row.media {
                if let Some(bytes) = part.blocks.first() {
                    Arc::make_mut(&mut sheet.prints).insert(part.number, bytes.clone());
                } else {
                    Arc::make_mut(&mut sheet.parts).insert(part.number, part.data.clone());
                }
            }
        }
        sheet
    }

    pub fn retain(
        &mut self,
        visible: &[String],
        inside: &BTreeSet<String>,
        inspect: Option<&Connection>,
    ) {
        self.rows.retain(|id, _| visible.contains(id));
        self.errors
            .retain(|id, _| visible.contains(id) || inside.contains(id));
        self.flowing
            .retain(|end| visible.contains(&end.node) || inside.contains(&end.node));
        if self.sample.as_ref().map(|(wire, _)| wire) != inspect {
            self.sample = None;
        }
    }

    pub fn faults(&mut self, faults: &BTreeMap<String, String>) {
        self.errors.extend(faults.clone());
    }

    pub fn extend(&mut self, other: &Self) {
        self.rows.extend(other.rows.clone());
        self.errors.extend(other.errors.clone());
        self.flowing.extend(other.flowing.iter().cloned());
        if other.sample.is_some() {
            self.sample.clone_from(&other.sample);
        }
    }

    pub fn complete(&mut self, before: &Self, checked: &BTreeSet<String>) {
        let other = |id: &String| !self.rows.contains_key(id) && !checked.contains(id);
        self.errors.extend(
            before
                .errors
                .iter()
                .filter(|(id, _)| other(id))
                .map(|(id, error)| (id.clone(), error.clone())),
        );
        self.flowing.extend(
            before
                .flowing
                .iter()
                .filter(|end| other(&end.node))
                .cloned(),
        );
        for (id, row) in &before.rows {
            self.rows.entry(id.clone()).or_insert_with(|| row.clone());
        }
    }

    fn media(&self) -> HashMap<u64, Arc<Medium>> {
        self.rows
            .values()
            .flat_map(|row| &row.media)
            .map(|m| (m.number, m.clone()))
            .collect()
    }

    pub fn fit(&mut self, before: &Self, turn: &mut usize, budget: usize, limit: usize) {
        let known = before.media();
        let mut changed = Vec::new();
        for (id, row) in &self.rows {
            if before.rows.get(id).is_some_and(|old| Arc::ptr_eq(old, row)) {
                continue;
            }
            let media = row.media.iter().filter(|m| !known.contains_key(&m.number));
            let bytes = media
                .map(|m| m.data.get().len() + m.blocks.iter().map(|b| b.len()).sum::<usize>())
                .sum::<usize>();
            changed.push((id.clone(), bytes + row.values.get().len() + id.len()));
        }
        if changed.iter().map(|(_, size)| size).sum::<usize>() <= budget {
            return;
        }
        changed.sort_unstable();
        *turn %= changed.len();
        changed.rotate_left(*turn);
        *turn += 1;
        let mut left = budget;
        let mut large = false;
        for (id, size) in changed {
            if size <= left || !large && size > budget && size < limit - budget {
                large |= size > 4096;
                left = left.saturating_sub(size);
            } else if let Some(row) = before.rows.get(&id) {
                self.rows.insert(id, row.clone());
            } else {
                self.rows.remove(&id);
            }
        }
    }

    pub fn changes(&self, before: &Self) -> Option<Vec<u8>> {
        let mut rows = vec![];
        let mut media = BTreeMap::new();
        for (id, row) in &self.rows {
            if before
                .rows
                .get(id)
                .is_some_and(|last| Arc::ptr_eq(last, row))
            {
                continue;
            }
            let numbers = row.media.iter().map(|m| m.number).collect();
            rows.push((id.clone(), row.values.clone(), numbers));
            for m in &row.media {
                media.insert(m.number, m);
            }
        }
        if rows.is_empty()
            && self.errors == before.errors
            && self.flowing == before.flowing
            && self.sample == before.sample
        {
            return None;
        }
        if !media.is_empty() {
            let known = before.media();
            media.retain(|id, m| !known.get(id).is_some_and(|old| Arc::ptr_eq(old, m)));
        }
        let changes = Changes {
            rows,
            media: media
                .values()
                .map(|m| {
                    (
                        m.number,
                        m.data.clone(),
                        m.blocks.iter().map(|b| b.len()).collect(),
                    )
                })
                .collect(),
            errors: self.errors.clone(),
            flowing: self.flowing.clone(),
            sample: self.sample.clone(),
        };
        let mut data = vec![0; 4];
        serde_json::to_writer(&mut data, &changes).ok()?;
        let length = u32::try_from(data.len() - 4).ok()?;
        data[..4].copy_from_slice(&length.to_le_bytes());
        for block in media.values().flat_map(|medium| &medium.blocks) {
            data.extend_from_slice(block);
        }
        Some(data)
    }

    pub fn apply(
        &mut self,
        data: &[u8],
        visible: &[String],
        inside: &BTreeSet<String>,
        inspect: Option<&Connection>,
    ) -> Option<()> {
        let (length, rest) = data.split_at_checked(4)?;
        let (header, mut rest) =
            rest.split_at_checked(u32::from_le_bytes(length.try_into().ok()?) as usize)?;
        let changes: Changes = serde_json::from_slice(header).ok()?;
        let mut known = self.media();
        for (number, data, sizes) in changes.media {
            let mut blocks = Vec::new();
            for size in sizes {
                let (block, left) = rest.split_at_checked(size)?;
                rest = left;
                blocks.push(Arc::new(block.to_vec()));
            }
            known.insert(
                number,
                Arc::new(Medium {
                    number,
                    data,
                    blocks,
                }),
            );
        }
        if !rest.is_empty() {
            return None;
        }
        let mut rows = self.rows.clone();
        for (id, values, numbers) in changes.rows {
            if !visible.contains(&id) {
                return None;
            }
            let media = numbers
                .into_iter()
                .map(|id| known.get(&id).cloned())
                .collect::<Option<_>>()?;
            rows.insert(id, Arc::new(Row { values, media }));
        }
        self.rows = rows;
        self.errors = changes.errors;
        self.flowing = changes.flowing;
        self.sample = changes.sample;
        self.retain(visible, inside, inspect);
        Some(())
    }
}

impl Bun {
    pub(crate) fn send_cards(
        &mut self,
        visible: &[String],
        inside: &BTreeSet<String>,
        inspect: Option<&Connection>,
        base: u64,
        view: PreviewView,
    ) -> Result<RemoteCards, String> {
        if self.samples.peer != base {
            self.samples.peer = base;
            self.samples.lost = true;
        }
        self.samples.checks = Some(inside.clone());
        let shot = self.snapshot(
            visible.into(),
            inspect,
            false,
            false,
            &(view, Default::default()),
        );
        self.samples.checks = None;
        let mut shot = shot?;
        shot.report
            .errors
            .retain(|id, _| visible.contains(id) || inside.contains(id));
        let drawn = shot.direct;
        let sent = &mut self.samples.sent;
        let mut media = sent.media();
        for (id, numbers) in drawn.used {
            let Some(values) = drawn.displays.get(&id) else {
                continue;
            };
            let mut parts = Vec::new();
            for number in numbers {
                if let Some(part) = media.get(&number) {
                    parts.push(part.clone());
                    continue;
                }
                let (data, blocks) = if let Some(bytes) = drawn.prints.get(&number) {
                    (Arc::from(RawValue::NULL.to_owned()), vec![bytes.clone()])
                } else {
                    (
                        drawn
                            .parts
                            .get(&number)
                            .ok_or("Missing part of a card")?
                            .clone(),
                        vec![],
                    )
                };
                let part = Arc::new(Medium {
                    number,
                    data,
                    blocks,
                });
                parts.push(part.clone());
                media.insert(number, part);
            }
            sent.rows.insert(
                id,
                Arc::new(Row {
                    values: values.clone(),
                    media: parts,
                }),
            );
        }
        Ok(RemoteCards {
            rows: visible
                .iter()
                .filter_map(|id| Some((id.clone(), sent.rows.get(id)?.clone())))
                .collect(),
            errors: shot.report.errors,
            flowing: shot
                .flowing
                .iter()
                .filter(|end| visible.contains(&end.node) || inside.contains(&end.node))
                .cloned()
                .collect(),
            sample: inspect.cloned().zip(shot.report.sample),
            ..Default::default()
        })
    }

    pub(crate) fn borrow_cards(&mut self, cards: RemoteCards) {
        self.samples.remote = (!cards.rows.is_empty()
            || !cards.gestures.is_empty()
            || !cards.flowing.is_empty()
            || !cards.errors.is_empty()
            || cards.sample.is_some())
        .then(|| Arc::new(cards));
    }

    pub(crate) fn gesture(&self, id: &str, request: Value) -> Result<Value, String> {
        let send = self
            .samples
            .remote
            .as_ref()
            .and_then(|cards| cards.gestures.get(id))
            .ok_or("The computer showing this card is disconnected.")?;
        send(request)
    }
}

#[test]
fn a_card_sends_its_image_once_and_edits_the_instance_that_drew_it() {
    use serde_json::json;
    let mut engine = crate::Engine::for_editor(
        include_str!("../../prelude.ts"),
        std::time::Duration::from_secs(2),
    )
    .unwrap();
    use crate::fixture::Fixture;
    engine.fixture("tile", r#"
        export default class {
            value = 1;
            static test = 'fields value:number; in value; out image:texture';
            execute() { return {image:{width:1,height:1,data:new Uint8Array([4,5,6,255])}} }
            display(_, result) { return gp.image(result.image, {width:4,height:4}).onPress(() => ({value: this.value + 1})) }
        }
    "#).unwrap();
    let graph = serde_json::from_value(json!({"nodes":{"n":{"kind":"tile"}}})).unwrap();
    let mut live = engine.live(&graph).unwrap();
    let visible = ["n".to_owned()];
    live.refresh(&visible).unwrap();
    let show = |live: &mut crate::LiveGraph| {
        live.send_cards(
            &visible,
            &BTreeSet::new(),
            None,
            1 << 32,
            PreviewView::default(),
        )
        .unwrap()
    };
    let first = show(&mut live);
    let mut received = RemoteCards::default();
    let data = first.changes(&received).unwrap();
    received
        .apply(&data, &visible, &BTreeSet::new(), None)
        .unwrap();
    let sheet = received.sheet(&visible);
    assert_eq!(
        sheet.prints.values().next().unwrap().as_slice(),
        &[6, 5, 4, 255]
    );
    let hand = sheet
        .parts
        .values()
        .map(|p| p.get())
        .chain([sheet.displays["n"].get()])
        .find_map(|part| {
            let at = part.find("$gemma.hand ")?;
            part[at..].split('"').next()
        })
        .unwrap();
    assert!(show(&mut live).changes(&first).is_none());
    let answer = live
        .card_gesture(json!(["uiAction", "n", hand, {}, null]))
        .unwrap();
    assert_eq!(answer["values"]["value"], 2);
}
