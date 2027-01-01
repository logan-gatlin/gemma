pub(super) use super::surface::Surface;
pub(super) use super::widget::{Blank, Card, Language, LongText, Page, Paper, Piece, single_line};
use super::{
    parts::Part,
    surface::{Primitive, Root},
};
use gemma::Values;
use serde::{Deserialize, Deserializer};
use std::{
    collections::HashMap,
    rc::Rc,
    sync::{Arc, LazyLock, Mutex, PoisonError, Weak},
};

pub(super) fn legible(text: &str) -> (String, Rc<[usize]>) {
    let start = text.len() - text.trim_start_matches(' ').len();
    let end = text.trim_end_matches(' ').len();
    let (mut line, mut places) = (String::new(), vec![]);
    for (at, c) in text.char_indices() {
        places.resize(at + c.len_utf8(), line.len());
        match c {
            '\r' if text[at..].starts_with("\r\n") => {}
            '\r' | '\n' => line.push('↵'),
            '\t' => line.push('⇥'),
            ' ' if at < start || at >= end => line.push('␣'),
            c if c.is_control() => line.push('\u{fffd}'),
            c => line.push(c),
        }
    }
    places.push(line.len());
    (line, places.into())
}

pub type Source = Option<Arc<serde_json::value::RawValue>>;

#[derive(Clone, Deserialize)]
pub struct Popup {
    pub name: String,
    pub surface: Option<Surface>,
}

pub use gemma::CodeError;

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Display {
    #[serde(skip)]
    pub source: Source,
    #[serde(skip)]
    pub field_layout: Option<Root>,
    pub card: Option<Card>,
    pub popup: Option<Popup>,
    pub lines: Vec<Line>,
    pub driven: Values,
    pub limits: Option<Values>,
    pub counts: [HashMap<String, usize>; 2],
    pub busy: bool,
    pub error: Option<String>,
    pub media_error: Option<String>,
    pub code_error: Option<CodeError>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub port: String,
    pub surface: Surface,
}

impl Display {
    pub(super) fn drop_images(&mut self) {
        fn clear(root: &mut Root) {
            if root.image.is_none() && root.children.is_empty() {
                return;
            }
            let part = Arc::make_mut(&mut root.0);
            part.image = None;
            for child in &mut part.children {
                clear(child);
            }
        }
        self.source = None;
        if let Some(card) = &mut self.card {
            clear(&mut card.root);
            if let Some(face) = &mut card.face {
                clear(face);
            }
        }
        if let Some(layout) = &mut self.field_layout {
            clear(layout);
        }
        if let Some(surface) = self.popup.as_mut().and_then(|popup| popup.surface.as_mut()) {
            clear(&mut surface.root);
        }
        for line in &mut self.lines {
            clear(&mut line.surface.root);
        }
    }

    pub fn line(&self, port: &str) -> Option<&Surface> {
        let line = self.lines.iter().find(|line| line.port == port)?;
        Some(&line.surface)
    }

    pub fn failed(error: &serde_json::Error) -> Self {
        Self {
            error: Some(error.to_string()),
            ..Self::default()
        }
    }

    pub fn same_case(&self, other: &Self) -> bool {
        self.counts == other.counts
            && self.busy == other.busy
            && self.error == other.error
            && self.media_error == other.media_error
            && self.code_error == other.code_error
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        self.card.is_some() == other.card.is_some()
            && self
                .card
                .iter()
                .zip(&other.card)
                .all(|(a, b)| a.same_layout(b))
            && self.lines.len() == other.lines.len()
            && self.lines.iter().zip(&other.lines).all(|(a, b)| {
                a.port == b.port
                    && a.surface.width == b.surface.width
                    && a.surface.height == b.surface.height
            })
    }

    pub fn same_card(&self, next: &Self) -> bool {
        self.card.as_ref().map(|c| &c.root) == next.card.as_ref().map(|c| &c.root)
    }

