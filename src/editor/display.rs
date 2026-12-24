use super::{
    layout::PREVIEW_ROWS,
    parts::Part,
    surface::{Drawing, Primitive, Surface},
};
use gemma::Values;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, PoisonError, Weak},
};

pub(super) fn single_line(text: &str) -> Cow<'_, str> {
    let breaks = ['\r', '\n', '\t'];
    if text.contains(breaks) {
        text.replace(breaks, " ").into()
    } else {
        text.into()
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Display {
    pub widgets: Vec<Widget>,
    pub input: Values,
    pub output: Values,
    pub readouts: HashMap<String, String>,
    pub numeric: HashMap<String, String>,
    pub driven: Values,
    pub masked: HashMap<String, Vec<bool>>,
    pub item: Vec<(usize, usize)>,
    pub counts: [HashMap<String, usize>; 2],
    pub busy: bool,
    pub error: Option<String>,
    pub media_error: Option<String>,
}

impl Display {
    pub fn failed(error: &serde_json::Error) -> Self {
        Self {
            error: Some(error.to_string()),
            ..Self::default()
        }
    }

    pub fn same_samples(&self, other: &Self) -> bool {
        self.input == other.input
            && self.output == other.output
            && self.item == other.item
            && self.counts == other.counts
    }

    pub fn same_case(&self, other: &Self) -> bool {
        self.item == other.item
            && self.counts == other.counts
            && self.busy == other.busy
            && self.error == other.error
            && self.media_error == other.media_error
    }

    pub fn keep_samples(&mut self, previous: &Self) {
        self.input.clone_from(&previous.input);
        self.output.clone_from(&previous.output);
        self.item.clone_from(&previous.item);
        self.counts.clone_from(&previous.counts);
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        same_layout(&self.widgets, &other.widgets)
            && (self.readouts == other.readouts
                || !self.widgets.iter().any(Widget::has_nested_ports))
    }

    pub fn role(&self, input: &str) -> Option<gemma::Role> {
        self.widgets.iter().find_map(|widget| widget.role(input))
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

    pub fn effective<'a>(&'a self, key: &str, config: &'a Values) -> &'a Value {
        self.driven
            .get(key)
            .or_else(|| {
                self.masked
                    .contains_key(key)
                    .then(|| self.input.get(key))
                    .flatten()
            })
            .or_else(|| config.get(key))
            .unwrap_or(&Value::Null)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Text,
    JavaScript,
    TypeScript,
    Json,
    Wgsl,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    pub width: Option<f32>,
    pub size: Option<f32>,
    pub monospace: bool,
    pub wrap: bool,
    pub footer: bool,
    pub sheet: bool,
    pub hint: String,
    pub rows: usize,
    pub shows: Vec<Piece>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub text: String,
    #[serde(default)]
    pub blank: Option<Blank>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Blank {
    Open,
    Filled,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            width: None,
            size: None,
            monospace: false,
            wrap: true,
            footer: true,
            sheet: false,
            hint: "Write text…".into(),
            rows: PREVIEW_ROWS,
            shows: Vec::new(),
        }
    }
}

impl Language {
    pub fn module(path: &std::path::Path) -> Self {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("ts" | "cts" | "mts" | "tsx") => Self::TypeScript,
            _ => Self::JavaScript,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::JavaScript => "JavaScript",
            Self::TypeScript => "TypeScript",
            Self::Json => "JSON",
            Self::Wgsl => "WGSL",
        }
    }

    pub fn multiline_preview(self) -> bool {
        matches!(self, Self::Text | Self::Wgsl)
    }

    pub fn code(self) -> bool {
        self != Self::Text
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Justify {
    Start,
    Center,
    End,
    Between,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Packing {
    pub gap: Option<u16>,
    pub align: Option<Align>,
    pub justify: Option<Justify>,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Widget {
    Surface(Surface),
    Number(Control),
    TextLine {
        binding: String,
        #[serde(default)]
        hint: String,
    },
    LabelValue {
        formatted: Option<String>,
        label: String,
        value: String,
    },
    Readout {
        formatted: Option<String>,
        #[serde(default)]
        unit: String,
        source: Source,
        #[serde(default)]
        label: String,
    },
    TextEditor {
        binding: String,
        label: Option<String>,
        #[serde(default)]
        language: Language,
        #[serde(default)]
        page: Page,
        #[serde(default)]
        help: Vec<(String, String)>,
    },
    Legend {
        text: String,
    },
    Ports {
        widget: Box<Widget>,
        input: Option<String>,
        output: Option<String>,
        at: Option<f32>,
        role: Option<gemma::Role>,
    },
    Row {
        children: Vec<Widget>,
        #[serde(flatten)]
        packing: Packing,
    },
    Column {
        children: Vec<Widget>,
        #[serde(flatten)]
        packing: Packing,
    },
}

#[derive(Clone, Default, Deserialize, PartialEq)]
pub struct Control {
    pub binding: String,
    pub face: Option<Arc<Drawing>>,
    #[serde(default, rename = "faceHeader")]
    pub face_header: f32,
    #[serde(default, rename = "inlineEntry")]
    pub inline_entry: bool,
    #[serde(default, rename = "entryStops")]
    pub entry_stops: Vec<(usize, f32)>,
    #[serde(default)]
    pub path: String,
    pub label: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub from: Option<f64>,
    #[serde(default)]
    pub unit: String,
    pub profile: Option<String>,
    pub formatted: Option<String>,
    #[serde(rename = "editText")]
    pub edit_text: Option<String>,
    #[serde(default)]
    pub standalone: bool,
    #[serde(default)]
    pub compact: bool,
    #[serde(default)]
    pub precise: bool,
}

impl Control {
    pub fn unit_space(&self) -> &str {
        match self.profile.as_deref() {
            Some("duration") => "min",
            Some("percentage") => "%",
            _ => &self.unit,
        }
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "key", rename_all = "lowercase")]
pub enum Source {
    Input(String),
    Output(String),
}

impl Source {
    pub fn id(&self) -> String {
        match self {
            Self::Input(key) => format!("input:{key}"),
            Self::Output(key) => format!("output:{key}"),
        }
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

fn pixels(mut bytes: Vec<u8>, columns: u32, rows: u32) -> Result<Arc<gpui::RenderImage>, String> {
    if !(1..=2048).contains(&columns) || !(1..=2048).contains(&rows) {
        return Err("image: expected 1 to 2048 pixels on a side".into());
    }
    for pixel in bytes.as_chunks_mut::<4>().0 {
        match pixel[3] {
            0 => *pixel = [0; 4],
            _ => pixel.swap(0, 2),
        }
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

impl Widget {
    pub fn content(&self) -> &Self {
        let mut inner = self;
        while let Self::Ports { widget, .. } = inner {
            inner = widget;
        }
        inner
    }

    pub fn unused(&self, spec: &gemma::Interface) -> bool {
        let mut inner = self;
        let mut ports = 0;
        while let Self::Ports {
            widget,
            input,
            output,
            ..
        } = inner
        {
            if output.is_some() || input.as_ref().is_some_and(|key| !spec.unused.contains(key)) {
                return false;
            }
            ports += 1;
            inner = widget;
        }
        ports > 0 || self.binding().is_some_and(|key| spec.unused.contains(key))
    }

    pub fn binding(&self) -> Option<&str> {
        use Widget::*;
        match self {
            Surface(s) => s.binding.as_deref(),
            Number(c) => Some(&c.binding),
            TextEditor { binding, .. } | TextLine { binding, .. } => Some(binding),
            _ => None,
        }
    }

    fn role(&self, port: &str) -> Option<gemma::Role> {
        match self {
            Self::Ports {
                input: Some(input),
                role: Some(role),
                ..
            } if input == port => Some(*role),
            Self::Ports { widget, .. } => widget.role(port),
            Self::Surface(s) => {
                let mut found = None;
                s.root.visit(&mut |part| {
                    let anchor = part
                        .anchors
                        .iter()
                        .find(|a| a.input.as_deref() == Some(port));
                    found = found.or(anchor.and_then(|a| a.role));
                });
                found
            }
            Self::Row { children, .. } | Self::Column { children, .. } => {
                children.iter().find_map(|child| child.role(port))
            }
            _ => None,
        }
    }

    pub fn visit_surfaces(&self, f: &mut impl FnMut(&Primitive)) {
        match self {
            Self::Surface(s) => s.root.visit(f),
            Self::Ports { widget, .. } => widget.visit_surfaces(f),
            Self::Row { children, .. } | Self::Column { children, .. } => {
                children.iter().for_each(|child| child.visit_surfaces(f));
            }
            _ => {}
        }
    }

    fn has_nested_ports(&self) -> bool {
        match self {
            Self::Surface(s) => s.root.has_anchors(),
            Self::Ports { widget, .. } => widget.has_nested_ports(),
            Self::Row { children, .. } | Self::Column { children, .. } => {
                children.iter().any(Self::has_nested_ports)
            }
            _ => false,
        }
    }

    pub fn same_layout(&self, next: &Self) -> bool {
        use Widget::*;
        match (self, next) {
            (Surface(a), Surface(b)) => {
                a.width == b.width
                    && a.height == b.height
                    && a.grow == b.grow
                    && a.key_bank() == b.key_bank()
                    && a.label == b.label
                    && ((!a.root.has_anchors() && !b.root.has_anchors())
                        || a.root.same_layout(&b.root))
            }
            (Number(a), Number(b)) => {
                a.binding == b.binding
                    && same_face_size(&a.face, &b.face)
                    && a.face_header == b.face_header
                    && a.compact == b.compact
                    && a.standalone == b.standalone
                    && a.precise == b.precise
                    && a.label == b.label
                    && a.profile == b.profile
                    && a.unit_space() == b.unit_space()
                    && (a.profile.as_deref() != Some("duration") || a.min == b.min)
            }
            (LabelValue { label: a, .. }, LabelValue { label: b, .. })
            | (Readout { label: a, .. }, Readout { label: b, .. }) => a == b,
            (
                Ports {
                    widget: a,
                    input: ai,
                    output: ao,
                    at: ap,
                    ..
                },
                Ports {
                    widget: b,
                    input: bi,
                    output: bo,
                    at: bp,
                    ..
                },
            ) => ai == bi && ao == bo && ap == bp && a.same_layout(b),
            (
                Row {
                    children: a,
                    packing: x,
                },
                Row {
                    children: b,
                    packing: y,
                },
            )
            | (
                Column {
                    children: a,
                    packing: x,
                },
                Column {
                    children: b,
                    packing: y,
                },
            ) => x == y && same_layout(a, b),
            _ => self == next,
        }
    }
}

fn same_layout(a: &[Widget], b: &[Widget]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(left, right)| left.same_layout(right))
}

fn same_face_size(a: &Option<Arc<Drawing>>, b: &Option<Arc<Drawing>>) -> bool {
    let size = |face: &Arc<Drawing>| (face.width, face.height);
    a.as_ref().map(size) == b.as_ref().map(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_its_pixels_and_must_fill_its_size() {
        let picture = |columns, rows| pixels(vec![255, 0, 0, 255, 0, 255, 0, 128], columns, rows);
        let image = picture(2, 1).unwrap();
        assert_eq!(image.as_bytes(0).unwrap(), [0, 0, 255, 255, 0, 255, 0, 128]);
        assert!(picture(2, 2).is_err() && picture(1, 1).is_err() && picture(0, 1).is_err());
    }
}
