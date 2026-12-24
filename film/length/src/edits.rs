use std::io::{Read, Seek, SeekFrom};

const LARGEST: u64 = 1 << 28;

pub struct Edits {
    pub skip: f64,
    pub length: f64,
}

fn number(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0, |sum, byte| sum << 8 | u64::from(*byte))
}

fn header(bytes: &[u8]) -> Option<(&[u8], u64, usize)> {
    let kind = bytes.get(4..8)?;
    match number(&bytes[..4]) {
        0 => Some((kind, u64::MAX, 8)),
        1 => Some((kind, number(bytes.get(8..16)?), 16)),
        size => Some((kind, size, 8)),
    }
}

fn boxes<'a>(mut rest: &'a [u8], wanted: &'static [u8; 4]) -> impl Iterator<Item = &'a [u8]> {
    std::iter::from_fn(move || {
        loop {
            let (kind, size, start) = header(rest)?;
            let size = usize::try_from(size).unwrap_or(rest.len()).min(rest.len());
            let inside = rest.get(start..size)?;
            rest = &rest[size..];
            if kind == wanted {
                return Some(inside);
            }
        }
    })
}

fn within<'a>(outer: &'a [u8], path: &[&'static [u8; 4]]) -> Option<&'a [u8]> {
    path.iter()
        .try_fold(outer, |inside, wanted| boxes(inside, wanted).next())
}

fn timescale(times: &[u8]) -> Option<f64> {
    let at = if *times.first()? == 1 { 20 } else { 12 };
    let scale = number(times.get(at..at + 4)?);
    (scale > 0).then_some(scale as f64)
}

fn movie(file: &mut (impl Read + Seek)) -> Option<Vec<u8>> {
    let mut at = 0;
    loop {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut head = vec![];
        file.by_ref().take(16).read_to_end(&mut head).ok()?;
        let (kind, size, start) = header(&head)?;
        if at == 0 && kind != b"ftyp" || size < start as u64 {
            return None;
        }
        if kind == b"moov" {
            let mut inside = vec![];
            file.seek(SeekFrom::Start(at + start as u64)).ok()?;
            let size = (size - start as u64).min(LARGEST);
            file.by_ref().take(size).read_to_end(&mut inside).ok()?;
            return Some(inside);
        }
        at = at.checked_add(size)?;
    }
}

fn track<'a>(movie: &'a [u8], kind: &[u8]) -> Option<&'a [u8]> {
    boxes(movie, b"trak").find(|track| {
        let enabled = within(track, &[b"tkhd"]).and_then(|about| about.get(3));
        within(track, &[b"mdia", b"hdlr"]).and_then(|about| about.get(8..12)) == Some(kind)
            && (kind == b"soun" || enabled.is_some_and(|flags| flags & 1 == 1))
    })
}

fn listed(movie: &[u8], track: &[u8]) -> Option<Edits> {
    let whole = timescale(within(movie, &[b"mvhd"])?)?;
    let own = timescale(within(track, &[b"mdia", b"mdhd"])?)?;
    let list = within(track, &[b"edts", b"elst"])?;
    let wide = if *list.first()? == 1 { 8 } else { 4 };
    let (mut skip, mut length, mut begun) = (0., 0., false);
    for entry in list.get(8..)?.chunks_exact(2 * wide + 4) {
        let lasts = number(&entry[..wide]) as f64 / whole;
        length += lasts;
        let from = number(&entry[wide..2 * wide]);
        if begun {
            continue;
        }
        begun = from >> (8 * wide - 1) == 0;
        skip += if begun { from as f64 / own } else { -lasts };
    }
    Some(Edits { skip, length })
}

pub fn edits(file: &mut (impl Read + Seek)) -> Option<Edits> {
    let movie = movie(file)?;
    listed(&movie, track(&movie, b"soun")?)
}

pub fn picture(file: &mut (impl Read + Seek)) -> Option<f64> {
    let movie = movie(file)?;
    let track = track(&movie, b"vide")?;
    let whole = || {
        let times = within(track, &[b"mdia", b"mdhd"])?;
        let lasts = if *times.first()? == 1 {
            number(times.get(24..32)?)
        } else {
            number(times.get(16..20)?)
        };
        Some(lasts as f64 / timescale(times)?)
    };
    let listed = listed(&movie, track).map(|edits| edits.length);
    listed
        .filter(|length| *length > 0.)
        .or_else(whole)
        .filter(|length| *length > 0.)
}