    pub fn digits<'a>(&'a self, next: &'a Self) -> Option<(&'a str, &'a str)> {
        fn child<'a>(a: &'a Root, b: &'a Root) -> Option<(&'a Root, &'a Root)> {
            let ([child], [next]) = (a.children.as_slice(), b.children.as_slice()) else {
                return None;
            };
            (a.text == b.text && a.same_ink(b)).then_some((child, next))
        }
        let a = self.card.as_ref()?.face.as_ref()?;
        let b = next.card.as_ref()?.face.as_ref()?;
        let (a, b) = child(a, b)?;
        let (a, b) = child(a, b)?;
        if a.edit.is_some()
            || a.shows.is_some()
            || !a.same_ink(b)
            || !a.children.is_empty()
            || !b.children.is_empty()
        {
            return None;
        }
        let (before, after) = (a.text.as_deref()?, b.text.as_deref()?);
        if before.len() != after.len()
            || !before
                .bytes()
                .zip(after.bytes())
                .all(|(a, b)| a == b || a.is_ascii_digit() && b.is_ascii_digit())
        {
            return None;
        }
        Some((before, after))
    }

    pub fn changed(&self, next: &Self) -> Vec<bool> {
        fn children(display: &Display) -> &[Root] {
            display
                .card
                .as_ref()
                .and_then(|c| c.face.as_ref())
                .map_or(&[], |face| &face.children)
        }
        let old = children(self);
        children(next)
            .iter()
            .enumerate()
            .map(|(i, part)| old.get(i).is_none_or(|old| !old.same_print(part)))
            .collect()
    }

    pub fn visit(&self, f: &mut impl FnMut(&Primitive)) {
        if let Some(card) = &self.card {
            card.visit(f);
        }
    }

    pub fn visit_controls(&self, visit: &mut impl FnMut(&Primitive)) {
        self.visit(visit);
        let popup = self.popup.iter().filter_map(|popup| popup.surface.as_ref());
        for surface in self.lines.iter().map(|line| &line.surface).chain(popup) {
            surface.root.visit(visit);
        }
    }

    pub fn turned(&self, control: &str) -> Option<f32> {
        let mut turned = None;
        self.visit_controls(&mut |part| {
            if part.drag.iter().any(|drag| drag.moves(control)) {
                turned = turned.or(part.turn);
            }
        });
        turned
    }

    pub fn lamps(&self, node: &str) -> Vec<String> {
        let mut lamps = vec![];
        self.visit(&mut |part| {
            lamps.extend(part.sent.as_ref().map(|sent| sent.control(node).to_owned()));
        });
        lamps
    }
}

#[derive(Eq, Hash, PartialEq)]
struct SvgSpec {
    markup: String,
    width: u32,
    height: u32,
}

fn drawn(spec: SvgSpec) -> Result<Arc<gpui::RenderImage>, String> {
    type Slot = Arc<Mutex<Weak<gpui::RenderImage>>>;
    static DRAWN: LazyLock<Mutex<HashMap<Arc<SvgSpec>, Slot>>> = LazyLock::new(Mutex::default);
    let spec = Arc::new(spec);
    let slot = {
        let mut drawn = DRAWN.lock().unwrap_or_else(PoisonError::into_inner);
        if !drawn.contains_key(&spec) {
            let shown = |image: &Mutex<Weak<_>>| image.lock().is_ok_and(|i| i.strong_count() > 0);
            drawn.retain(|_, slot| Arc::strong_count(slot) > 1 || shown(slot));
        }
        drawn.entry(spec.clone()).or_default().clone()
    };
    let mut image = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(image) = image.upgrade() {
        return Ok(image);
    }
    let (width, height) = (spec.width, spec.height);
    let new = crate::icons::render(&spec.markup, 0xf1f4fa, width, height);
    let new = new.map_err(|error| format!("svg: {error}"))?;
    *image = Arc::downgrade(&new);
    Ok(new)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ImagePixels {
    Shared(u64),
    Inline(String),
}

#[derive(Deserialize)]
struct ImageSpec {
    width: u32,
    height: u32,
    #[serde(default)]
    markup: String,
    pixels: Option<ImagePixels>,
    columns: u32,
    rows: u32,
}

fn pixels(bytes: Vec<u8>, columns: u32, rows: u32) -> Result<Arc<gpui::RenderImage>, String> {
    let bgra = image::RgbaImage::from_raw(columns, rows, bytes)
        .filter(|image| image.as_raw().len() == 4 * columns as usize * rows as usize)
        .ok_or("image: the pixels do not fill it")?;
    Ok(Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
        bgra,
    )])))
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(try_from = "ImageSpec")]
pub struct SvgImage {
    pub width: u32,
    pub height: u32,
    pub texture: Arc<gpui::RenderImage>,
}

