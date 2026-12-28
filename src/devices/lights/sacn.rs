use super::{Key, Stream, udp};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::{Ipv4Addr, SocketAddr},
    time::{Duration, Instant},
};

type Cid = [u8; 16];
const INTERVAL: Duration = Duration::from_secs(10);

pub(super) fn cid(source: &str) -> Cid {
    let digits = source.replace('-', "");
    u128::from_str_radix(&digits, 16)
        .unwrap_or_default()
        .to_be_bytes()
}

fn packet(id: Cid, size: usize, vector: u8, nested: usize) -> Vec<u8> {
    let mut bytes = vec![0; size];
    bytes[..16].copy_from_slice(b"\0\x10\0\0ASC-E1.17\0\0\0");
    for offset in [16, 38, nested] {
        let length = 0x7000 + (size - offset) as u16;
        bytes[offset..offset + 2].copy_from_slice(&length.to_be_bytes());
    }
    bytes[21] = vector;
    bytes[22..38].copy_from_slice(&id);
    bytes[43] = 2;
    bytes[44..49].copy_from_slice(b"Gemma");
    bytes
}

pub(super) fn data(id: Cid, levels: &[u8], universe: u16, sequence: u8, options: u8) -> Vec<u8> {
    let mut bytes = packet(id, 126 + levels.len(), 4, 115);
    bytes[108] = 100;
    bytes[111] = sequence;
    bytes[112] = options;
    bytes[113..115].copy_from_slice(&universe.to_be_bytes());
    bytes[117..123].copy_from_slice(&[2, 0xa1, 0, 0, 0, 1]);
    bytes[123..125].copy_from_slice(&(1 + levels.len() as u16).to_be_bytes());
    bytes[126..].copy_from_slice(levels);
    bytes
}

fn pages(id: Cid, numbers: &[u16]) -> Vec<Vec<u8>> {
    let chunks = numbers.chunks(512);
    let last = chunks.len().saturating_sub(1) as u8;
    chunks
        .enumerate()
        .map(|(page, list)| {
            let mut bytes = packet(id, 120 + 2 * list.len(), 8, 112);
            bytes[117] = 1;
            bytes[118] = page as u8;
            bytes[119] = last;
            for (out, n) in bytes[120..].as_chunks_mut::<2>().0.iter_mut().zip(list) {
                *out = n.to_be_bytes();
            }
            bytes
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Discovery(BTreeMap<Cid, Instant>);

impl Discovery {
    pub(super) fn sent(&mut self, id: Cid) {
        self.0.entry(id).or_insert_with(Instant::now);
    }

    pub(super) fn own(&self, id: &Cid) -> bool {
        self.0.contains_key(id)
    }

    pub(super) fn next(&self) -> Option<Instant> {
        self.0.values().copied().min()
    }

    pub(super) fn announce(&mut self, streams: &BTreeMap<Key, Stream>, now: Instant) {
        if self.next().is_none_or(|at| at > now) {
            return;
        }
        let mut active = BTreeMap::<Cid, BTreeSet<u16>>::new();
        for ((source, seat), stream) in streams {
            if let Some((_, source)) = source
                && stream.last.is_some()
            {
                active.entry(cid(source)).or_default().insert(seat.universe);
            }
        }
        let mut networks = udp::ways();
        if !networks.contains(&Ipv4Addr::LOCALHOST) {
            networks.push(Ipv4Addr::LOCALHOST);
        }
        let goal = SocketAddr::from(([239, 255, 250, 214], 5568));
        let line = udp::multicast(goal, networks);
        self.0.retain(|id, at| {
            let Some(universes) = active.get(id) else {
                return false;
            };
            if *at <= now {
                let list = Vec::from_iter(universes.iter().copied());
                if let Ok(line) = &line {
                    udp::send(line, &pages(*id, &list));
                }
                *at = now + INTERVAL;
            }
            true
        });
    }
}
