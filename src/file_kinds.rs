use serde::Deserialize;
use std::{collections::HashMap, fs::File, io::Read as _, path::Path, sync::LazyLock};

#[derive(Deserialize)]
pub struct Kind<'a> {
    names: &'a str,
    pub save: Option<&'a str>,
    #[serde(default)]
    pub sequence: bool,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    probe: bool,
}

static FILES: LazyLock<HashMap<&str, Vec<Kind<'static>>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../libraries/core/files.json")).expect("file kinds")
});

impl Kind<'static> {
    pub fn endings(&self) -> impl Iterator<Item = &'static str> {
        self.names.split_ascii_whitespace()
    }

    pub fn first(&self) -> &'static str {
        self.endings().next().unwrap()
    }
}

pub fn writers(group: &str) -> impl Iterator<Item = &'static Kind<'static>> {
    FILES[group].iter().filter(|kind| kind.save.is_some())
}

pub fn kind(group: &str, ending: &str) -> Option<&'static Kind<'static>> {
    FILES[group]
        .iter()
        .find(|kind| kind.endings().any(|name| name.eq_ignore_ascii_case(ending)))
}

pub fn accepts(group: &str, ending: &str) -> bool {
    kind(group, ending).is_some()
}

pub fn picture(path: &Path) -> Option<&'static Kind<'static>> {
    kind("Images", path.extension()?.to_str()?).filter(|kind| kind.save.is_some())
}

pub fn media() -> impl Iterator<Item = &'static str> {
    ["Images", "Films", "Sounds"]
        .into_iter()
        .flat_map(|group| FILES[group].iter().flat_map(Kind::endings))
}

pub fn detect(
    path: &Path,
    identify: impl FnOnce(&Path) -> Option<&'static str>,
) -> Option<(&'static str, Option<&'static str>)> {
    let mut head = vec![];
    File::open(path)
        .ok()?
        .take(1 << 16)
        .read_to_end(&mut head)
        .ok()?;
    let first = head.as_slice();
    let ending = match first {
        [b'p', b'l', b'y', b'\r' | b'\n', ..] => {
            return Some((
                "ply",
                only_dots(first).map(|dots| if dots { "Scans" } else { "Models" }),
            ));
        }
        [_, _, _, _, 0xe0, 0xa5, a, b, ..] => {
            return Some((
                "aseprite",
                Some(if u16::from_le_bytes([*a, *b]) > 1 {
                    "Films"
                } else {
                    "Images"
                }),
            ));
        }
        [_, _, _, _, b'f', b't', b'y', b'p', a, b, c, d, ..] => match &[*a, *b, *c, *d] {
            b"mif1" | b"msf1" | b"heic" | b"heix" | b"hevc" => "heic",
            b"avif" | b"avis" => "avif",
            b"crx " => "cr3",
            b"M4A " => "m4a",
            b"qt  " => "mov",
            _ => "mp4",
        },
        _ if first.starts_with(b"glTF") => "glb",
        _ if first.starts_with(b"LASF") => "las",
        _ if first.starts_with(b"ASTM-E57") => "e57",
        _ if first.starts_with(b"fLaC") => "flac",
        _ if first.starts_with(b"ID3") => "mp3",
        _ if first.starts_with(b"OggS") => "ogg",
        _ if first.starts_with(b"RIFF") && first.get(8..12) == Some(b"WAVE") => "wav",
        _ if first.starts_with(b"8BPS\0\x02") => "psb",
        _ if first.starts_with(b"8BPS") => "psd",
        _ if first.get(4..12) == Some(b"jP  \r\n\x87\n") => "jp2",
        _ if first.starts_with(b"\xff\x4f\xff\x51") => "j2k",
        _ if first.starts_with(b"FUJIFILM") => "raf",
        _ if first.starts_with(b"SDPX") || first.starts_with(b"XPDS") => "dpx",
        _ if first.starts_with(b"\xff\x0a") || first.get(4..8) == Some(b"JXL ") => "jxl",
        _ if first.starts_with(b"PK\x03\x04") && first.windows(3).any(|b| b == b"xl/") => "xlsx",
        _ if first.windows(4).take(1024).any(|s| s == b"<svg") => "svg",
        _ if first.starts_with(b"\x1aE\xdf\xa3") => "mkv",
        _ if first.starts_with(b"FLV") => "flv",
        _ if first.first() == Some(&0x47) && first.get(188) == Some(&0x47) => "ts",
        _ => image::guess_format(first)
            .ok()
            .and_then(|f| f.extensions_str().first().copied())
            .or_else(|| {
                path.extension()
                    .and_then(|e| e.to_str())
                    .and_then(|e| kind("Films", e))
                    .map(|kind| kind.first())
            })?,
    };
    let ambiguous = accepts("Films", ending)
        || ["Images", "Sounds"]
            .iter()
            .any(|group| kind(group, ending).is_some_and(|k| k.probe));
    Some((ending, ambiguous.then(|| identify(path)).flatten()))
}

fn only_dots(head: &[u8]) -> Option<bool> {
    let head = String::from_utf8_lossy(head);
    let (head, _) = head.split_once("end_header")?;
    let faces = |line: &str| {
        let count = line.trim().strip_prefix("element face ");
        count.is_some_and(|count| count.trim() != "0")
    };
    Some(!head.lines().any(faces))
}
