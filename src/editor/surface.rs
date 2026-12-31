use super::layout::{Anchor, Holds, Port, Shows};
use super::widget::LongText;
use super::{
    display::SvgImage,
    parts::{Part, Shared},
};
use gemma::devices::Wish;
use gpui::{
    AbsoluteLength, Background, DefiniteLength, Hsla, Length, StyleRefinement, Styled,
    linear_color_stop, linear_gradient,
};
use serde::{
    Deserialize, Deserializer,
    de::{Error as _, SeqAccess, value::StringDeserializer},
};
use serde_json::Value;
use std::{path::Path, sync::Arc};
use svgtypes::{SimplePathSegment, SimplifyingPathParser};

#[derive(Clone, Deserialize, PartialEq)]
pub struct Surface {
    #[serde(default, deserialize_with = "dimension")]
    pub width: f32,
    #[serde(default, deserialize_with = "dimension")]
    pub height: f32,
    pub root: Root,
}

fn dimension<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let n = f32::deserialize(d)?;
    if n > 0. && n <= 16384. {
        Ok(n)
    } else {
        Err(D::Error::custom("invalid surface dimension"))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MountMode {
    Slot,
    Box,
    Grip,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Mount {
    pub field: String,
    pub child: Option<String>,
    pub mode: MountMode,
}

#[derive(Clone, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Primitive {
    pub mount: Option<Mount>,
    pub id: Option<String>,
    #[serde(default)]
    pub style: Style,
    pub hover: Option<Style>,
    pub active: Option<Style>,
    pub armed: Option<Style>,
    pub sent: Option<Sent>,
    pub text: Option<String>,
    #[serde(default, deserialize_with = "image")]
    pub image: Option<Arc<SvgImage>>,
    pub canvas: Option<Arc<Drawing>>,
    pub press: Option<Press>,
    #[serde(rename = "rightPress")]
    pub right_press: Option<Press>,
    pub scroll: Option<Press>,
    pub drag: Option<Drag>,
    pub turn: Option<f32>,
    pub edit: Option<Edit>,
    #[serde(default)]
    pub locked: bool,
    pub block: Option<Area>,
    #[serde(default)]
    pub anchors: Vec<Anchor>,
    pub port: Option<Port>,
    pub words: Option<LongText>,
    pub shows: Option<Shows>,
    pub holds: Option<Holds>,
    #[serde(default)]
    pub rides: bool,
    pub shut: Option<Style>,
    #[serde(default)]
    pub children: Vec<Root>,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sent {
    pub control: Option<String>,
    pub style: Style,
}

impl Sent {
    pub fn control<'a>(&'a self, node: &'a str) -> &'a str {
        self.control.as_deref().unwrap_or(node)
    }
}

impl Primitive {
    pub fn shape(&self) -> Option<&Area> {
        let presses = [&self.press, &self.right_press].into_iter().flatten();
        let pressed = presses.filter_map(|press| match press {
            Press::Hand { area, .. } => area.as_ref(),
            _ => None,
        });
        let dragged = self.drag.iter().filter_map(|drag| match drag {
            Drag::Hand { area, .. } => area.as_ref(),
            _ => None,
        });
        pressed
            .chain(dragged)
            .chain(&self.block)
            .find(|area| area.is_shape())
    }

    pub fn corner(&self) -> f32 {
        match self.style.corner_radii.top_left {
            Some(AbsoluteLength::Pixels(radius)) => radius.into(),
            _ => 0.,
        }
    }

    pub fn takes_left(&self) -> bool {
        self.locked || self.press.is_some() || self.drag.is_some() || self.edit.is_some()
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        let has_positions = |part: &Self| part.children.iter().any(|child| child.has_positions());
        self.mount == other.mount
            && self.anchors == other.anchors
            && self.port == other.port
            && self.shows == other.shows
            && self.holds == other.holds
            && self.rides == other.rides
            && self.opens() == other.opens()
            && self.words == other.words
            && self.style.same_layout(&other.style)
            && (self.style.fixed() && ![self, other].into_iter().any(has_positions)
                || self.text == other.text
                    && (self.text.is_none() || self.edit.is_some() == other.edit.is_some())
                    && self.children.len() == other.children.len()
                    && (self.children.iter())
                        .zip(&other.children)
                        .all(|(a, b)| a.same_layout(b)))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Outlet {
    Sound,
    Microphone,
    Camera,
    Midi,
    MidiInput,
    Serial,
    Pad,
    Screen,
    ScreenOutput,
    Window,
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct Device {
    pub of: Outlet,
    pub prefix: String,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Press {
    Set {
        binding: String,
        value: Value,
    },
    File {
        binding: String,
        #[serde(default)]
        filters: Vec<(String, Vec<String>)>,
    },
    Folder {
        binding: String,
    },
    Target {
        binding: String,
        endings: Vec<String>,
    },
    Learn {
        binding: String,
        wish: Wish,
    },
    Device {
        binding: String,
        choices: Vec<Device>,
    },
    Window {
        binding: String,
        monitor: String,
    },
    Channel {
        binding: String,
    },
    Action {
        name: String,
        #[serde(default)]
        data: Value,
        #[serde(default)]
        joins: f64,
    },
    Open {
        name: String,
    },
    Add {
        name: String,
    },
    Hand {
        name: String,
        #[serde(default)]
        sets: Vec<String>,
        area: Option<Area>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Area {
    #[serde(default)]
    at: [f32; 2],
    pub size: [f32; 2],
    #[serde(default, rename = "d", deserialize_with = "lines")]
    lines: Vec<Vec<[f32; 2]>>,
    #[serde(default)]
    reach: f32,
    #[serde(default)]
    filled: bool,
}

impl Area {
    pub fn is_shape(&self) -> bool {
        !self.lines.is_empty()
    }

    pub fn bounds(&self) -> [f32; 4] {
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for at in self.lines.iter().flatten() {
            for i in 0..2 {
                low[i] = low[i].min(at[i] - self.reach);
                high[i] = high[i].max(at[i] + self.reach);
            }
        }
        [low[0], low[1], high[0] - low[0], high[1] - low[1]]
    }

    pub fn at(&self) -> [f32; 2] {
        match self.bounds() {
            [x, y, ..] if self.is_shape() => [x, y],
            _ => self.at,
        }
    }

    pub fn distance(&self, x: f32, y: f32) -> f32 {
        let mut nearest = f32::INFINITY;
        let mut inside = false;
        for line in &self.lines {
            let ends = line.iter().zip(line.iter().cycle().skip(1));
            for (i, (&[ax, ay], &[bx, by])) in ends.enumerate() {
                if (ay > y) != (by > y) && x < ax + (bx - ax) * (y - ay) / (by - ay) {
                    inside = !inside;
                }
                if i + 1 == line.len() && i > 0 {
                    break;
                }
                let (across, down) = (bx - ax, by - ay);
                let long = across * across + down * down;
                let along = ((x - ax) * across + (y - ay) * down) / long.max(1e-6);
                let along = along.clamp(0., 1.);
                let off = (x - ax - along * across).hypot(y - ay - along * down);
                nearest = nearest.min(off);
            }
        }
        if self.filled && inside {
            0.
        } else {
            (nearest - self.reach).max(0.)
        }
    }
}

impl Press {
    pub fn binding(&self) -> Option<&str> {
        match self {
            Self::Set { binding, .. }
            | Self::Learn { binding, .. }
            | Self::Channel { binding }
            | Self::Device { binding, .. }
            | Self::Window { binding, .. }
            | Self::Folder { binding }
            | Self::Target { binding, .. }
            | Self::File { binding, .. } => Some(binding),
            Self::Action { .. } | Self::Open { .. } | Self::Add { .. } | Self::Hand { .. } => None,
        }
    }

    pub fn wish_for(&self, path: &Path, folder: bool) -> Option<usize> {
        match self {
            Self::Folder { .. } => folder.then_some(0),
            Self::File { .. } if folder => None,
            Self::File { filters, .. } if filters.is_empty() => Some(usize::MAX),
            Self::File { filters, .. } => {
                let ending = path.extension()?.to_str()?;
                let same = |e: &String| e.eq_ignore_ascii_case(ending);
                let places = filters
                    .iter()
                    .filter_map(|(_, list)| list.iter().position(same));
                places.min()
            }
            _ => None,
        }
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Drag {
    Slide {
        binding: String,
        #[serde(default)]
        path: String,
        rules: Value,
    },
    Scrub {
        binding: String,
        rules: Value,
    },
    Action {
        name: String,
        #[serde(default)]
        data: Value,
        #[serde(default)]
        follows: bool,
    },
    Hand {
        name: String,
        #[serde(default)]
        sets: Vec<String>,
        area: Option<Area>,
    },
}

impl Drag {
    pub fn moves(&self, control: &str) -> bool {
        let numbered = |name: &str| name.rsplit_once(' ').map(|(name, _)| name.to_owned());
        match self {
            Self::Slide { binding, .. } | Self::Scrub { binding, .. } => binding == control,
            Self::Action { name, .. } => name == control,
            Self::Hand { name, .. } => numbered(name) == numbered(control),
        }
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub binding: String,
    #[serde(default)]
    pub path: String,
    pub text: String,
    pub unit: Option<String>,
    pub rules: Option<Value>,
    pub below: Option<String>,
    pub next: Option<String>,
    pub previous: Option<String>,
    pub action: Option<String>,
}

pub type Style = Shared<StyleRefinement>;
pub type Root = Shared<Primitive>;

impl Root {
    fn refresh<'de, A: SeqAccess<'de>>(&mut self, values: &mut A) -> Result<(), A::Error> {
        let part = Arc::make_mut(&mut self.0);
        if part.holds.is_some() {
            for child in &mut part.children {
                child.refresh(values)?;
            }
            return Ok(());
        }
        let [field] = part.children.as_mut_slice() else {
            return Err(A::Error::custom("expected a single field"));
        };
        let value: String = values
            .next_element()?
            .ok_or_else(|| A::Error::custom("missing field value"))?;
        let field = Arc::make_mut(&mut field.0);
        if field.text.is_some() {
            field.text = Some(value);
        } else {
            let needle = field
                .canvas
                .as_mut()
                .and_then(|canvas| Arc::make_mut(canvas).commands.last_mut());
            let Some(Command::Path { d, .. }) = needle.map(|command| Arc::make_mut(&mut command.0))
            else {
                return Err(A::Error::custom("expected a meter needle"));
            };
            *d = path(StringDeserializer::new(value))?;
            if d.is_empty() {
                return Err(A::Error::custom("empty meter needle"));
            }
        }
        Ok(())
    }

    pub fn same_ink(&self, other: &Self) -> bool {
        let channel = |part: &Primitive| matches!(part.press, Some(Press::Channel { .. }));
        self.style == other.style
            && self.canvas == other.canvas
            && self.image == other.image
            && self.hover == other.hover
            && self.armed == other.armed
            && self.sent == other.sent
            && self.shut == other.shut
            && self.port == other.port
            && self.shows == other.shows
            && self.words == other.words
            && self.edit == other.edit
            && self.shape() == other.shape()
            && self.holds == other.holds
            && self.rides == other.rides
            && self.anchors == other.anchors
            && channel(self) == channel(other)
    }

    pub fn same_print(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.0, &other.0) {
            return true;
        }
        self.text == other.text
            && self.same_ink(other)
            && self.children.len() == other.children.len()
            && self
                .children
                .iter()
                .zip(&other.children)
                .all(|(a, b)| a.same_print(b))
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.same_layout(&other.0)
    }
}

impl Part for StyleRefinement {
    const EXPECTED: &'static str = "a map";

    fn decode<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut fields = serde_json::Map::deserialize(d)?;
        let bg = fields.remove("bg");
        let data = Value::Object(fields);
        if !valid_style_numbers(&data) {
            return Err(D::Error::custom("invalid GPUI style number or length"));
        }
        let mut unknown = None;
        let mut style: StyleRefinement = serde_ignored::deserialize(data, |path| {
            unknown.get_or_insert_with(|| path.to_string());
        })
        .map_err(D::Error::custom)?;
        if let Some(field) = unknown {
            return Err(D::Error::custom(format!(
                "unknown GPUI style field {field}"
            )));
        }
        if style.aspect_ratio.is_some_and(|n| n <= 0.)
            || style.flex_grow.is_some_and(|n| n < 0.)
            || style.flex_shrink.is_some_and(|n| n < 0.)
            || style.opacity.is_some_and(|n| !(0. ..=1.).contains(&n))
            || [style.grid_cols, style.grid_rows]
                .iter()
                .flatten()
                .any(|grid| !(1..=1024).contains(&grid.repeat))
            || style.text.line_clamp == Some(0)
            || style.text.font_size.is_some_and(|length| match length {
                AbsoluteLength::Pixels(n) => !(0. < f32::from(n) && f32::from(n) <= 1024.),
                AbsoluteLength::Rems(n) => !(0. < n.0 && n.0 <= 64.),
            })
        {
            return Err(D::Error::custom(
                "invalid GPUI layout, opacity, or text size",
            ));
        }
        if let Some(bg) = bg {
            let fill = Fill::deserialize(bg).map_err(D::Error::custom)?;
            style = style.bg(fill.ground());
        }
        Ok(style)
    }
}

fn valid_style_numbers(value: &Value) -> bool {
    let valid = |n: f64| n.abs() <= 1e6;
    match value {
        Value::Number(n) => n.as_f64().is_some_and(valid),
        Value::String(s) => ["px", "rem", "%"]
            .into_iter()
            .find_map(|suffix| s.strip_suffix(suffix))
            .and_then(|n| n.parse().ok())
            .is_none_or(valid),
        Value::Array(a) => a.iter().all(valid_style_numbers),
        Value::Object(o) => o.values().all(valid_style_numbers),
        _ => true,
    }
}

impl Style {
    fn same_layout(&self, other: &Self) -> bool {
        let (a, b) = (&self.0, &other.0);
        if Arc::ptr_eq(a, b) {
            return true;
        }
        a.display == b.display
            && a.position == b.position
            && a.inset == b.inset
            && a.size == b.size
            && a.min_size == b.min_size
            && a.max_size == b.max_size
            && a.margin == b.margin
            && a.padding == b.padding
            && a.border_widths == b.border_widths
            && a.aspect_ratio == b.aspect_ratio
            && a.gap == b.gap
            && a.overflow == b.overflow
            && a.align_items == b.align_items
            && a.align_self == b.align_self
            && a.align_content == b.align_content
            && a.justify_content == b.justify_content
            && a.flex_direction == b.flex_direction
            && a.flex_wrap == b.flex_wrap
            && a.flex_basis == b.flex_basis
            && a.flex_grow == b.flex_grow
            && a.flex_shrink == b.flex_shrink
            && a.grid_cols == b.grid_cols
            && a.grid_rows == b.grid_rows
            && a.grid_location == b.grid_location
            && a.scrollbar_width == b.scrollbar_width
            && a.text.font_family == b.text.font_family
            && a.text.font_size == b.text.font_size
            && a.text.font_features == b.text.font_features
            && a.text.font_fallbacks == b.text.font_fallbacks
            && a.text.line_height == b.text.line_height
            && a.text.font_weight == b.text.font_weight
            && a.text.font_style == b.text.font_style
            && a.text.white_space == b.text.white_space
            && a.text.text_overflow == b.text.text_overflow
            && a.text.text_align == b.text.text_align
            && a.text.line_clamp == b.text.line_clamp
    }

    pub(super) fn fixed(&self) -> bool {
        let Self(style) = self;
        let set = |side: Option<Length>| {
            matches!(
                side,
                Some(Length::Definite(DefiniteLength::Absolute(
                    AbsoluteLength::Pixels(_)
                )))
            )
        };
        set(style.size.width) && set(style.size.height)
    }

    pub fn project(&self, zoom: f32) -> StyleRefinement {
        let mut s = (*self.0).clone();
        if zoom == 1. {
            return s;
        }
        fn absolute(v: &mut AbsoluteLength, zoom: f32) {
            match v {
                AbsoluteLength::Pixels(px) => *px *= zoom,
                AbsoluteLength::Rems(rem) => rem.0 *= zoom,
            }
        }
        for field in [
            &mut s.size.width,
            &mut s.size.height,
            &mut s.min_size.width,
            &mut s.min_size.height,
            &mut s.max_size.width,
            &mut s.max_size.height,
            &mut s.flex_basis,
            &mut s.inset.top,
            &mut s.inset.right,
            &mut s.inset.bottom,
            &mut s.inset.left,
            &mut s.margin.top,
            &mut s.margin.right,
            &mut s.margin.bottom,
            &mut s.margin.left,
        ] {
            if let Some(Length::Definite(DefiniteLength::Absolute(n))) = field {
                absolute(n, zoom);
            }
        }
        for field in [
            &mut s.gap.width,
            &mut s.gap.height,
            &mut s.padding.top,
            &mut s.padding.right,
            &mut s.padding.bottom,
            &mut s.padding.left,
        ] {
            if let Some(DefiniteLength::Absolute(n)) = field {
                absolute(n, zoom);
            }
        }
        for n in [
            &mut s.border_widths.top,
            &mut s.border_widths.right,
            &mut s.border_widths.bottom,
            &mut s.border_widths.left,
            &mut s.corner_radii.top_left,
            &mut s.corner_radii.top_right,
            &mut s.corner_radii.bottom_left,
            &mut s.corner_radii.bottom_right,
            &mut s.scrollbar_width,
        ]
        .into_iter()
        .flatten()
        {
            absolute(n, zoom);
        }
        if let Some(n) = &mut s.text.font_size {
            absolute(n, zoom);
        }
        if let Some(DefiniteLength::Absolute(n)) = &mut s.text.line_height {
            absolute(n, zoom);
        }
        if let Some(line) = &mut s.text.underline {
            line.thickness *= zoom;
        }
        if let Some(line) = &mut s.text.strikethrough {
            line.thickness *= zoom;
        }
        for shadow in s.box_shadow.iter_mut().flatten() {
            shadow.offset *= zoom;
            shadow.blur_radius *= zoom;
            shadow.spread_radius *= zoom;
        }
        s
    }
}

#[derive(Clone, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Drawing {
    #[serde(deserialize_with = "dimension")]
    pub width: f32,
    #[serde(deserialize_with = "dimension")]
    pub height: f32,
    #[serde(deserialize_with = "commands")]
    pub commands: Vec<Shared<Command>>,
    pub open: Option<usize>,
    pub clip: Option<[f32; 5]>,
}

impl Drawing {
    pub fn texts(&self) -> impl Iterator<Item = String> + '_ {
        self.commands.iter().filter_map(|command| match &**command {
            Command::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(untagged, deny_unknown_fields)]
pub enum Fill {
    Solid(Hsla),
    Linear { from: Hsla, to: Hsla, angle: f32 },
}

impl Fill {
    pub fn ground(&self) -> Background {
        match *self {
            Self::Solid(color) => color.into(),
            Self::Linear { from, to, angle } => linear_gradient(
                angle,
                linear_color_stop(from, 0.),
                linear_color_stop(to, 1.),
            ),
        }
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    pub color: Hsla,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    pub blur: f32,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(
    tag = "op",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Command {
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        #[serde(default)]
        radius: f32,
        fill: Option<Fill>,
        shadow: Option<Shadow>,
        stroke: Option<Hsla>,
        #[serde(default = "one")]
        stroke_width: f32,
    },
    Path {
        #[serde(deserialize_with = "path")]
        d: Arc<[SimplePathSegment]>,
        fill: Option<Fill>,
        stroke: Option<Fill>,
        #[serde(default = "one")]
        stroke_width: f32,
        #[serde(default)]
        round: bool,
        #[serde(default)]
        nonzero: bool,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        color: Option<Hsla>,
        size: Option<f32>,
        max_width: Option<f32>,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        digits: bool,
        #[serde(default)]
        code: bool,
        #[serde(default)]
        align: Align,
    },
}

#[derive(Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Start,
    Middle,
    End,
}

fn one() -> f32 {
    1.
}

impl Part for Primitive {
    const EXPECTED: &'static str = "struct Primitive";

    fn sequence<'de, A: SeqAccess<'de>>(mut seq: A) -> Result<Arc<Self>, A::Error> {
        let mut base: Root = seq
            .next_element()?
            .ok_or_else(|| A::Error::custom("missing field layout"))?;
        super::parts::field_layout(&base);
        base.refresh(&mut seq)?;
        Ok(base.0)
    }

    fn decode<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::deserialize(d)
    }
}

impl Part for Command {
    const EXPECTED: &'static str = "internally tagged enum Command";

    fn decode<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::deserialize(d)
    }
}

fn image<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Arc<SvgImage>>, D::Error> {
    Ok(Option::<Shared<SvgImage>>::deserialize(d)?.map(|Shared(image)| image))
}

fn commands<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Shared<Command>>, D::Error> {
    let commands = Vec::<Shared<Command>>::deserialize(d)?;
    let point = |x: f32, y: f32| x.abs() <= 1e6 && y.abs() <= 1e6;
    let length = |n: f32| (0. ..=1e6).contains(&n);
    for command in &commands {
        let valid = match &**command {
            Command::Rect {
                x,
                y,
                width,
                height,
                radius,
                fill,
                shadow,
                stroke_width,
                ..
            } => {
                point(*x, *y)
                    && length(*width)
                    && length(*height)
                    && length(*radius)
                    && length(*stroke_width)
                    && !matches!(fill, Some(Fill::Linear { angle, .. }) if !angle.is_finite())
                    && shadow
                        .as_ref()
                        .is_none_or(|s| point(s.x, s.y) && length(s.blur))
            }
            Command::Path {
                d, stroke_width, ..
            } => !d.is_empty() && *stroke_width > 0. && length(*stroke_width),
            Command::Text {
                x,
                y,
                size,
                max_width,
                ..
            } => {
                point(*x, *y)
                    && size.is_none_or(|n| n > 0. && n <= 1024.)
                    && max_width.is_none_or(|n| n > 0. && length(n))
            }
        };
        if !valid {
            return Err(D::Error::custom(
                "invalid canvas dimensions or stroke width",
            ));
        }
    }
    Ok(commands)
}

fn lines<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<[f32; 2]>>, D::Error> {
    use SimplePathSegment::*;
    const PARTS: usize = 12;
    let mut lines: Vec<Vec<[f32; 2]>> = vec![];
    for part in &*path(d)? {
        let last = lines.last().and_then(|line| line.last().copied());
        let [ax, ay] = last.unwrap_or_default().map(f64::from);
        let mut bend = |at: &dyn Fn(f64) -> [f64; 2]| {
            let parts = (1..=PARTS).map(|i| at(i as f64 / PARTS as f64).map(|n| n as f32));
            lines
                .last_mut()
                .into_iter()
                .for_each(|line| line.extend(parts.clone()));
        };
        match *part {
            MoveTo { x, y } => lines.push(vec![[x as f32, y as f32]]),
            LineTo { x, y } => {
                lines
                    .last_mut()
                    .into_iter()
                    .for_each(|line| line.push([x as f32, y as f32]));
            }
            Quadratic { x1, y1, x, y } => bend(&|t| {
                let on =
                    |a: f64, b: f64, c: f64| (1. - t) * ((1. - t) * a + 2. * t * b) + t * t * c;
                [on(ax, x1, x), on(ay, y1, y)]
            }),
            CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => bend(&|t| {
                let s = 1. - t;
                let on = |a: f64, b: f64, c: f64, d: f64| {
                    s * s * (s * a + 3. * t * b) + t * t * (3. * s * c + t * d)
                };
                [on(ax, x1, x2, x), on(ay, y1, y2, y)]
            }),
            ClosePath => {
                let start = lines.last().map(|line| line[0]);
                lines
                    .last_mut()
                    .into_iter()
                    .for_each(|line| line.extend(start));
            }
        }
    }
    Ok(lines)
}

fn path<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<[SimplePathSegment]>, D::Error> {
    use SimplePathSegment::*;
    let data = String::deserialize(d)?;
    let mut segments = vec![];
    let valid = |x: f64, y: f64| x.abs() <= 1e6 && y.abs() <= 1e6;
    for part in SimplifyingPathParser::from(data.as_str()) {
        let part = part.map_err(D::Error::custom)?;
        let ok = match part {
            MoveTo { x, y } | LineTo { x, y } => valid(x, y),
            Quadratic { x1, y1, x, y } => valid(x1, y1) && valid(x, y),
            CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => valid(x1, y1) && valid(x2, y2) && valid(x, y),
            ClosePath => true,
        };
        if !ok || segments.len() >= 8192 {
            return Err(D::Error::custom("invalid or too long canvas path"));
        }
        segments.push(part);
    }
    Ok(segments.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{px, relative};
    use serde_json::json;

    #[test]
    fn gpui_styles_scale_lengths_once_and_keep_relative_constraints() {
        let style: Style = serde_json::from_value(json!({
            "display":"Flex", "size":{"width":"40%","height":"24px"},
            "min_size":{"height":"10px"}, "padding":{"left":"6px"}, "gap":{"width":"4px"},
            "border_widths":{"top":"1px"},"inset":{"right":"20%"},
            "text":{"font_size":"13px","line_height":"150%"}
        }))
        .unwrap();
        for scale in [0.25, 1., 1.25, 4.] {
            let s = style.project(scale);
            assert_eq!(s.size.width, Some(relative(0.4).into()));
            assert_eq!(s.inset.right, Some(relative(0.2).into()));
            assert_eq!(s.size.height, Some(px(24. * scale).into()));
            assert_eq!(s.min_size.height, Some(px(10. * scale).into()));
            assert_eq!(s.padding.left, Some(px(6. * scale).into()));
            assert_eq!(s.gap.width, Some(px(4. * scale).into()));
            assert_eq!(s.border_widths.top, Some(px(scale).into()));
            let text = s.text;
            assert_eq!(text.font_size, Some(px(13. * scale).into()));
            assert_eq!(text.line_height, Some(relative(1.5)));
        }
    }

    #[test]
    fn editable_text_measures_on_one_line() {
        let plain = Primitive {
            text: Some("A\nB".into()),
            ..Default::default()
        };
        let edited = Primitive {
            edit: Some(serde_json::from_value(json!({"binding":"at","text":"A\nB"})).unwrap()),
            ..plain.clone()
        };
        assert!(!plain.same_layout(&edited));
        assert!(!edited.same_layout(&plain));
    }

    #[test]
    fn an_action_can_carry_data_to_its_handler() {
        let named = |drag| match drag {
            Drag::Action { name, data, .. } => (name, data),
            _ => unreachable!(),
        };
        let parse = |value| named(serde_json::from_value(value).unwrap());
        let (name, data) = parse(json!({"type":"action","name":"move","data":{"scale":[2, 0.5]}}));
        assert_eq!((name.as_str(), data), ("move", json!({"scale":[2, 0.5]})));
        assert_eq!(parse(json!({"type":"action","name":"move"})).1, Value::Null);
        let press = json!({"type":"action","name":"reset","data":3});
        assert!(
            matches!(serde_json::from_value(press).unwrap(), Press::Action { data, .. } if data == 3)
        );
    }

    #[test]
    fn bad_styles_and_drawing_commands_fail_before_materialization() {
        for bad in [
            json!({"dipslay":"Flex"}),
            json!({"size":{"widht":"16px"}}),
            json!({"size":{"width":"NaNpx"}}),
            json!({"inset":{"left":"inf%"}}),
            json!({"opacity":-1}),
            json!({"text":{"font_size":"0px"}}),
            json!({"grid_cols":0}),
            json!({"bg":"#ggg"}),
            json!({"flex_grow":-1}),
        ] {
            assert!(
                serde_json::from_value::<Style>(bad.clone()).is_err(),
                "accepted {bad}"
            );
        }
        for cmd in [
            json!({"op":"path","d":"M0 0L23","stroke":"#fff"}),
            json!({"op":"path","d":"M0 0L2 5","strokeWidth":-3}),
            json!({"op":"path","d":"M0 0L2000000 5"}),
            json!({"op":"text","x":1,"y":4,"size":-3,"text":"invalid"}),
            json!({"op":"text","x":1,"y":4,"maxWidth":0,"text":"invalid"}),
            json!({"op":"rect","x":-1,"y":0,"width":1e100,"height":2}),
            json!({"op":"rect","x":0,"y":0,"width":1,"height":2,
                "shadow":{"color":"#000000","blur":-1}}),
            json!({"op":"rect","x":0,"y":0,"width":1,"height":2,
                "fill":{"angle":90,"from":"#ff0000","to":"invalid"}}),
        ] {
            let scene = json!({"width":112,"height":72,"commands":[cmd]});
            assert!(
                serde_json::from_value::<Drawing>(scene).is_err(),
                "accepted {cmd}"
            );
        }
    }
}
