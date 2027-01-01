use super::{
    direct::Peer,
    key::Key,
    pace::{Flow, Receipt},
    pair::Secret,
};
use quinn::SendStream;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest as _, Sha256};
use smol::io::{AsyncRead, AsyncReadExt as _};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

pub const VALUES: u8 = 0;
pub const SOUNDS: u8 = 1;
pub const GOOD: u8 = 2;
pub const PICTURES: u8 = 4;
pub type Memories = BTreeMap<String, serde_json::Value>;
pub type Owners = BTreeMap<String, u64>;
const GREETING: usize = 4096;
const LONGEST: usize = 16 << 20;
const HEADER: usize = 1 << 20;
pub const LARGEST: usize = 128 << 20;
pub const HEARD: usize = 16 << 20;
pub const COUNT: usize = 4096;
pub const TOGETHER: usize = 1 << 16;

pub type Hash = String;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Version {
    pub number: u64,
    pub digest: Hash,
}

impl Version {
    pub fn of(
        number: u64,
        file: &str,
        text: &str,
        list: &[Good],
        groups: &BTreeSet<String>,
        screens: &BTreeSet<String>,
    ) -> Self {
        let data = serde_json::to_vec(&(file, text, list, groups, screens)).unwrap();
        Self {
            number,
            digest: hash(&data),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum Refusal {
    Build(String),
    Stranger,
    Meets,
    Taken(String),
    Later(u64),
    No,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Beat {
    pub run: u64,
    pub running: bool,
    pub rate: f64,
    pub at: f64,
    pub when: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Playing {
    pub session: [u8; 32],
    pub owners: Owners,
    pub screens: BTreeSet<String>,
    pub beat: Beat,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Good {
    pub to: String,
    pub hash: Hash,
    pub runs: bool,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub runs: bool,
    pub applied: u64,
    pub presented: BTreeSet<String>,
    pub restart: bool,
    pub kept: Option<BTreeSet<Key>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub watching: Vec<String>,
    pub traffic: BTreeSet<(String, String)>,
    pub pictures: BTreeMap<String, String>,
    pub sound_delays: BTreeMap<String, u32>,
    pub groups: BTreeSet<String>,
    pub trouble: Option<String>,
    pub screens: BTreeMap<String, String>,
    pub problems: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Play {
    pub node: String,
    pub value: i64,
    pub run: u64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub enum Word {
    Hello {
        #[serde(skip_serializing_if = "Option::is_none")]
        watch: Option<super::watch::Visit>,
        build: String,
        name: String,
        project: String,
        title: String,
        meets: Option<[u8; 32]>,
    },
    Refuse(Refusal),
    Meet {
        name: String,
        seal: [u8; 32],
    },
    Open(Secret),
    Welcome {
        name: String,
        playing: Option<Box<Playing>>,
        version: Option<Version>,
    },
    Peers {
        keep: bool,
        owners: Owners,
        session: [u8; 32],
        peers: Vec<Peer>,
    },
    Across {
        from: [u8; 32],
        to: [u8; 32],
        marker: u64,
    },
    Ready,
    Prepared(u64),
    Applied(u64),
    Failed(String),
    Want(Vec<Hash>),
    Start {
        number: u64,
        keep: bool,
        session: [u8; 32],
        memories: Memories,
        owners: Owners,
        beat: Beat,
    },
    Graph {
        version: Version,
        title: String,
        list: Vec<Good>,
        file: String,
        text: String,
        groups: BTreeSet<String>,
        screens: BTreeSet<String>,
    },
    Beat(Beat),
    Play(Play),
    Report(Report),
    Retry(BTreeSet<String>),
    Quality(BTreeMap<String, BTreeMap<String, u8>>),
    Recall(u64),
    Snapshot(u64, Option<Memories>),
    Stop(u64, super::watch::Route),
    Ended(u64, Option<Memories>),
    Received(u64),
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bill {
    pub run: u64,
    pub when: Option<i64>,
    pub items: Vec<(String, Vec<String>, usize, Origin)>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub owner: String,
    pub generation: u64,
    pub order: u64,
    pub clear: bool,
    pub waited: u8,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub origin: Origin,
    pub id: String,
    pub to: Vec<String>,
    pub heard: bool,
    pub picture: bool,
    pub data: Arc<Vec<u8>>,
}

impl Item {
    pub fn version(&self) -> (u64, u64) {
        (self.origin.generation, self.origin.order)
    }

    pub fn signal(&self) -> Option<(&str, String, serde_json::Value)> {
        if self.id.starts_with("[\"listen\",")
            || self.id.starts_with("[\"channel\",")
            || self.id.starts_with("[\"handoff\",")
        {
            return serde_json::from_str(&self.id).ok();
        }
        None
    }

    pub fn listens(&self) -> bool {
        self.id.starts_with("[\"listen\",") && self.signal().is_some()
    }

    pub fn size(&self) -> usize {
        let addresses = self
            .to
            .iter()
            .map(|to| size_of::<String>() + to.len())
            .sum::<usize>();
        self.data.len() + 2 * self.id.len() + self.origin.owner.len() + addresses
    }
}

pub fn name() -> String {
    let own = crate::settings::computer_name();
    if own.is_empty() { usual() } else { plain(&own) }
}

pub fn usual() -> String {
    let name = gethostname::gethostname().to_string_lossy().into_owned();
    plain(name.split('.').next().unwrap_or_default())
}

pub fn plain(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    let name = name.trim();
    let nameless = name.is_empty();
    if nameless { "A computer" } else { name }.into()
}

pub fn hash(data: &[u8]) -> Hash {
    let hash = Sha256::digest(data);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn other_build(theirs: &str) -> Option<&'static str> {
    (theirs != build()).then_some("It has another version of Gemma.")
}

pub fn build() -> &'static str {
    static BUILD: LazyLock<String> = LazyLock::new(|| {
        let engine = gemma::Scripts::embedded().engine;
        let engine: String = engine.into_values().collect();
        format!(
            "{} {}",
            crate::release::full(),
            &hash(engine.as_bytes())[..8]
        )
    });
    &BUILD
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

pub fn stamp(at: Instant) -> i64 {
    let start = *START;
    match at.checked_duration_since(start) {
        Some(since) => since.as_nanos() as i64,
        None => -((start - at).as_nanos() as i64),
    }
}

pub fn instant(stamp: i64) -> Instant {
    let span = Duration::from_nanos(stamp.unsigned_abs());
    match stamp {
        0.. => START.checked_add(span).unwrap_or(*START),
        _ => START.checked_sub(span).unwrap_or(*START),
    }
}

pub async fn say(stream: &mut SendStream, word: &impl Serialize) -> Option<()> {
    let text = serde_json::to_vec(word).ok()?;
    if text.len() > LONGEST {
        return None;
    }
    let length = u32::try_from(text.len()).ok()?;
    stream.write_all(&length.to_le_bytes()).await.ok()?;
    stream.write_all(&text).await.ok()
}

pub async fn greeting(stream: &mut (impl AsyncRead + Unpin)) -> Option<Word> {
    match read(stream, GREETING).await? {
        word @ (Word::Hello { .. }
        | Word::Meet { .. }
        | Word::Across { .. }
        | Word::Ready
        | Word::Open(_)
        | Word::Welcome { .. }
        | Word::Refuse(_)) => Some(word),
        _ => None,
    }
}

pub async fn hear(stream: &mut (impl AsyncRead + Unpin)) -> Option<Word> {
    match read(stream, LONGEST).await? {
        Word::Beat(b)
            if b.run == 0 || !(1e-6..=1e6).contains(&b.rate) || !(0.0..=1e12).contains(&b.at) =>
        {
            None
        }
        word => Some(word),
    }
}

pub async fn read<T: DeserializeOwned>(
    stream: &mut (impl AsyncRead + Unpin),
    limit: usize,
) -> Option<T> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).await.ok()?;
    let length = u32::from_le_bytes(length) as usize;
    if length == 0 || length > limit {
        return None;
    }
    let text = take(stream, length).await?;
    serde_json::from_slice(&text).ok()
}

pub async fn take(stream: &mut (impl AsyncRead + Unpin), length: usize) -> Option<Vec<u8>> {
    if length <= 16 * TOGETHER {
        let mut data = vec![0; length];
        stream.read_exact(&mut data).await.ok()?;
        return Some(data);
    }
    let mut data = Vec::with_capacity(TOGETHER);
    while data.len() < length {
        let start = data.len();
        data.resize((start + TOGETHER).min(length), 0);
        stream.read_exact(&mut data[start..]).await.ok()?;
    }
    Some(data)
}

async fn write(stream: &mut SendStream, bytes: &[u8], flow: Option<&Flow>) -> Option<()> {
    if let Some(flow) = flow {
        flow.write(stream, bytes).await
    } else {
        stream.write_all(bytes).await.ok()
    }
}

pub async fn pack(raw: &Arc<Vec<u8>>, level: i32) -> Arc<Vec<u8>> {
    if raw.len() < TOGETHER {
        return raw.clone();
    }
    let raw = raw.clone();
    smol::unblock(move || {
        if let Ok(bytes) = zstd::bulk::compress(&raw, level)
            && bytes.len() < raw.len()
        {
            return Arc::new(bytes);
        }
        raw
    })
    .await
}

pub struct Picture<'a> {
    pub flow: &'a Flow,
    pub packed: &'a [u8],
    pub video: bool,
    pub outdated: &'a (dyn Fn() -> bool + Sync),
}

const VIDEO: u32 = 1 << 31;
const CHUNKS: u32 = 1 << 30;

pub async fn send(
    stream: &mut SendStream,
    run: u64,
    when: Option<i64>,
    items: &[Item],
    picture: Option<Picture<'_>>,
) -> Option<usize> {
    let flow = picture.as_ref().map(|p| p.flow);
    let mut bytes = 0;
    let bill = Bill {
        run,
        when,
        items: items
            .iter()
            .map(|item| {
                (
                    item.id.clone(),
                    item.to.clone(),
                    item.data.len(),
                    item.origin.clone(),
                )
            })
            .collect(),
    };
    let head = serde_json::to_vec(&bill).ok()?;
    if head.len() > HEADER {
        return None;
    }
    let length = u32::try_from(head.len()).ok()?;
    let mut data = [&length.to_le_bytes()[..], &head].concat();
    for item in items {
        if item.picture {
            let picture = picture.as_ref()?;
            let packed = picture.packed;
            let chunks = !picture.video && packed.len() > TOGETHER;
            let kind = if picture.video {
                VIDEO
            } else if chunks {
                CHUNKS
            } else {
                0
            };
            let n = packed.len() as u32 | kind;
            data.extend_from_slice(&n.to_le_bytes());
            write(stream, &data, flow).await?;
            data.clear();
            if chunks {
                for chunk in packed.chunks(TOGETHER) {
                    if (picture.outdated)() {
                        write(stream, &[0], flow).await?;
                        return Some(0);
                    }
                    write(stream, &[1], flow).await?;
                    write(stream, chunk, flow).await?;
                }
            } else {
                write(stream, packed, flow).await?;
            }
            bytes += packed.len();
            continue;
        }
        if flow.is_none() {
            bytes += item.data.len();
        }
        if data.len() + item.data.len() > TOGETHER {
            write(stream, &data, flow).await?;
            data.clear();
        }
        if item.data.len() > TOGETHER {
            write(stream, &item.data, flow).await?;
        } else {
            data.extend_from_slice(&item.data);
        }
    }
    write(stream, &data, flow).await?;
    Some(bytes)
}

pub async fn receive(
    stream: &mut (impl AsyncRead + Unpin),
    kind: u8,
    readers: &super::video::Readers,
) -> Option<(Bill, Vec<Item>, Receipt)> {
    let (heard, picture) = (kind == SOUNDS, kind == PICTURES);
    let mut bill: Bill = read(stream, HEADER).await?;
    if bill.run == 0 || bill.items.is_empty() || bill.items.len() > COUNT {
        return None;
    }
    let mut left = if heard { HEARD } else { LARGEST };
    let mut unique = BTreeSet::new();
    for (id, to, length, origin) in &bill.items {
        if !heard && !unique.insert(id) {
            return None;
        }
        let key: Vec<serde_json::Value> = serde_json::from_str(id).ok()?;
        let valid = match &key[..] {
            [node, port] => node.is_string() && port.is_string(),
            [kind, group, mark] if kind == "handoff" => group.is_string() && mark.is_u64() && *length == 1,
            [kind, owner, name] => matches!(kind.as_str(), Some("listen" | "channel"))
                && owner.is_string() && name.as_str().is_some_and(|name| name.starts_with("channel:")),
            [reader, input, node, port, source, via] => {
                [reader, input, node, port, source].into_iter().all(|name| name.is_string())
                    && via.as_array().is_some_and(|steps| !steps.is_empty() && steps.iter().all(|step| {
                        step.as_array().is_some_and(|pair| matches!(&pair[..], [group,late] if group.is_string() && late.is_boolean()))
                    }))
            }
            _ => false,
        };
        if *length == 0
            || !valid
            || to.is_empty()
            || origin.generation == 0
            || origin.clear
                && (heard || !matches!(&key[..], [kind, ..] if kind == "channel") || key.len() != 3)
            || key.len() == 3 && key[1] != origin.owner
        {
            return None;
        }
        if picture && unique.len() == 1 {
            if *length > LARGEST {
                return None;
            }
        } else {
            left = left.checked_sub(*length)?;
        }
    }
    let mut status = Receipt::Delivered;
    let mut items = Vec::with_capacity(bill.items.len());
    for (id, to, length, origin) in std::mem::take(&mut bill.items) {
        let picture = picture && items.is_empty();
        let mut video = false;
        let mut chunks = false;
        let sent = if picture {
            let mut size = [0; 4];
            stream.read_exact(&mut size).await.ok()?;
            let size = u32::from_le_bytes(size);
            video = size & VIDEO != 0;
            chunks = size & CHUNKS != 0;
            let size = (size & !(VIDEO | CHUNKS)) as usize;
            if size == 0 || size > length {
                return None;
            }
            size
        } else {
            length
        };
        let mut data = if chunks {
            let mut data = Vec::new();
            while data.len() < sent {
                let mut next = [0];
                stream.read_exact(&mut next).await.ok()?;
                match next[0] {
                    0 => return Some((bill, vec![], Receipt::Delivered)),
                    1 => (),
                    _ => return None,
                }
                let n = (sent - data.len()).min(TOGETHER);
                let mut part = vec![0; n];
                stream.read_exact(&mut part).await.ok()?;
                data.extend_from_slice(&part);
            }
            data
        } else {
            take(stream, sent).await?
        };
        if video {
            match readers
                .picture(&id, origin.generation, origin.order, data, length)
                .await
            {
                Ok(Some(raw)) => data = raw,
                missing => {
                    status = if missing.is_err() {
                        Receipt::Exact
                    } else {
                        Receipt::Key
                    };
                    data = Vec::new();
                }
            }
        } else if sent < length {
            data = smol::unblock(move || zstd::bulk::decompress(&data, length))
                .await
                .ok()?;
            if data.len() != length {
                return None;
            }
        }
        items.push(Item {
            origin,
            id,
            to,
            heard,
            picture,
            data: Arc::new(data),
        });
    }
    items.retain(|item| !item.data.is_empty());
    Some((bill, items, status))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use smol::block_on;

    fn frame(value: serde_json::Value) -> Vec<u8> {
        let text = serde_json::to_vec(&value).unwrap();
        [&(text.len() as u32).to_le_bytes()[..], &text].concat()
    }

    #[test]
    fn a_meeting_only_reads_a_short_greeting() {
        let welcome = frame(json!({"Welcome":{"name":"Studio"}}));
        assert!(matches!(
            block_on(greeting(&mut &welcome[..])),
            Some(Word::Welcome { .. })
        ));
        let long = frame(json!({"Welcome":{"name":"a".repeat(GREETING)}}));
        let mut bytes = &long[..];
        assert!(block_on(greeting(&mut bytes)).is_none());
        assert_eq!(bytes.len(), long.len() - 4);
        assert!(block_on(greeting(&mut &frame(json!("Ended"))[..])).is_none());
    }

    #[test]
    fn an_incomplete_or_invalid_word_has_no_effect() {
        for mut bytes in [
            &[0, 0][..],
            &u32::MAX.to_le_bytes(),
            &[2, 0, 0, 0, 123],
            &[1, 0, 0, 0, 255],
            &frame(json!({"Hello":{"name":"x"}})),
            &frame(json!({"Beat":{"run":1,"rate":-2,"running":true,"at":0,"when":0}})),
        ] {
            assert!(block_on(hear(&mut bytes)).is_none());
        }
    }

    #[test]
    fn exact_pictures_must_expand_to_the_announced_size() {
        let raw = [0, 0xff, 0x37, 0x14, 0x80, 1, 0, 0].repeat(16384);
        let packed = zstd::bulk::compress(&raw, 1).unwrap();
        for size in [raw.len() - 1, raw.len(), raw.len() + 1] {
            let origin = Origin {
                generation: 1,
                ..Default::default()
            };
            let mut bytes =
                frame(json!({"run":1,"when":1,"items":[[r#"["n","image"]"#,[""],size,origin]]}));
            bytes.extend((packed.len() as u32).to_le_bytes());
            bytes.extend(&packed);
            let result = block_on(receive(&mut &bytes[..], PICTURES, &Default::default()));
            if size == raw.len() {
                let (_, items, _) = result.unwrap();
                assert!(items[0].picture);
                assert_eq!(*items[0].data, raw);
            } else {
                assert!(result.is_none());
            }
        }
    }

    #[test]
    fn a_batch_must_fit_and_arrive_in_full() {
        let id = r#"["n","value"]"#;
        let other = r#"["n","second"]"#;
        let stamp = Origin {
            generation: 1,
            ..Default::default()
        };
        for tail in [
            json!([other, [""], LARGEST, stamp]),
            json!([other, [""], usize::MAX, stamp]),
            json!(["x", [""], 1, stamp]),
            json!([other, [""], 2, stamp]),
            json!([id, [""], 1, stamp]),
        ] {
            let mut bytes = frame(json!({"run":1,"when":1,"items":[[id,[""],1,stamp],tail]}));
            bytes.extend([1, 2]);
            assert!(block_on(receive(&mut &bytes[..], VALUES, &Default::default())).is_none());
        }
    }
}
