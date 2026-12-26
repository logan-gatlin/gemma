pub(super) use super::widget::{Blank, Language, LongText, Page, Piece, Widget, single_line};
use super::{parts::Part, surface::Surface, widget::same_layout};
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

#[derive(Clone, Deserialize)]
pub struct Popup {
    pub name: String,
    pub surface: Option<Surface>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Display {
    #[serde(skip)]
    pub source: Option<Arc<serde_json::value::RawValue>>,
    pub widgets: Vec<Widget>,
    pub popup: Option<Popup>,
    pub parts: Vec<Control>,
    pub faces: Vec<Face>,
    pub lines: Vec<Line>,
    pub driven: Values,
    pub item: Vec<(usize, usize)>,
    pub counts: [HashMap<String, usize>; 2],
    pub busy: bool,
    pub error: Option<String>,
    pub media_error: Option<String>,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub key: String,
    #[serde(default)]
    pub path: Vec<usize>,
    pub name: Option<String>,
    pub sets: Vec<String>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Face {
    pub key: String,
    pub room: f32,
    pub least: f32,
    pub widget: Widget,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub port: String,
    pub widget: Widget,
}

impl Display {
    pub fn line(&self, port: &str) -> Option<&Widget> {
        let line = self.lines.iter().find(|line| line.port == port)?;
        Some(&line.widget)
    }

    pub fn control(&self, key: &str) -> Option<&Control> {
        self.parts.iter().find(|part| part.key == key)
    }

    pub fn face(&self, key: &str, room: f32) -> Option<&Face> {
        let mut faces = self.faces.iter();
        faces.find(|face| face.key == key && face.room == room)
    }

    pub fn failed(error: &serde_json::Error) -> Self {
        Self {
            error: Some(error.to_string()),
            ..Self::default()
        }
    }

    pub fn same_case(&self, other: &Self) -> bool {
        self.item == other.item
            && self.counts == other.counts
            && self.busy == other.busy
            && self.error == other.error
            && self.media_error == other.media_error
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        same_layout(&self.widgets, &other.widgets)
            && self.lines.len() == other.lines.len()
            && self.lines.iter().zip(&other.lines).all(|(a, b)| {
                let same = a.widget.same_layout(&b.widget);
                same && a.port == b.port
            })
    }

    pub fn same_card(&self, next: &Self) -> bool {
        match (&self.widgets[..], &next.widgets[..]) {
            ([Widget::Card { root: a, .. }], [Widget::Card { root: b, .. }]) => a == b,
            _ => true,
        }
    }

    pub fn changed(&self, next: &Self, spec: &gemma::Interface) -> Vec<bool> {
        let mut changed = vec![];
        self.compare(next, spec, (&self.widgets, &next.widgets), &mut changed);
        changed
    }

    fn compare(
        &self,
        next: &Self,
        spec: &gemma::Interface,
        (old, new): (&[Widget], &[Widget]),
        changed: &mut Vec<bool>,
    ) {
        for (a, b) in old.iter().zip(new) {
            if let (Widget::Card { face: a, .. }, Widget::Card { face: b, .. }) = (a, b) {
                let old = a.iter().flat_map(|face| &face.children).collect::<Vec<_>>();
                let new = b.iter().flat_map(|face| &face.children).collect::<Vec<_>>();
                changed.extend((0..new.len()).map(|i| old.get(i) != new.get(i)));
                continue;
            }
            if let Some(parts) = a.parts().zip(b.parts())
                && !b.unused(spec)
            {
                self.compare(next, spec, parts, changed);
                continue;
            }
            let driven = |display: &Self| display.driven.get(b.binding()?).cloned();
            changed.push(a != b || driven(self) != driven(next));
        }
    }

    pub fn lamps(&self, node: &str) -> Vec<String> {
        let mut lamps = vec![];
        for widget in &self.widgets {
            widget.visit_surfaces(&mut |part| {
                lamps.extend(part.sent.as_ref().map(|sent| sent.control(node).to_owned()));
            });
        }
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
    let (width, height) = (spec.width * 2, spec.height * 2);
    let new = crate::icons::render(&spec.markup, 0xf1f4fa, width, height);
    let new = new.map_err(|error| format!("svg: {error}"))?;
    *image = Arc::downgrade(&new);
    Ok(new)
}

#[derive(Deserialize)]
struct ImageSpec {
    width: u32,
    height: u32,
    #[serde(default)]
    markup: String,
    pixels: Option<u32>,
    #[serde(default)]
    columns: u32,
    #[serde(default)]
    rows: u32,
}

fn pixels(bytes: Vec<u8>, columns: u32, rows: u32) -> Result<Arc<gpui::RenderImage>, String> {
    if !(1..=2048).contains(&columns) || !(1..=2048).contains(&rows) {
        return Err("image: expected 1 to 2048 pixels on a side".into());
    }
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
        if !(1..=1024).contains(&width) || !(1..=1024).contains(&height) {
            return Err("SVG dimensions must be between 1 and 1024".into());
        }
        if let Some(number) = spec.pixels {
            let print = super::parts::print(number).ok_or("image: the pixels are missing")?;
            let texture = pixels(print.to_vec(), spec.columns, spec.rows)?;
            return Ok(Self {
                width,
                height,
                texture,
            });
        }
        let texture = drawn(SvgSpec {
            markup: spec.markup,
            width,
            height,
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
            let part =
                |text: &str| json!({"type":"surface","width":9,"height":9,"root":{"text":text}});
            let row = json!({"type":"row","children":[part(left), part(right)]});
            let field = json!({"type":"textEditor","binding":"note"});
            let shown = json!({"widgets":[row, part("same"), field],"driven":{"note":note}});
            serde_json::from_value(shown).unwrap()
        };
        let old = display("1", "2", "a");
        for (next, expected) in [
            (display("1", "2", "a"), [false, false, false, false]),
            (display("1", "3", "a"), [false, true, false, false]),
            (display("1", "2", "b"), [false, false, false, true]),
        ] {
            assert_eq!(old.changed(&next, &gemma::Interface::default()), expected);
        }
    }

    #[test]
    fn a_picture_keeps_its_pixels_and_must_fill_its_size() {
        let picture = |columns, rows| pixels(vec![0, 0, 255, 255, 0, 255, 0, 128], columns, rows);
        let image = picture(2, 1).unwrap();
        assert_eq!(image.as_bytes(0).unwrap(), [0, 0, 255, 255, 0, 255, 0, 128]);
        assert!(picture(2, 2).is_err() && picture(1, 1).is_err() && picture(0, 1).is_err());
    }
}
