use super::{
    display::{Source, SvgImage},
    parts::{Part, Shared},
};
use gemma::devices::Wish;
use gpui::{AbsoluteLength, DefiniteLength, Hsla, Length, StyleRefinement, Styled};
use serde::{Deserialize, Deserializer, de::Error as _};
use serde_json::Value;
use std::{path::Path, sync::Arc};
use svgtypes::{SimplePathSegment, SimplifyingPathParser};

#[derive(Clone, Deserialize, PartialEq)]
pub struct Surface {
    #[serde(deserialize_with = "dimension")]
    pub width: f32,
    #[serde(deserialize_with = "dimension")]
    pub height: f32,
    #[serde(default)]
    pub grow: bool,
    #[serde(default)]
    pub unused: bool,
    pub binding: Option<String>,
    pub keys: Option<KeyBank>,
    pub label: Option<String>,
    pub root: Arc<Primitive>,
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct KeyBank {
    pub labels: Vec<String>,
    pub inset: u16,
    pub gap: u16,
}

impl Surface {
    pub fn key_bank(&self) -> Option<&KeyBank> {
        self.keys.as_ref().filter(|keys| {
            self.grow
                && !keys.labels.is_empty()
                && keys.labels.len() == self.root.children.len()
                && f32::from(keys.inset) * 2. < self.height
                && self.root.press.is_none()
                && self.root.right_press.is_none()
                && self.root.drag.is_none()
                && self.root.edit.is_none()
                && !self.root.has_anchors()
        })
    }
}

fn dimension<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let n = f32::deserialize(d)?;
    if n > 0. && n <= 16384. {
        Ok(n)
    } else {
        Err(D::Error::custom("invalid surface dimension"))
    }
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Primitive {
    pub id: Option<String>,
    #[serde(default)]
    pub style: Style,
    pub hover: Option<Style>,
    pub active: Option<Style>,
    pub armed: Option<Style>,
    pub sent: Option<Sent>,
    pub text: Option<String>,
    pub source: Option<Source>,
    #[serde(default, deserialize_with = "image")]
    pub image: Option<Arc<SvgImage>>,
    pub canvas: Option<Arc<Drawing>>,
    pub press: Option<Press>,
    #[serde(rename = "rightPress")]
    pub right_press: Option<Press>,
    pub drag: Option<Drag>,
    pub edit: Option<Edit>,
    #[serde(default)]
    pub anchors: Vec<Anchor>,
    #[serde(default)]
    pub children: Vec<Primitive>,
}

#[derive(Deserialize, PartialEq)]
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
    pub fn visit(&self, f: &mut impl FnMut(&Self)) {
        f(self);
        for child in &self.children {
            child.visit(f);
        }
    }

    pub fn empty(&self) -> bool {
        self.canvas.is_none()
            && self.image.is_none()
            && self.text.is_none()
            && self.children.is_empty()
    }

    pub fn has_anchors(&self) -> bool {
        !self.anchors.is_empty() || self.children.iter().any(Self::has_anchors)
    }

    pub fn interactive(&self) -> bool {
        self.press.is_some()
            || self.right_press.is_some()
            || self.drag.is_some()
            || self.edit.is_some()
            || self.children.iter().any(Self::interactive)
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        self.anchors.len() == other.anchors.len()
            && (self.anchors.iter())
                .zip(&other.anchors)
                .all(|(a, b)| a.same_place(b))
            && self.style.same_layout(&other.style)
            && self.text == other.text
            && self.source == other.source
            && self.children.len() == other.children.len()
            && self
                .children
                .iter()
                .zip(&other.children)
                .all(|(a, b)| a.same_layout(b))
    }
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct Anchor {
    pub input: Option<String>,
    pub output: Option<String>,
    pub at: Option<f32>,
    pub role: Option<gemma::Role>,
}

impl Anchor {
    fn same_place(&self, other: &Self) -> bool {
        self.input == other.input && self.output == other.output && self.at == other.at
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Outlet {
    #[default]
    Sound,
    Microphone,
    Camera,
    Midi,
    Serial,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Press {
    Set {
        binding: String,
        value: Value,
    },
    Hold {
        binding: String,
    },
    Flip {
        binding: String,
    },
    File {
        binding: String,
        #[serde(default)]
        filters: Vec<(String, Vec<String>)>,
    },
    Folder {
        binding: String,
    },
    Remove {
        input: String,
    },
    Learn {
        binding: String,
        wish: Wish,
    },
    Device {
        binding: String,
        #[serde(default)]
        of: Outlet,
    },
    Window {
        binding: String,
        monitor: String,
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
        panel: Surface,
    },
}

impl Press {
    pub fn binding(&self) -> Option<&str> {
        match self {
            Self::Set { binding, .. }
            | Self::Hold { binding }
            | Self::Flip { binding }
            | Self::Learn { binding, .. }
            | Self::Device { binding, .. }
            | Self::Window { binding, .. }
            | Self::Folder { binding }
            | Self::File { binding, .. } => Some(binding),
            Self::Action { .. } | Self::Open { .. } | Self::Remove { .. } => None,
        }
    }

    pub fn file(&self, config: &gemma::Values) -> Option<(&str, bool)> {
        let (Self::File { binding, .. } | Self::Folder { binding }) = self else {
            return None;
        };
        let path = config.get(binding)?.as_str()?;
        if path.contains("://") {
            return None;
        }
        Some((binding, self.wish_for(Path::new(path), false).is_some()))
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
    Flick {
        binding: String,
    },
    Action {
        name: String,
        #[serde(default)]
        data: Value,
    },
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub binding: String,
    #[serde(default)]
    pub path: String,
    pub text: String,
    pub rules: Option<Value>,
    pub below: Option<String>,
    pub action: Option<String>,
}

#[derive(Default, PartialEq)]
pub struct Style(pub Arc<StyleRefinement>);

impl<'de> Deserialize<'de> for Style {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Shared::deserialize(d).map(|Shared(style)| Self(style))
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
            let color = serde_json::from_value::<Hsla>(bg).map_err(D::Error::custom)?;
            style = style.bg(color);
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

#[derive(Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Drawing {
    #[serde(deserialize_with = "dimension")]
    pub width: f32,
    #[serde(deserialize_with = "dimension")]
    pub height: f32,
    #[serde(deserialize_with = "commands")]
    pub commands: Vec<Arc<Command>>,
}

#[derive(Deserialize, PartialEq)]
#[serde(untagged, deny_unknown_fields)]
pub enum Fill {
    Solid(Hsla),
    Linear { from: Hsla, to: Hsla, angle: f32 },
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    pub color: Hsla,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    pub blur: f32,
}

#[derive(Deserialize, PartialEq)]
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
        fill: Option<Hsla>,
        stroke: Option<Hsla>,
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
        align: Align,
    },
}

#[derive(Default, Deserialize, PartialEq)]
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

impl Part for Command {
    const EXPECTED: &'static str = "internally tagged enum Command";

    fn decode<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::deserialize(d)
    }
}

fn image<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Arc<SvgImage>>, D::Error> {
    Ok(Option::<Shared<SvgImage>>::deserialize(d)?.map(|Shared(image)| image))
}

fn commands<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Arc<Command>>, D::Error> {
    let commands: Vec<_> = Vec::<Shared<Command>>::deserialize(d)?
        .into_iter()
        .map(|Shared(command)| command)
        .collect();
    if commands.len() > 4096 {
        return Err(D::Error::custom("too many canvas commands"));
    }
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
    fn an_action_can_carry_data_to_its_handler() {
        let named = |drag| match drag {
            Drag::Action { name, data } => (name, data),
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
