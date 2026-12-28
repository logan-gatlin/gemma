use super::{Asks, Bun, Medium, Row, Rows};
use crate::{Connection, Endpoint};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::Arc,
};

#[derive(Clone, Default)]
pub struct RemoteCards {
    pub(super) rows: Rows,
    pub(super) errors: BTreeMap<String, String>,
    pub(super) flowing: HashSet<Endpoint>,
    pub(super) sample: Option<(Connection, String)>,
}

#[derive(Serialize, Deserialize)]
struct Changes {
    rows: Vec<(String, Box<RawValue>, Vec<u64>, bool)>,
    media: Vec<(u64, Box<RawValue>, bool, Vec<usize>)>,
    errors: BTreeMap<String, String>,
    flowing: HashSet<Endpoint>,
    sample: Option<(Connection, String)>,
}

impl RemoteCards {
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

    pub fn last(&self) -> u64 {
        self.rows
            .values()
            .flat_map(|r| &r.media)
            .map(|m| m.number)
            .max()
            .unwrap_or(0)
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
            rows.push((id.clone(), row.values.clone(), numbers, row.plain));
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
                        m.picture,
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
        for (number, data, picture, sizes) in changes.media {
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
                    picture,
                }),
            );
        }
        if !rest.is_empty() {
            return None;
        }
        let mut rows = self.rows.clone();
        for (id, values, numbers, plain) in changes.rows {
            if !visible.contains(&id) {
                return None;
            }
            let media = numbers
                .into_iter()
                .map(|id| known.get(&id).cloned())
                .collect::<Option<_>>()?;
            rows.insert(
                id,
                Arc::new(Row {
                    values,
                    media,
                    plain,
                    remote: true,
                }),
            );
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
        asks: Asks,
        last: u64,
    ) -> Result<RemoteCards, String> {
        if self.samples.last < last {
            self.samples.last = last;
            self.samples.lost = true;
        }
        self.samples.checks = Some(inside.clone());
        let shot = self.snapshot(visible.into(), inspect, false, false, asks, None);
        self.samples.checks = None;
        let mut shot = shot?;
        shot.report
            .errors
            .retain(|id, _| visible.contains(id) || inside.contains(id));
        Ok(RemoteCards {
            rows: shot.rows.into_iter().collect(),
            errors: shot.report.errors,
            flowing: shot
                .flowing
                .iter()
                .filter(|end| visible.contains(&end.node) || inside.contains(&end.node))
                .cloned()
                .collect(),
            sample: inspect.cloned().zip(shot.report.sample),
        })
    }

    pub(crate) fn borrow_cards(&mut self, cards: RemoteCards) {
        if let Some(before) = &self.samples.remote {
            for (id, row) in &before.rows {
                if !cards.rows.contains_key(id) && row.picture() {
                    self.samples.held.entry(id.clone()).or_insert(None);
                }
            }
        }
        self.samples.remote = (!cards.rows.is_empty()
            || !cards.flowing.is_empty()
            || !cards.errors.is_empty()
            || cards.sample.is_some())
        .then(|| Arc::new(cards));
    }

    pub(crate) fn prepare_hand(&mut self, name: &str) -> Result<(), String> {
        let Some(key) = name
            .strip_prefix("$gemma.hand ")
            .and_then(|v| v.rsplit_once(' '))
            .and_then(|(_, key)| key.parse::<u64>().ok())
        else {
            return Ok(());
        };
        let Some((id, row)) = self.samples.actions.lock().unwrap().remote.remove(&key) else {
            return Ok(());
        };
        let mut blocks = Vec::new();
        let mut media = Vec::new();
        let mut parts: Vec<_> = row.media.iter().collect();
        parts.sort_by_key(|m| m.number);
        for m in parts {
            media.push((m.number, &m.data, blocks.len()));
            blocks.extend(m.blocks.iter().map(|b| b.as_slice()));
        }
        let numbers = row.media.iter().map(|m| m.number).collect::<Vec<_>>();
        let rows = [(id, &row.values, numbers, row.plain)];
        let mut command =
            serde_json::to_vec(&("offer", key, rows, media)).map_err(|e| e.to_string())?;
        command.push(b'\n');
        self.call(&command, &blocks).map(drop)
    }
}
