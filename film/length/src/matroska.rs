use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
};

const SEGMENT: u64 = 0x1853_8067;
const INFO: u64 = 0x1549_a966;
const SCALE: u64 = 0x2a_d7b1;
const CLUSTER: u64 = 0x1f43_b675;
const TIME: u64 = 0xe7;
const TRACKS: u64 = 0x1654_ae6b;
const TRACK: u64 = 0xae;
const TRACK_NUMBER: u64 = 0xd7;
const TRACK_KIND: u64 = 0x83;
const TRACK_LASTS: u64 = 0x23_e383;
const CODEC_DELAY: u64 = 0x56aa;
const DISCARD_PADDING: u64 = 0x75a2;
const GROUP: u64 = 0xa0;
const BLOCK: u64 = 0xa1;
const SIMPLE_BLOCK: u64 = 0xa3;
const SEEK_HEAD: u64 = 0x114d_9b74;
const SEEK: u64 = 0x4dbb;
const SEEK_KIND: u64 = 0x53ab;
const SEEK_PLACE: u64 = 0x53ac;
const CUES: u64 = 0x1c53_bb6b;
const CUE: u64 = 0xbb;
const CUE_PLACES: u64 = 0xb7;
const CUE_TRACK: u64 = 0xf7;
const CUE_CLUSTER: u64 = 0xf1;
const EBML: u64 = 0x1a45_dfa3;

struct Clusters {
    scale: f64,
    list: Vec<(f64, u64)>,
}

fn is_matroska(mut file: &File) -> bool {
    file.rewind().is_ok() && number(&mut file, 4) == Some(EBML)
}

fn number(file: &mut impl Read, length: usize) -> Option<u64> {
    let mut bytes = [0; 8];
    file.read_exact(bytes.get_mut(8_usize.checked_sub(length)?..)?)
        .ok()?;
    Some(u64::from_be_bytes(bytes))
}

fn word(file: &mut impl Read) -> Option<(u64, usize)> {
    let first = number(file, 1)?;
    let more = (first as u8).leading_zeros() as usize;
    let rest = (more < 8).then(|| number(file, more))??;
    Some((first << (8 * more) | rest, more))
}

fn header(file: &mut impl Read) -> Option<(u64, Option<u64>)> {
    let ((kind, _), (size, more)) = (word(file)?, word(file)?);
    let free = (1 << (7 * (more + 1))) - 1;
    Some((kind, Some(size & free).filter(|size| *size != free)))
}

fn clusters(file: &File, from: u64) -> Option<Clusters> {
    let mut file = BufReader::new(file);
    let (mut list, mut scale, mut open) = (vec![], 1e-3, None);
    file.seek(SeekFrom::Start(from)).ok()?;
    loop {
        let at = file.stream_position().ok()?;
        let Some((kind, size)) = header(&mut file) else {
            return Some(Clusters { scale, list });
        };
        match (kind, size) {
            (SEGMENT | INFO, _) => {}
            (CLUSTER, _) => {
                let start = file.stream_position().ok()?;
                open = Some((at, size.and_then(|size| start.checked_add(size))));
            }
            (SCALE, Some(size)) => scale = number(&mut file, size as usize)? as f64 * 1e-9,
            (TIME, Some(size)) => {
                let time = number(&mut file, size as usize)? as f64;
                if let Some((at, end)) = open.take() {
                    list.push((time * scale, at));
                    if let Some(end) = end {
                        file.seek(SeekFrom::Start(end)).ok()?;
                    }
                }
            }
            (_, Some(size)) => file.seek_relative(i64::try_from(size).ok()?).ok()?,
            _ => return Some(Clusters { scale, list }),
        }
    }
}

fn last_cue(file: &File, track: u64) -> Option<(f64, u64)> {
    let mut file = BufReader::new(file);
    let (mut base, mut scale, mut named, mut cues) = (0, 1e-3, 0, None);
    file.rewind().ok()?;
    while let Some((kind, size)) = header(&mut file).filter(|(kind, _)| *kind != CLUSTER) {
        match (kind, size) {
            (SEGMENT, _) => base = file.stream_position().ok()?,
            (SEEK_HEAD | SEEK | INFO, _) => {}
            (SCALE, Some(size)) => scale = number(&mut file, size as usize)? as f64 * 1e-9,
            (SEEK_KIND, Some(size)) => named = number(&mut file, size as usize)?,
            (SEEK_PLACE, Some(size)) => {
                let place = number(&mut file, size as usize)?;
                if named == CUES {
                    cues = Some(place);
                }
            }
            (_, size) => file.seek_relative(i64::try_from(size?).ok()?).ok()?,
        }
    }
    file.seek(SeekFrom::Start(base.checked_add(cues?)?)).ok()?;
    let (_, size) = header(&mut file).filter(|(kind, _)| *kind == CUES)?;
    let end = file.stream_position().ok()?.checked_add(size?)?;
    let (mut own, mut last) = (false, None);
    while file.stream_position().ok()? < end {
        match header(&mut file)? {
            (CUE | CUE_PLACES, _) => {}
            (CUE_TRACK, Some(size)) => own = number(&mut file, size as usize)? == track,
            (CUE_CLUSTER, Some(size)) => {
                let place = number(&mut file, size as usize)?;
                if own {
                    last = last.max(Some(place));
                }
            }
            (_, size) => file.seek_relative(i64::try_from(size?).ok()?).ok()?,
        }
    }
    Some((scale, base.checked_add(last?)?))
}

