use super::{
    parts::Part,
    surface::{Drawing, Surface},
};
use base64::Engine;
use gemma::Values;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Weak},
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
    pub port_cap: Option<Arc<Drawing>>,
    pub port_label: Option<super::layout::Print>,
    pub input: Values,
    pub output: Values,
    pub plots: Values,
    pub readouts: HashMap<String, String>,
    pub numeric: HashMap<String, String>,
    pub shares: HashMap<String, Vec<String>>,
    pub driven: Values,
    pub masked: HashMap<String, Vec<bool>>,
    pub active: std::collections::HashSet<String>,
    pub item: Vec<(usize, usize)>,
    pub busy: bool,
    pub error: Option<String>,
    pub media_error: Option<String>,
}

impl Display {
    pub fn failed(id: &str, error: &serde_json::Error) -> Self {
        Self {
            error: Some(format!("{id}.display: {error}")),
            ..Self::default()
        }
    }

    pub fn same_samples(&self, other: &Self) -> bool {
        self.input == other.input
            && self.output == other.output
            && self.plots == other.plots
            && self.active == other.active
            && self.item == other.item
    }

    pub fn keep_samples(&mut self, previous: &Self) {
        self.input.clone_from(&previous.input);
        self.output.clone_from(&previous.output);
        self.plots.clone_from(&previous.plots);
        self.active.clone_from(&previous.active);
        self.item.clone_from(&previous.item);
    }

    pub fn image_ids(&self) -> Vec<gpui::ImageId> {
        let mut ids = Vec::new();
        for widget in &self.widgets {
            widget.visit_svgs(&mut |image| ids.push(image.texture.id));
        }
        ids
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        same_layout(&self.widgets, &other.widgets)
            && (self.readouts == other.readouts
                || !self.widgets.iter().any(Widget::has_nested_ports))
    }

    pub fn role(&self, input: &str) -> Option<gemma::Role> {
        self.widgets.iter().find_map(|widget| widget.role(input))
    }

    pub fn shows_sample_of(&self, key: &str) -> bool {
        self.widgets
            .iter()
            .any(|widget| widget.shows_sample_of(key))
    }

    pub fn channel_locked(&self, key: &str, index: usize) -> bool {
        self.driven.contains_key(key)
            || self.masked.get(key).and_then(|v| v.get(index)) == Some(&true)
    }

    pub fn color_input<'a>(&'a self, key: &str, config: &'a Values) -> &'a Value {
        [&self.input, &self.output]
            .into_iter()
            .filter_map(|side| side.get(key))
            .find(|value| value.is_array())
            .unwrap_or_else(|| self.effective(key, config))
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
        }
    }
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct Validation {
    pub suffix: String,
    pub hint: String,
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
    pub row_gap: Option<u16>,
    pub column_gap: Option<u16>,
    pub align: Option<Align>,
    pub justify: Option<Justify>,
}

