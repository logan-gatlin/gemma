use super::{Item, Room};
use crate::peers::{
    ferry,
    wire::{COUNT, Origin},
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
struct Gift(String, Vec<String>, bool, String, bool, bool, u8);

impl Room {
    pub(super) fn receive(&self, packet: &[u8]) -> Option<()> {
        let size = u32::from_le_bytes(packet.get(..4)?.try_into().ok()?) as usize;
        let gifts: Vec<(Gift, usize)> = serde_json::from_slice(packet.get(4..4 + size)?).ok()?;
        if gifts.len() > COUNT {
            return None;
        }
        let mut data = packet.get((size + 4).next_multiple_of(8)..)?;
        let mut items = Vec::with_capacity(gifts.len());
        let run = {
            let state = self.ferry.state();
            for (Gift(id, mut to, heard, owner, clear, picture, waited), size) in gifts {
                let (block, rest) = data.split_at_checked(size)?;
                data = rest;
                if state
                    .routes
                    .get(&owner)
                    .is_none_or(|home| home.id != self.port.id)
                {
                    continue;
                }
                let generation = *state.owners.get(&owner)?;
                let origin = Origin {
                    owner,
                    generation,
                    order: ferry::number().ok()?,
                    clear,
                    waited,
                };
                if let Some(destinations) = state.mesh.cables.get(&id) {
                    to.retain(|group| destinations.get(group) == Some(&origin.owner));
                    if to.is_empty() || clear {
                        continue;
                    }
                } else {
                    let (kind, from, _): (String, String, serde_json::Value) =
                        serde_json::from_str(&id).ok()?;
                    if !matches!(kind.as_str(), "listen" | "channel") || from != origin.owner {
                        continue;
                    }
                }
                items.push((
                    Item {
                        origin,
                        id,
                        to,
                        heard,
                        picture,
                        data: Arc::default(),
                    },
                    block,
                ));
            }
            state.run
        };
        if !data.is_empty() {
            return None;
        }
        let items = items
            .into_iter()
            .map(|(item, block)| Item {
                data: Arc::new(block.to_vec()),
                ..item
            })
            .collect::<Vec<_>>();
        self.ferry.arrive(self.port.id, run, &items);
        Some(())
    }
}
