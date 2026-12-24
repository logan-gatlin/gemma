use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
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
const GROUP: u64 = 0xa0;
const BLOCK: u64 = 0xa1;
const SIMPLE_BLOCK: u64 = 0xa3;
const EBML: u64 = 0x1a45_dfa3;

#[derive(Default)]
pub struct Clusters {
    pub scale: f64,
    pub list: Vec<(f64, u64)>,
}

pub fn is_matroska(mut file: &File) -> bool {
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

pub fn clusters(file: &File) -> Option<Clusters> {
    let mut file = BufReader::new(file);
    let (mut list, mut scale, mut open) = (vec![], 1e-3, None);
    file.rewind().ok()?;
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

fn screen(file: &File) -> Option<(u64, f64)> {
    let mut file = BufReader::new(file);
    let mut tracks = vec![];
    file.rewind().ok()?;
    while let Some((id, size)) = header(&mut file).filter(|(id, _)| *id != CLUSTER) {
        let size = match id {
            SEGMENT | TRACKS => continue,
            TRACK => {
                tracks.push([0; 3]);
                continue;
            }
            _ => size?,
        };
        let part = match id {
            TRACK_NUMBER => 0,
            TRACK_KIND => 1,
            TRACK_LASTS => 2,
            _ => {
                file.seek_relative(i64::try_from(size).ok()?).ok()?;
                continue;
            }
        };
        tracks.last_mut()?[part] = number(&mut file, size as usize)?;
    }
    let [track, _, lasts] = tracks.into_iter().find(|[_, kind, _]| *kind == 1)?;
    Some((track, lasts as f64 * 1e-9))
}

fn last(file: &File, at: u64, end: u64, track: u64) -> Option<(u64, u64)> {
    let mut file = BufReader::new(file);
    let (mut start, mut times) = (0, vec![]);
    file.seek(SeekFrom::Start(at)).ok()?;
    header(&mut file)?;
    while file.stream_position().ok()? < end
        && let Some((id, size)) = header(&mut file)
    {
        match (id, size) {
            (GROUP, _) => {}
            (TIME, Some(size)) => start = number(&mut file, size as usize)?,
            (BLOCK | SIMPLE_BLOCK, Some(size)) => {
                let (number, more) = word(&mut file)?;
                let mut late = [0; 2];
                file.read_exact(&mut late).ok()?;
                if number & ((1 << (7 * (more + 1))) - 1) == track {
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
    let last = times.pop()?;
    Some((last, times.pop().map_or(0, |before| last - before)))
}

pub fn picture(path: &Path) -> Option<f64> {
    let file = File::open(path).ok()?;
    if !is_matroska(&file) {
        return None;
    }
    let (track, lasts) = screen(&file)?;
    let Clusters { scale, list } = clusters(&file)?;
    let mut end = u64::MAX;
    list.iter().rev().find_map(|(_, at)| {
        let found = last(&file, *at, end, track);
        end = *at;
        let (last, gap) = found?;
        let lasts = if lasts > 0. {
            lasts
        } else {
            gap as f64 * scale
        };
        Some(last as f64 * scale + lasts)
    })
}