fn place<'de, D: Deserializer<'de>>(source: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Index {
        Flat(usize),
        Nested(Vec<usize>),
    }
    let path = match Index::deserialize(source)? {
        Index::Flat(index) => vec![index],
        Index::Nested(path) => path,
    };
    Ok(path.iter().map(|index| format!("/{index}")).collect())
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Widget {
    Surface(Surface),
    Number(Control),
    Item {
        formatted: Option<String>,
        #[serde(default)]
        compact: bool,
        #[serde(default)]
        nullable: bool,
        binding: String,
        #[serde(deserialize_with = "place")]
        index: String,
        #[serde(default)]
        label: String,
    },
    Length(Control),
    LabelValue {
        formatted: Option<String>,
        label: String,
        value: String,
    },
    Readout {
        formatted: Option<String>,
        #[serde(default)]
        unit: String,
        #[serde(default)]
        compact: bool,
        source: Source,
        #[serde(default)]
        label: String,
    },
    Integer(Control),
    Slider(Control),
    VectorEditor {
        #[serde(flatten)]
        control: Control,
        #[serde(default)]
        channels: Vec<PortPair>,
    },
    Weight {
        formatted: Option<String>,
        binding: String,
        name: String,
        label: String,
        wired: bool,
    },
    Weights {
        #[serde(default)]
        labels: Vec<String>,
        binding: String,
        inputs: Vec<String>,
    },
    ColorEditor {
        #[serde(flatten)]
        control: Control,
        alpha: Option<AlphaBindings>,
    },
    TextEditor {
        binding: String,
        label: Option<String>,
        #[serde(default)]
        language: Language,
        validation: Option<Arc<Validation>>,
        #[serde(default)]
        page: Page,
    },
    AngleEditor(Control),
    Color {
        source: Source,
        #[serde(default, rename = "hideHex")]
        hide_hex: bool,
        face: Option<Arc<Drawing>>,
    },
    Vector {
        #[serde(default)]
        numbers: Vec<String>,
        source: Source,
        #[serde(default)]
        compact: bool,
        #[serde(default)]
        large: bool,
        label: Option<String>,
    },
    Svg(SvgImage),
    Text {
        text: String,
        #[serde(default)]
        legend: bool,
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
    Grid {
        children: Vec<Widget>,
        columns: std::num::NonZeroUsize,
        #[serde(flatten)]
        packing: Packing,
    },
    Channel {
        formatted: Option<String>,
        key: String,
        index: usize,
        label: String,
        rgb: bool,
        editable: bool,
        #[serde(default)]
        compact: bool,
        step: Option<f64>,
    },
    Details {
        #[serde(default)]
        components: bool,
        children: Vec<Widget>,
        id: Option<String>,
        label: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(try_from = "String")]
pub enum ButtonColor {
    Primary,
    Secondary,
    Custom(u32),
}

impl TryFrom<String> for ButtonColor {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "primary" => Ok(Self::Primary),
            "secondary" => Ok(Self::Secondary),
            _ => value
                .strip_prefix('#')
                .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .map(Self::Custom)
                .ok_or("expected button color primary, secondary or #RRGGBB"),
        }
    }
}

#[derive(Clone, Default, Deserialize, PartialEq)]
pub struct PortPair {
    pub input: Option<String>,
    pub output: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct AlphaBindings {
    pub enabled: String,
    pub opacity: String,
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
    pub color: Option<ButtonColor>,
    pub label: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    #[serde(default)]
    pub unit: String,
    pub profile: Option<String>,
    pub formatted: Option<String>,
    #[serde(rename = "editText")]
    pub edit_text: Option<String>,
    #[serde(default)]
    pub numbers: Vec<String>,
    #[serde(default)]
    pub resizable: bool,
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
    Config(String),
    Input(String),
    Output(String),
}

impl Source {
    pub fn id(&self) -> String {
        match self {
            Self::Config(key) => format!("config:{key}"),
            Self::Input(key) => format!("input:{key}"),
            Self::Output(key) => format!("output:{key}"),
        }
    }

    pub fn read<'a>(&self, display: &'a Display, config: &'a Values) -> &'a Value {
        match self {
            Self::Config(key) => config.get(key),
            Self::Input(key) => display.input.get(key),
            Self::Output(key) => display.output.get(key),
        }
        .unwrap_or(&Value::Null)
    }
}

#[derive(Eq, Hash, PartialEq)]
struct SvgSpec {
    markup: String,
    width: u32,
    height: u32,
}

#[derive(Deserialize)]
struct ImageSpec {
    width: u32,
    height: u32,
    #[serde(default)]
    markup: String,
    pixels: Option<String>,
    #[serde(default)]
    columns: u32,
    #[serde(default)]
    rows: u32,
}

fn pixels(data: &str, columns: u32, rows: u32) -> Result<Arc<gpui::RenderImage>, String> {
    if !(1..=2048).contains(&columns) || !(1..=2048).contains(&rows) {
        return Err("image: expected 1 to 2048 pixels on a side".into());
    }
    let mut bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| format!("image: {e}"))?;
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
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
        thread_local! {
            static CACHE: RefCell<HashMap<SvgSpec, Weak<gpui::RenderImage>>> = RefCell::default();
        }
        let (width, height) = (spec.width, spec.height);
        if !(1..=1024).contains(&width) || !(1..=1024).contains(&height) {
            return Err("SVG dimensions must be between 1 and 1024".into());
        }
        if let Some(data) = &spec.pixels {
            let texture = pixels(data, spec.columns, spec.rows)?;
            return Ok(Self {
                width,
                height,
                texture,
            });
        }
        let spec = SvgSpec {
            markup: spec.markup,
            width,
            height,
        };
        CACHE.with_borrow_mut(|cache| {
            let texture = if let Some(image) = cache.get(&spec).and_then(Weak::upgrade) {
                image
            } else {
                cache.retain(|_, image| image.strong_count() != 0);
                let image = crate::icons::render(&spec.markup, 0xf1f4fa, width * 2, height * 2)
                    .map_err(|e| format!("svg: {e}"))?;
                cache.insert(spec, Arc::downgrade(&image));
                image
            };
            Ok(Self {
                width,
                height,
                texture,
            })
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

    pub fn binding(&self) -> Option<&str> {
        use Widget::*;
        match self {
            Surface(s) => s.binding.as_deref(),
            Number(c)
            | Integer(c)
            | Slider(c)
            | VectorEditor { control: c, .. }
            | Length(c)
            | ColorEditor { control: c, .. }
            | AngleEditor(c) => Some(&c.binding),
            TextEditor { binding, .. } | Item { binding, .. } | Weights { binding, .. } => {
                Some(binding)
            }
            _ => None,
        }
    }

    pub fn visit_svgs(&self, visit: &mut impl FnMut(&SvgImage)) {
        match self {
            Self::Surface(surface) => surface.root.visit(&mut |node| {
                if let Some(image) = &node.image {
                    visit(image);
                }
            }),
            Self::Svg(image) => visit(image),
            Self::Ports { widget, .. } => widget.visit_svgs(visit),
            Self::Row { children, .. }
            | Self::Column { children, .. }
            | Self::Grid { children, .. }
            | Self::Details { children, .. } => {
                for child in children {
                    child.visit_svgs(visit);
                }
            }
            _ => {}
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
            Self::Row { children, .. }
            | Self::Column { children, .. }
            | Self::Grid { children, .. }
            | Self::Details { children, .. } => children.iter().find_map(|child| child.role(port)),
            _ => None,
        }
    }

    fn shows_sample_of(&self, key: &str) -> bool {
        match self {
            Self::ColorEditor { control, .. } => control.binding == key,
            Self::Ports { widget, .. } => widget.shows_sample_of(key),
            Self::Row { children, .. }
            | Self::Column { children, .. }
            | Self::Grid { children, .. }
            | Self::Details { children, .. } => {
                children.iter().any(|child| child.shows_sample_of(key))
            }
            _ => false,
        }
    }

    fn has_nested_ports(&self) -> bool {
        match self {
            Self::Surface(s) => s.root.has_anchors(),
            Self::Ports { widget, .. } => widget.has_nested_ports(),
            Self::Row { children, .. }
            | Self::Column { children, .. }
            | Self::Grid { children, .. }
            | Self::Details { children, .. } => children.iter().any(Self::has_nested_ports),
            _ => false,
        }
    }

    pub fn same_layout(&self, next: &Self) -> bool {
        use Widget::*;
        match (self, next) {
            (ColorEditor { control: a, .. }, ColorEditor { control: b, .. }) => {
                a.binding == b.binding
            }
            (Color { face: a, .. }, Color { face: b, .. }) => same_face_size(a, b),
            (Surface(a), Surface(b)) => {
                a.width == b.width
                    && a.height == b.height
                    && a.grow == b.grow
                    && a.key_bank() == b.key_bank()
                    && a.label == b.label
                    && ((!a.root.has_anchors() && !b.root.has_anchors())
                        || a.root.same_layout(&b.root))
            }
            (Svg(a), Svg(b)) => (a.width, a.height) == (b.width, b.height),
            (Integer(a), Integer(b))
            | (Number(a), Number(b))
            | (Slider(a), Slider(b))
            | (Length(a), Length(b))
            | (AngleEditor(a), AngleEditor(b)) => {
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
                    && (!matches!(self, Integer(_)) || (a.min, a.max) == (b.min, b.max))
            }
            (Text { legend: false, .. }, Text { legend: false, .. }) => true,
            (LabelValue { label: a, .. }, LabelValue { label: b, .. }) => a == b,
            (
                Readout {
                    compact: a,
                    label: l,
                    ..
                },
                Readout {
                    compact: b,
                    label: r,
                    ..
                },
            ) => a == b && l == r,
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
            (
                Grid {
                    children: a,
                    packing: x,
                    columns: ca,
                },
                Grid {
                    children: b,
                    packing: y,
                    columns: cb,
                },
            ) => ca == cb && x == y && same_layout(a, b),
            (
                Details {
                    children: a,
                    id: ai,
                    label: al,
                    components: ac,
                },
                Details {
                    children: b,
                    id: bi,
                    label: bl,
                    components: bc,
                },
            ) => ai == bi && al == bl && ac == bc && same_layout(a, b),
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
        let data =
            base64::engine::general_purpose::STANDARD.encode([255, 0, 0, 255, 0, 255, 0, 128]);
        let picture = |columns, rows| {
            serde_json::from_value::<SvgImage>(serde_json::json!({
                "width": 20, "height": 10, "columns": columns, "rows": rows, "pixels": data,
            }))
        };
        let image = picture(2, 1).unwrap();
        assert_eq!((image.width, image.height), (20, 10));
        assert_eq!(
            image.texture.as_bytes(0).unwrap(),
            [0, 0, 255, 255, 0, 255, 0, 128]
        );
        assert!(picture(2, 2).is_err() && picture(1, 1).is_err() && picture(0, 1).is_err());
    }
}