fn tracks(file: &File) -> Option<Vec<[u64; 4]>> {
    let mut file = BufReader::new(file);
    let mut tracks = vec![];
    file.rewind().ok()?;
    while let Some((id, size)) = header(&mut file).filter(|(id, _)| *id != CLUSTER) {
        let size = match id {
            SEGMENT | TRACKS => continue,
            TRACK => {
                tracks.push([0; 4]);
                continue;
            }
            _ => size?,
        };
        let part = match id {
            TRACK_NUMBER => 0,
            TRACK_KIND => 1,
            TRACK_LASTS => 2,
            CODEC_DELAY => 3,
            _ => {
                file.seek_relative(i64::try_from(size).ok()?).ok()?;
                continue;
            }
        };
        tracks.last_mut()?[part] = number(&mut file, size as usize)?;
    }
    Some(tracks)
}

#[derive(Clone, Copy)]
struct Blocks {
    first: u64,
    last: u64,
    gap: u64,
    padding: u64,
}

fn blocks(file: &File, at: u64, end: u64, track: u64) -> Option<Blocks> {
    let mut file = BufReader::new(file);
    let (mut start, mut times) = (0, vec![]);
    let (mut selected, mut padding) = (false, 0);
    file.seek(SeekFrom::Start(at)).ok()?;
    header(&mut file)?;
    while file.stream_position().ok()? < end
        && let Some((id, size)) = header(&mut file)
    {
        match (id, size) {
            (GROUP, _) => selected = false,
            (TIME, Some(size)) => start = number(&mut file, size as usize)?,
            (DISCARD_PADDING, Some(size)) if selected => {
                let bits = size.checked_mul(8)?.checked_sub(1)?;
                let n = number(&mut file, size as usize)?;
                if n >> bits == 0 {
                    padding = n;
                }
            }
            (BLOCK | SIMPLE_BLOCK, Some(size)) => {
                let Some((number, more)) = word(&mut file) else {
                    break;
                };
                let mut late = [0; 2];
                file.read_exact(&mut late).ok()?;
                selected = number & ((1 << (7 * (more + 1))) - 1) == track;
                if selected {
                    padding = 0;
                    times.push(start.saturating_add_signed(i16::from_be_bytes(late).into()));
                }
                let rest = i64::try_from(size).ok()? - more as i64 - 3;
                file.seek_relative(rest).ok()?;
            }
            (_, Some(size)) => file.seek_relative(i64::try_from(size).ok()?).ok()?,
            _ => break,
        }
    }
    times.sort_unstable();
    times.dedup();
    let first = *times.first()?;
    let last = times.pop()?;
    let gap = times.pop().map_or(0, |before| last - before);
    Some(Blocks {
        first,
        last,
        gap,
        padding,
    })
}

impl Clusters {
    fn ends<'a>(
        &'a self,
        file: &'a File,
        track: u64,
    ) -> impl DoubleEndedIterator<Item = Blocks> + 'a {
        self.list
            .iter()
            .enumerate()
            .filter_map(move |(i, (_, at))| {
                let end = self.list.get(i + 1).map_or(u64::MAX, |(_, next)| *next);
                blocks(file, *at, end, track)
            })
    }
}

pub struct Timing {
    pub start: f64,
    pub delay: f64,
    pub padding: f64,
    pub clusters: Vec<(f64, u64)>,
}

pub fn sound_timing(file: &File, id: u32) -> Option<Timing> {
    let [track, _, _, delay] = tracks(file)?.into_iter().find(|t| t[0] == u64::from(id))?;
    let clusters = clusters(file, 0)?;
    let (first, last) = {
        let mut ends = clusters.ends(file, track);
        let first = ends.next()?;
        (first, ends.next_back().unwrap_or(first))
    };
    Some(Timing {
        start: first.first as f64 * clusters.scale,
        delay: delay as f64 * 1e-9,
        padding: last.padding as f64 * 1e-9,
        clusters: clusters.list,
    })
}

pub fn picture(file: &File) -> Option<f64> {
    if !is_matroska(file) {
        return None;
    }
    let [track, _, lasts, _] = tracks(file)?.into_iter().find(|t| t[1] == 1)?;
    let last = |from| {
        let clusters = clusters(file, from)?;
        let end = clusters.ends(file, track).next_back()?;
        Some((clusters.scale, end))
    };
    let cued = last_cue(file, track).and_then(|(scale, from)| Some((scale, last(from)?.1)));
    let (scale, end) = cued.or_else(|| last(0))?;
    let lasts = if lasts > 0 {
        lasts as f64 * 1e-9
    } else {
        end.gap as f64 * scale
    };
    Some(end.last as f64 * scale + lasts)
}