impl Part for SvgImage {
    const EXPECTED: &'static str = "struct ImageSpec";

    fn decode<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::deserialize(d)
    }
}

impl TryFrom<ImageSpec> for SvgImage {
    type Error = String;

    fn try_from(spec: ImageSpec) -> Result<Self, String> {
        let (width, height) = (spec.width, spec.height);
        if width == 0 || height == 0 {
            return Err("image: expected a positive size".into());
        }
        let (columns, rows) = (spec.columns, spec.rows);
        if !(1..=8192).contains(&columns) || !(1..=8192).contains(&rows) {
            return Err("image: expected 1 to 8192 pixels on a side".into());
        }
        if let Some(source) = spec.pixels {
            use base64::{Engine as _, prelude::BASE64_STANDARD};
            let bytes = match source {
                ImagePixels::Shared(number) => super::parts::print(number)
                    .ok_or("image: the pixels are missing")?
                    .to_vec(),
                ImagePixels::Inline(data) => {
                    let packed = BASE64_STANDARD.decode(data).map_err(|e| e.to_string())?;
                    zstd::bulk::decompress(&packed, 4 * columns as usize * rows as usize)
                        .map_err(|e| e.to_string())?
                }
            };
            let texture = pixels(bytes, columns, rows)?;
            return Ok(Self {
                width,
                height,
                texture,
            });
        }
        let texture = drawn(SvgSpec {
            markup: spec.markup,
            width: columns,
            height: rows,
        })?;
        Ok(Self {
            width,
            height,
            texture,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_parts_that_look_different_count_as_changed() {
        let display = |left: &str, right: &str, note: &str| -> Display {
            let part = |text: &str| json!({"text":text});
            let shown = json!({"card":{"root":{},"face":{"children":[part(left), part(right), part("same"), part(note)]}}});
            serde_json::from_value(shown).unwrap()
        };
        let old = display("1", "2", "a");
        for (next, expected) in [
            (display("1", "2", "a"), [false, false, false, false]),
            (display("1", "3", "a"), [false, true, false, false]),
            (display("1", "2", "b"), [false, false, false, true]),
        ] {
            assert_eq!(old.changed(&next), expected);
        }
    }

    #[test]
    fn a_new_handler_keeps_the_print_but_not_a_different_shape() {
        let key = |ticket: u32, width: u32| -> Display {
            let area = json!({"size":[100,20],"d":format!("M0 0L{width} 10"),"reach":3});
            let press = json!({"type":"hand","name":format!("key {ticket}"),"area":area});
            let face = json!({"children":[{"press":press}]});
            serde_json::from_value(json!({"card":{"root":{},"face":face}})).unwrap()
        };
        let old = key(1, 10);
        assert_eq!(old.changed(&key(2, 10)), [false]);
        assert_eq!(old.changed(&key(3, 20)), [true]);
    }

    #[test]
    fn a_picture_keeps_its_pixels_and_must_fill_its_size() {
        let picture = |columns, rows| pixels(vec![0, 0, 255, 255, 0, 255, 0, 128], columns, rows);
        let image = picture(2, 1).unwrap();
        assert_eq!(image.as_bytes(0).unwrap(), [0, 0, 255, 255, 0, 255, 0, 128]);
        assert!(picture(2, 2).is_err() && picture(1, 1).is_err() && picture(0, 1).is_err());
    }
}
