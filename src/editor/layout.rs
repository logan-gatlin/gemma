use super::controls::Target;
use super::display::{Align, Control, Justify, Language, Packing, PortPair, Widget, single_line};
use super::surface::{Anchor, Primitive};
use super::*;
use std::sync::Arc;

mod labels;
mod legends;
#[cfg(test)]
pub(super) mod relationships;
pub(super) use labels::LINE as CAPTION_LINE;
pub(super) use labels::ellipsize;
mod sockets;
mod terminals;
mod tracks;
use legends::legends;
pub(super) use legends::{Legend, Print, SIGN_GAP, Spare};
use sockets::{Sockets, Span};
pub(super) use tracks::KeyRows;
use tracks::{Flow, KeyFit, Role, Tracks};

use gemma::ui_metrics::SECTION_GAP;
pub(super) use gemma::ui_metrics::{CONTROL_HEIGHT, FIELD, GAP, TIGHT_GAP};
pub(super) const LEGEND_SIZE: f32 = 13.;
pub(super) const DRAWER_SIZE: f32 = 12.;
pub(super) const DRAWER_ICON: f32 = 8.;
pub(super) const DRAWER_PAD: f32 = 8.;
pub(super) const DRAWER_GAP: f32 = 5.;
const DRAWER_TRIM: f32 = 2. * (DRAWER_PAD + 1.) + DRAWER_ICON + 3. * DRAWER_GAP;
pub(super) const SEAM: f32 = GAP * 0.5;
const TRAY_MARGIN: f32 = 10.5;
pub(super) const COMPACT_LABEL: f32 = 22.;
const COMPACT_WIDTH: f32 = 102.;
pub(super) const STEP_WIDTH: f32 = 26.;
pub(super) const COMPACT_STEP: f32 = 24.;
pub(super) const KEY_INSET: f32 = 2.;
pub(super) const KEY_GAP: f32 = 2.;
pub(super) const VALUE_PAD: f32 = 5.;
pub(super) const UNIT_GAP: f32 = 3.;
pub(super) const UNIT_SIZE: f32 = 11.;
const ENCODER_DIGITS: f32 = 22.;
const ENCODER_SMALL: f32 = 15.;
const REGISTER_TRIM: f32 = 2. * (VALUE_PAD + 1.);
pub(super) const SWATCH: f32 = 44.;
pub(super) const TRACK: f32 = 18.;
pub(super) const PREVIEW_ROWS: usize = 5;
pub(super) const PREVIEW_LINE_HEIGHT: f32 = 19.;
pub(super) const PREVIEW_PADDING: f32 = 8.;
pub(super) const PREVIEW_FOOTER: f32 = 18.;
pub(super) const SHEET_STACK: f32 = 7.;
const CHART: f32 = 82.;
const MIN_BODY: f32 = 116.;

#[derive(Clone, Copy)]
pub(super) enum Type {
    Title,
    Legend,
    Drawer,
    Key,
    Digits,
    Encoder(f32),
    Unit,
    Port(f32, f32),
}

pub(super) struct Typography {
    system: std::rc::Rc<gpui::WindowTextSystem>,
    style: gpui::TextStyle,
}

impl Typography {
    pub fn new(window: &Window, family: gpui::SharedString) -> Self {
        let mut style = window.text_style();
        style.font_family = family;
        Self {
            system: window.text_system().clone(),
            style,
        }
    }

    pub fn width(&self, text: &str, role: Type) -> Pixels {
        use gpui::FontWeight;
        let mut font = self.style.font();
        let size = match role {
            Type::Title => {
                if cfg!(target_os = "linux") {
                    font.family = "Noto Sans".into();
                }
                font.weight = FontWeight::BOLD;
                16.
            }
            Type::Legend | Type::Drawer => {
                font.weight = FontWeight::SEMIBOLD;
                if matches!(role, Type::Drawer) {
                    DRAWER_SIZE
                } else {
                    LEGEND_SIZE
                }
            }
            Type::Port(size, weight) => {
                font.weight = FontWeight(weight);
                size
            }
            Type::Key => {
                font.weight = FontWeight::BOLD;
                13.
            }
            Type::Digits | Type::Encoder(_) | Type::Unit => {
                font.family = "monospace".into();
                font.weight = FontWeight::SEMIBOLD;
                match role {
                    Type::Unit => UNIT_SIZE,
                    Type::Encoder(size) => size,
                    _ => 13.,
                }
            }
        };
        self.line(text, size, font)
    }

    pub fn line(&self, text: &str, size: f32, font: gpui::Font) -> Pixels {
        if text.is_empty() {
            return px(0.);
        }
        let text = single_line(text);
        let mut run = self.style.to_run(text.len());
        run.font = font;
        self.system
            .layout_line(
                gpui::SharedString::from(text.into_owned()),
                px(size),
                &[run],
                None,
            )
            .width
            .ceil()
    }

    pub fn encoder_size(&self, text: &str, unit: &str, room: Pixels) -> f32 {
        let width = |s: &str, role| self.width(s, role);
        if register_width(&width, Type::Encoder(ENCODER_DIGITS), text, unit) <= room {
            ENCODER_DIGITS
        } else {
            ENCODER_SMALL
        }
    }
}

fn register_width(
    width: &dyn Fn(&str, Type) -> Pixels,
    digits: Type,
    text: &str,
    unit: &str,
) -> Pixels {
    let mut room = px(REGISTER_TRIM) + width(text, digits);
    if !unit.is_empty() {
        room += px(UNIT_GAP) + width(unit, Type::Unit);
    }
    room
}

#[derive(Clone, Copy)]
pub(super) struct Openings<'a> {
    pub expanded: &'a HashSet<Target>,
    pub ajar: Option<(&'a Target, f32)>,
}

impl<'a> From<&'a HashSet<Target>> for Openings<'a> {
    fn from(expanded: &'a HashSet<Target>) -> Self {
        Self {
            expanded,
            ajar: None,
        }
    }
}

impl Openings<'_> {
    fn tray(&self, target: &Target) -> Option<Tray> {
        let (open, held) = match self.ajar {
            Some((key, open)) if key == target => (open, true),
            _ => (f32::from(self.expanded.contains(target)), false),
        };
        (held || open > 0.).then_some(Tray {
            open,
            held,
            height: px(0.),
        })
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Tray {
    pub open: f32,
    pub height: Pixels,
    held: bool,
}

impl Tray {
    pub fn lip(self) -> Pixels {
        self.height * self.open
    }
}

#[derive(Clone, Copy)]
pub(super) struct Seam {
    pub top: Pixels,
    pub lip: Pixels,
}

struct Measure<'a> {
    id: &'a str,
    spec: &'a gemma::Interface,
    openings: Openings<'a>,
    width: &'a dyn Fn(&str, Type) -> Pixels,
}

pub(super) fn details_target(node: &str, id: &Option<String>, label: &Option<String>) -> Target {
    Target::new(
        node,
        &format!(
            "details:{}",
            id.as_deref().or(label.as_deref()).unwrap_or_default()
        ),
    )
}

pub(super) struct CardLayout {
    pub bounds: Bounds<Pixels>,
    pub header: Bounds<Pixels>,
    pub short_title: Option<String>,
    pub ports: PortLayout,
    pub hidden: HashSet<(bool, usize)>,
    pub placed: HashSet<String>,
    pub widgets: Vec<WidgetLayout>,
    pub colors: Vec<(Control, Bounds<Pixels>)>,
    pub text_fields: Vec<TextField>,
    pub legends: Vec<Legend>,
    pub strips: [Pixels; 2],
    pub print: Print,
    pending: Vec<(Bounds<Pixels>, Arc<Primitive>)>,
    original: Option<PortLayout>,
}

pub(super) struct TextField {
    pub key: String,
    pub name: String,
    pub language: Language,
    pub validation: Option<Arc<super::display::Validation>>,
    pub bounds: Bounds<Pixels>,
}

pub(super) struct WidgetLayout {
    pub bounds: Bounds<Pixels>,
    pub children: Vec<Self>,
    pub label_width: Option<Pixels>,
    min_value: Pixels,
    pub center_caption: bool,
    pub clipped_label: bool,
    pub short_label: Option<String>,
    pub caption: Option<String>,
    pub key_rows: Option<Box<KeyRows>>,
    pub integer_keys: Option<std::ops::RangeInclusive<i64>>,
    axis: Option<Pixels>,
    role: Role,
    stretch: bool,
    tracks: Option<Box<Tracks>>,
    keys: Option<Box<KeyFit>>,
    pub folded: Vec<PortPair>,
    pub tray: Option<Tray>,
    sockets: Sockets,
}

fn mounts(widgets: &[Widget], socket: &str) -> bool {
    widgets.iter().any(|widget| match widget {
        Widget::Ports { input, widget, .. } => {
            input.as_deref() == Some(socket) || mounts(std::slice::from_ref(widget), socket)
        }
        Widget::Row { children, .. }
        | Widget::Grid { children, .. }
        | Widget::Column { children, .. }
        | Widget::Details { children, .. } => mounts(children, socket),
        _ => false,
    })
}

fn folded_rows(section: &Widget) -> Vec<PortPair> {
    fn collect(widget: &Widget, sides: &mut [Vec<String>; 2]) {
        match widget {
            Widget::Ports {
                input,
                output,
                widget,
                ..
            } => {
                sides[0].extend(input.iter().cloned());
                sides[1].extend(output.iter().cloned());
                collect(widget, sides);
            }
            Widget::Surface(s) => s.root.visit(&mut |element| {
                for anchor in &element.anchors {
                    sides[0].extend(anchor.input.iter().cloned());
                    sides[1].extend(anchor.output.iter().cloned());
                }
            }),
            Widget::Row { children, .. }
            | Widget::Grid { children, .. }
            | Widget::Column { children, .. }
            | Widget::Details { children, .. } => {
                for child in children {
                    collect(child, sides);
                }
            }
            Widget::Weights { inputs, .. } => sides[0].extend(inputs.iter().cloned()),
            Widget::VectorEditor { channels, .. } => {
                for ports in channels {
                    sides[0].extend(ports.input.iter().cloned());
                    sides[1].extend(ports.output.iter().cloned());
                }
            }
            _ => {}
        }
    }
    let mut sides = [Vec::new(), Vec::new()];
    collect(section, &mut sides);
    let [inputs, outputs] = sides;
    let n = inputs.len().max(outputs.len());
    let mut inputs = inputs.into_iter();
    let mut outputs = outputs.into_iter();
    (0..n)
        .map(|_| PortPair {
            input: inputs.next(),
            output: outputs.next(),
        })
        .collect()
}

fn stack_height(count: usize) -> f32 {
    count as f32 * CONTROL_HEIGHT + count.saturating_sub(1) as f32 * GAP
}

impl WidgetLayout {
    fn leaf(width: f32, height: f32, stretch: bool, role: Role) -> Self {
        Self {
            bounds: Bounds::new(Pos::default(), size(px(width), px(height))),
            stretch,
            role,
            axis: None,
            tracks: None,
            keys: None,
            key_rows: None,
            integer_keys: None,
            label_width: None,
            min_value: px(0.),
            center_caption: false,
            caption: None,
            clipped_label: false,
            short_label: None,
            children: vec![],
            folded: vec![],
            tray: None,
            sockets: Sockets::default(),
        }
    }
}

const MAX_INLINE: f32 = 76.;
const MAX_CAPTION: f32 = 318.;
const MIN_LABEL: f32 = 20.;

pub(super) fn component_name(index: usize) -> String {
    ["X", "Y", "Z", "W"]
        .get(index)
        .map_or_else(|| format!("[{index}]"), |s| s.to_string())
}

pub(super) fn field_label(widget: &Widget) -> Option<&str> {
    use Widget::*;
    let label: Option<&str> = match widget {
        Channel {
            rgb: true,
            editable: true,
            ..
        } => None,
        Item { label, .. }
        | Readout { label, .. }
        | LabelValue { label, .. }
        | Channel { label, .. }
        | Weight { label, .. } => Some(label),
        Surface(s) => s.label.as_deref(),
        AngleEditor(c) => Some(c.label.as_deref().unwrap_or("Angle")),
        Length(c) => Some(c.label.as_deref().unwrap_or("Length")),
        Integer(c) | Number(c) | Slider(c) if !c.standalone => {
            Some(c.label.as_deref().unwrap_or(&c.binding))
        }
        _ => None,
    };
    label.filter(|label| !label.is_empty())
}

impl Measure<'_> {
    fn number_width(&self, c: &Control) -> Pixels {
        let (buttons, digits) = if c.standalone {
            (0., Type::Encoder(ENCODER_SMALL))
        } else {
            let step = if c.compact { COMPACT_STEP } else { STEP_WIDTH };
            (2. * (KEY_INSET + step + KEY_GAP), Type::Digits)
        };
        let reading = |sample: &str, unit: &str| register_width(self.width, digits, sample, unit);
        let buttons = px(buttons);
        let unit = c.unit_space();
        let local = self
            .spec
            .config
            .get(&c.binding)
            .and_then(|v| v.pointer(&c.path)?.as_f64())
            .unwrap_or_default();
        match c.profile.as_deref() {
            Some("duration") => {
                let full =
                    reading("-000000000.00000000", "d").max(reading("-0000000000000000", "ms"));
                let editable = if local.abs() >= 86_400. {
                    full
                } else {
                    let local_reading = |n: &str, suffix| {
                        let unsigned = c.min.is_some_and(|min| min >= 0.) && local >= 0.;
                        reading(
                            if unsigned {
                                n.trim_start_matches('-')
                            } else {
                                n
                            },
                            suffix,
                        )
                    };
                    local_reading("-00.00000", "min")
                        .max(local_reading("-00.0000000", "h"))
                        .max(local_reading("-0.000e-000", "ms"))
                };
                full.max(editable + buttons)
            }
            Some("scientific") => reading("-0.0000e-000", unit) + buttons,
            profile if c.precise => {
                let full = reading("-0.0000012345678901234567", unit)
                    .max(reading("-1.7976931348623157e+308", unit));
                let editable =
                    if profile == Some("integer") && local.abs() <= 9_007_199_254_740_991. {
                        reading("-9007199254740991", unit)
                    } else {
                        full
                    };
                full.max(editable + buttons)
            }
            _ => reading("-0.000e-000", unit).max(reading("0000.0000", unit)) + buttons,
        }
    }

    fn integer_keys(&self, c: &Control, room: Pixels) -> Option<std::ops::RangeInclusive<i64>> {
        let (min, max) = (c.min?, c.max?);
        if !(max > min && max - min <= 3. && matches!(c.profile.as_deref(), None | Some("integer")))
        {
            return None;
        }
        let range = min as i64..=max as i64;
        let count = range.clone().count() as f32;
        let width = range
            .clone()
            .map(|n| (self.width)(&n.to_string(), Type::Key) + px(12.))
            .max()?
            .max(px(COMPACT_STEP));
        let required = width * count + px(KEY_INSET * 2. + KEY_GAP * (count - 1.));
        (required <= room).then_some(range)
    }

    fn field(&self, widget: &Widget) -> WidgetLayout {
        use Widget::*;
        let label = field_label(widget).unwrap_or_default();
        let compact = match widget {
            Integer(c) | Number(c) | Length(c) | Slider(c) => c.compact,
            Item { compact, .. } | Readout { compact, .. } | Channel { compact, .. } => *compact,
            _ => false,
        };
        let preferred = match widget {
            Item { .. } | Readout { .. } | Channel { .. } if compact && label.is_empty() => 80.,
            _ if compact => COMPACT_WIDTH,
            LabelValue { .. } | Channel { .. } | AngleEditor(_) => MIN_BODY,
            _ => FIELD,
        };
        let mut field = WidgetLayout::leaf(preferred, CONTROL_HEIGHT, true, Role::Field);
        let register = px(if compact {
            COMPACT_WIDTH
        } else {
            FIELD - MAX_INLINE - TIGHT_GAP
        });
        field.min_value = match widget {
            Number(c) | Integer(c) | Slider(c) => {
                let min = register.max(self.number_width(c));
                field.bounds.size.width = field.bounds.size.width.max(min);
                if matches!(widget, Integer(_)) {
                    field.integer_keys = self.integer_keys(c, min);
                }
                min
            }
            Length(_) => register,
            _ => px(76.),
        };
        self.label(&mut field, label, compact, MAX_INLINE);
        if matches!(widget, Slider(_)) {
            field.bounds.size.height += px(GAP + TRACK);
        }
        field.axis = Some(px(CONTROL_HEIGHT * 0.5));
        field
    }

    fn widget(&self, widget: &Widget) -> WidgetLayout {
        use Widget::*;
        let leaf = WidgetLayout::leaf;
        let display = |w, h| leaf(w, h, true, Role::Display);
        let mut item = match widget.content() {
            Ports { .. } => unreachable!("unwrapped port"),
            Row { children, packing } => self.group(children, Flow::Row, *packing),
            Column { children, packing } => self.group(children, Flow::Column, *packing),
            Grid {
                children,
                columns,
                packing,
            } => self.group(children, Flow::Grid(columns.get()), *packing),
            Surface(s) => {
                let role = if s.height <= CONTROL_HEIGHT {
                    Role::Field
                } else {
                    Role::Display
                };
                let mut item = leaf(s.width, s.height, s.grow, role);
                item.min_value = px(s.width.min(FIELD - MAX_INLINE - TIGHT_GAP));
                if let Some(keys) = s.key_bank() {
                    let fit = KeyFit::measure(keys, self);
                    item.bounds.size.width = item.bounds.size.width.max(fit.width());
                    item.min_value = fit.width();
                    item.keys = Some(Box::new(fit));
                    item.role = Role::Selector;
                }
                if let Some(label) = field_label(widget.content()) {
                    if !s.grow {
                        item.min_value = px(s.width);
                        item.stretch = true;
                    }
                    let limit = if s.grow {
                        MAX_INLINE
                    } else {
                        (FIELD - s.width - TIGHT_GAP).max(MAX_INLINE)
                    };
                    self.label(&mut item, label, false, limit);
                }
                item
            }
            Details {
                children,
                id: key,
                label,
                components,
            } => {
                let mut group = self.group(children, Flow::Column, Packing::default());
                let tray = self.openings.tray(&details_target(self.id, key, label));
                if tray.is_none() {
                    group.children.clear();
                    group.tracks = None;
                }
                let tray = tray.unwrap_or_default();
                if !components && tray.open < 1. {
                    group.folded = folded_rows(widget);
                }
                group.tray = Some(tray);
                let text = (self.width)(label.as_deref().unwrap_or("Details"), Type::Drawer);
                group.bounds.size.width = group
                    .bounds
                    .size
                    .width
                    .max((text + px(DRAWER_TRIM)).clamp(px(100.), px(MAX_CAPTION)));
                let parked = group.folded.len().max(1) as f32;
                group.bounds.size.height =
                    px((parked + (1. - parked) * tray.open) * CONTROL_HEIGHT);
                group.axis = Some(px(CONTROL_HEIGHT * 0.5));
                group.stretch = true;
                group.role = Role::Drawer;
                group
            }
            TextEditor {
                language,
                page: style,
                ..
            } if language.multiline_preview() => {
                let inset = PREVIEW_PADDING + 1.;
                let mut page = PREVIEW_ROWS as f32 * PREVIEW_LINE_HEIGHT + 2. * inset;
                if style.footer {
                    page += PREVIEW_FOOTER;
                }
                if style.sheet {
                    page += SHEET_STACK;
                }
                display(style.width.unwrap_or(FIELD), page)
            }
            TextEditor { .. } => display(FIELD, 56.),
            Channel {
                rgb: true,
                editable: true,
                ..
            } => leaf(view::COLOR_WIDTH, view::CHANNEL_HEIGHT, true, Role::Field),
            ColorEditor { .. } => {
                let mut editor = leaf(view::COLOR_WIDTH, view::COLOR_HEIGHT, false, Role::Display);
                editor.axis = Some(px(view::SAMPLE_Y));
                editor
            }
            Color { face, .. } => match face {
                Some(d) => leaf(d.width, d.height, false, Role::Display),
                None => display(126., SWATCH),
            },
            Svg(image) => leaf(
                image.width as f32,
                image.height as f32,
                false,
                Role::Display,
            ),
            Vector { compact: false, .. } => display(FIELD, CHART),
            Vector { large: true, .. } => display(84., 68.),
            Vector { .. } => display(FIELD, CONTROL_HEIGHT),
            Text { text, legend: true } => {
                let width = (self.width)(text, Type::Legend);
                leaf(
                    f32::from(width).clamp(12., MAX_CAPTION),
                    CONTROL_HEIGHT,
                    false,
                    Role::Legend,
                )
            }
            Text { .. } => display(MIN_BODY, CONTROL_HEIGHT),
            VectorEditor { control: c, .. } => {
                let count = self
                    .spec
                    .config
                    .get(&c.binding)
                    .and_then(|v| v.as_array())
                    .map_or(0, Vec::len);
                let height = stack_height(count + usize::from(c.resizable));
                let mut item = leaf(FIELD, height, true, Role::Field);
                let mut width = px(MIN_LABEL);
                if c.resizable {
                    item.axis = Some(px(CONTROL_HEIGHT * 0.5));
                    width = width.max((self.width)(
                        c.label.as_deref().unwrap_or("Length"),
                        Type::Legend,
                    ));
                }
                for i in 0..count {
                    width = width.max((self.width)(&component_name(i), Type::Legend));
                }
                item.min_value = px(FIELD - MAX_INLINE - TIGHT_GAP);
                item.label_width = Some(width.min(px(MAX_INLINE)));
                item
            }
            Number(c) | Integer(c) if c.standalone => match &c.face {
                Some(d) => leaf(d.width, d.height, false, Role::Display),
                None => leaf(
                    f32::from(self.number_width(c)).max(123.),
                    82.,
                    true,
                    Role::Field,
                ),
            },
            Weights { inputs, .. } => leaf(FIELD, inputs.len() as f32 * ROW, true, Role::Field),
            Integer(_)
            | Number(_)
            | Slider(_)
            | Length(_)
            | Item { .. }
            | Readout { .. }
            | Weight { .. }
            | LabelValue { .. }
            | Channel { .. }
            | AngleEditor(_) => self.field(widget.content()),
        };
        item.sockets = Sockets::collect(self.spec, widget, &item);
        item
    }

    fn group(&self, widgets: &[Widget], flow: Flow, packing: Packing) -> WidgetLayout {
        let children: Vec<_> = widgets.iter().map(|widget| self.widget(widget)).collect();
        let tracks = Tracks::measure(&children, flow, packing);
        let mut group = WidgetLayout::leaf(
            tracks.width().into(),
            0.,
            tracks.grows(),
            tracks.role(&children),
        );
        group.children = children;
        group.tracks = Some(Box::new(tracks));
        group
    }
}

impl CardLayout {
    pub fn with_housing(mut self, housing: gemma::Housing) -> Self {
        for ports in std::iter::once(&mut self.ports).chain(&mut self.original) {
            ports.inset = port_inset(housing);
        }
        self
    }

    pub fn seams(&self) -> impl Iterator<Item = Seam> {
        self.widgets.iter().filter_map(|item| {
            let top = item.bounds.top() - px(SEAM);
            let lip = top + item.tray?.lip();
            Some(Seam { top, lip })
        })
    }

    pub fn footprint(&self) -> Bounds<Pixels> {
        let mut bounds = self.bounds;
        if !self.ports.inputs.is_empty() {
            let reach = px((-cable::Port::LOCKED.span().0 - self.ports.inset).max(0.));
            bounds.origin.x -= reach;
            bounds.size.width += reach;
        }
        if !self.ports.outputs.is_empty() {
            bounds.size.width += px((cable::Port::OUTLET.span().1 - self.ports.inset).max(0.));
        }
        bounds
    }

    pub fn places(&self, port: &str) -> bool {
        let group = port.trim_end_matches(|c: char| c.is_ascii_digit());
        group != port && self.placed.contains(group)
    }

    pub fn reserve_row(&mut self, y: Pixels) {
        self.bounds.size.height += px(ROW);
        for ports in std::iter::once(&mut self.ports).chain(&mut self.original) {
            for slot in ports.inputs.iter_mut().chain(&mut ports.outputs).flatten() {
                if px(*slot) >= y {
                    *slot += ROW;
                }
            }
        }
        for (rect, _) in &mut self.pending {
            rect.origin.y += px(ROW);
        }
        for widget in &mut self.widgets {
            widget.bounds.origin.y += px(ROW);
        }
        for (_, rect) in &mut self.colors {
            rect.origin.y += px(ROW);
        }
        for field in &mut self.text_fields {
            field.bounds.origin.y += px(ROW);
        }
    }

    #[cfg(test)]
    pub fn new(
        id: &str,
        spec: &gemma::Interface,
        widgets: &[Widget],
        expanded: &HashSet<Target>,
    ) -> Self {
        Self::measured(
            id,
            spec,
            widgets,
            expanded,
            "",
            &Print::default(),
            &|_, _| px(0.),
        )
    }

    pub fn measured<'a>(
        id: &'a str,
        spec: &'a gemma::Interface,
        widgets: &[Widget],
        openings: impl Into<Openings<'a>>,
        title: &str,
        print: &Print,
        width: &'a dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let openings = openings.into();
        let measure = Measure {
            id,
            spec,
            openings,
            width,
        };
        let mut group = measure.group(widgets, Flow::Column, Packing::default());
        let placed: HashSet<String> = spec
            .variadic
            .iter()
            .filter(|(key, group)| group.items.is_some() || mounts(widgets, key))
            .map(|(key, _)| key.clone())
            .collect();
        let rows: usize = spec
            .variadic
            .iter()
            .filter(|(key, _)| !placed.contains(*key))
            .map(|(_, group)| group.members.len() + 1)
            .sum();
        let min_width = if rows == 0 { MIN_BODY } else { FIELD };
        let title_width = width(title, Type::Title).min(px(MAX_CAPTION));
        let (legends, strips) = legends(spec, None, print, None, width);
        let sides = strips[0] + strips[1];
        let body_width = group
            .bounds
            .size
            .width
            .max(px(min_width))
            .max(title_width - sides);
        group.stretch = true;
        group.assign(body_width, Align::Center);
        measure.align_columns(widgets, &mut group.children);
        group.place(&measure);
        let short_title = measure.shortened(title, body_width + sides, Type::Title);
        let width = body_width + sides + px(2. * INSET);
        let input_count = spec.inputs.len() + spec.variadic.len();
        let mut hidden = HashSet::new();
        for widget in widgets {
            if let Widget::Details {
                children,
                id: key,
                label,
                components: true,
            } = widget
                && openings.tray(&details_target(id, key, label)).is_none()
            {
                for child in children {
                    if let Widget::Ports { input, output, .. } = child {
                        if let Some(i) = input.as_ref().and_then(|k| spec.inputs.get_index_of(k)) {
                            hidden.insert((true, i));
                        }
                        if let Some(i) = output.as_ref().and_then(|k| spec.outputs.get_index_of(k))
                        {
                            hidden.insert((false, i));
                        }
                    }
                }
            }
        }
        let body_height = group.bounds.size.height + px(rows as f32 * ROW);
        let body_top = if rows == 0 { BODY_TOP } else { HEADER + 5. };
        let height = px(body_top + BODY_MARGIN) + body_height;
        let mut card = Self {
            bounds: Bounds::new(Pos::default(), size(width, height)),
            header: Bounds::new(Pos::default(), size(width, px(HEADER))),
            short_title,
            ports: PortLayout::new(width.into(), input_count, spec.outputs.len()),
            hidden,
            placed,
            widgets: vec![],
            colors: vec![],
            text_fields: vec![],
            legends,
            strips,
            print: *print,
            pending: vec![],
            original: None,
        };
        let mut top = px(body_top);
        for (i, (key, group)) in spec.variadic.iter().enumerate() {
            if card.placed.contains(key) {
                continue;
            }
            for index in group
                .members
                .iter()
                .map(|name| spec.inputs.get_index_of(name).unwrap())
                .chain([spec.inputs.len() + i])
            {
                card.ports.inputs[index] = Some(f32::from(top) + ROW * 0.5);
                top += px(ROW);
            }
        }
        for (widget, mut item) in widgets.iter().zip(group.children) {
            item.bounds.origin += point(px(INSET) + strips[0], top);
            card.arrange(widget, &item, Pos::default());
            card.widgets.push(item);
        }
        let socket_height = card.socket_height(rows);
        card.bounds.size.height = height.max(px(body_top + socket_height + BODY_MARGIN));
        if rows > 0 {
            let mut y = body_top + (rows as f32 + 0.5) * ROW;
            for slot in card.ports.inputs.iter_mut().filter(|slot| slot.is_none()) {
                *slot = Some(y);
                y += ROW;
            }
        }
        if !card.pending.is_empty() {
            card.original = Some(card.ports.clone());
        }
        card.finish_ports();
        card
    }

    fn socket_height(&self, variadic_rows: usize) -> f32 {
        let mut pending = [0usize; 2];
        for (_, root) in &self.pending {
            root.visit(&mut |element| {
                for anchor in &element.anchors {
                    pending[0] += usize::from(anchor.input.is_some());
                    pending[1] += usize::from(anchor.output.is_some());
                }
            });
        }
        let side = |input, slots: &[Option<f32>], rows: usize, pending: usize| {
            let mut count = 0usize;
            let mut loose = 0usize;
            for (i, slot) in slots.iter().enumerate() {
                if !self.hidden.contains(&(input, i)) {
                    count += 1;
                    loose += usize::from(slot.is_none());
                }
            }
            let fixed = count - rows;
            let gaps = loose.saturating_sub(pending).min(fixed.saturating_sub(1));
            let diameter = 2. * PORT_RADIUS;
            rows as f32 * ROW + fixed as f32 * diameter + gaps as f32 * (ROW - diameter)
        };
        side(true, &self.ports.inputs, variadic_rows, pending[0]).max(side(
            false,
            &self.ports.outputs,
            0,
            pending[1],
        ))
    }

    fn finish_ports(&mut self) {
        let width = self.bounds.size.width;
        let height = self.bounds.size.height;
        let mut finish = |ports: &mut PortLayout| {
            let needed = ports.finish(height.into());
            if self.original.is_none() {
                self.bounds.size.height = px(needed);
            }
        };
        if self.hidden.is_empty() {
            finish(&mut self.ports);
        } else {
            let mut visible = PortLayout::new(width.into(), 0, 0);
            for (input, slots, target) in [
                (true, &self.ports.inputs, &mut visible.inputs),
                (false, &self.ports.outputs, &mut visible.outputs),
            ] {
                target.extend(
                    slots.iter().enumerate().filter_map(|(i, slot)| {
                        (!self.hidden.contains(&(input, i))).then_some(*slot)
                    }),
                );
            }
            finish(&mut visible);
            for (input, slots, shown) in [
                (true, &mut self.ports.inputs, visible.inputs),
                (false, &mut self.ports.outputs, visible.outputs),
            ] {
                let mut rows = shown.into_iter();
                for (i, slot) in slots.iter_mut().enumerate() {
                    *slot = if self.hidden.contains(&(input, i)) {
                        Some(BODY_TOP)
                    } else {
                        rows.next().unwrap()
                    };
                }
            }
        }
    }

    pub fn needs_measurement(&self) -> bool {
        self.original.is_some()
    }

    pub fn resolve_nested(
        &mut self,
        spec: &gemma::Interface,
        mut measure: impl FnMut(&Primitive, gpui::Size<Pixels>) -> Vec<(Anchor, f32)>,
    ) -> bool {
        let Some(original) = self.original.take() else {
            return false;
        };
        self.ports = original;
        for (rect, root) in std::mem::take(&mut self.pending) {
            for (anchor, y) in measure(&root, rect.size) {
                let pos = f32::from(rect.top()) + y.clamp(0., f32::from(rect.size.height));
                Sockets::nested(spec, &anchor, &mut self.ports, pos);
            }
        }
        self.finish_ports();
        true
    }

    fn arrange(&mut self, widget: &Widget, item: &WidgetLayout, parent: Pos) {
        let origin = parent + item.bounds.origin;
        item.sockets.install(item, &mut self.ports, origin.y);
        match widget.content() {
            Widget::Surface(s) if s.root.has_anchors() => {
                self.pending
                    .push((item.surface_bounds(origin, s), s.root.clone()));
            }
            Widget::TextEditor {
                binding,
                label,
                language,
                validation,
                ..
            } => self.text_fields.push(TextField {
                key: binding.clone(),
                name: label.clone().unwrap_or_else(|| binding.clone()),
                language: *language,
                validation: validation.clone(),
                bounds: Bounds::new(origin, item.bounds.size),
            }),
            Widget::ColorEditor { control: c, .. } => self
                .colors
                .push((c.clone(), Bounds::new(origin, item.bounds.size))),
            Widget::Details {
                children,
                components,
                ..
            } => {
                let tray = item.tray.unwrap_or_default();
                let parked = tray.held.then(|| self.ports.clone());
                for (child, slot) in children.iter().zip(&item.children) {
                    self.arrange(child, slot, origin);
                }
                if let Some(parked) = parked {
                    self.cover(parked, tray, origin.y, *components);
                }
            }
            Widget::Row { children, .. }
            | Widget::Grid { children, .. }
            | Widget::Column { children, .. } => {
                for (child, slot) in children.iter().zip(&item.children) {
                    self.arrange(child, slot, origin);
                }
            }
            _ => {}
        }
    }

    fn cover(&mut self, parked: PortLayout, tray: Tray, top: Pixels, components: bool) {
        let lip = f32::from(tray.lip());
        let edge = f32::from(top) + lip - SEAM - PORT_RADIUS;
        for (input, slots, parked) in [
            (true, &mut self.ports.inputs, parked.inputs),
            (false, &mut self.ports.outputs, parked.outputs),
        ] {
            for (i, (slot, parked)) in slots.iter_mut().zip(parked).enumerate() {
                let Some(y) = slot.filter(|_| *slot != parked) else {
                    continue;
                };
                if components {
                    if y > edge {
                        self.hidden.insert((input, i));
                    }
                } else if let Some(parked) = parked {
                    let shut = parked - lip;
                    *slot = Some(shut + (y - shut) * tray.open);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn layout(widgets: Value, expanded: HashSet<Target>) -> CardLayout {
        let spec = gemma::Interface {
            outputs: [("out".to_string(), gemma::Shape::Number)].into(),
            ..Default::default()
        };
        let widgets: Vec<Widget> = serde_json::from_value(widgets).unwrap();
        CardLayout::new("node", &spec, &widgets, &expanded)
    }

    #[test]
    fn banks_share_window_edges_and_end_at_the_last_socket() {
        let names = [
            "level", "gate", "name", "stereo", "color", "envelope", "note", "phrase", "mode",
            "cue", "audio", "texture",
        ];
        let signals = names
            .iter()
            .map(|k| (k.to_string(), json!("number")))
            .collect::<serde_json::Map<_, _>>();
        for input in [true, false] {
            let mut spec: gemma::Interface = serde_json::from_value(json!({
                "config":{}, "inputs":signals, "outputs":signals,
            }))
            .unwrap();
            if input {
                spec.outputs.clear();
            } else {
                spec.inputs.clear();
            }
            let side = if input { "input" } else { "output" };
            let widgets: Vec<Widget> = names
                .iter()
                .map(|&key| {
                    serde_json::from_value(json!({
                        "type":"ports", (side):key, "widget":{
                            "type":"readout", "label":key, "source": {"kind":side, "key":key}
                        }
                    }))
                    .unwrap()
                })
                .collect();
            let card = CardLayout::measured(
                "bank",
                &spec,
                &widgets,
                &HashSet::new(),
                "",
                &Print::default(),
                &|s, _| px(s.len() as f32 * 6.),
            );
            let first = card.widgets[0].bounds;
            let last = card.widgets.last().unwrap().bounds;
            assert_eq!(
                first.top() - card.header.bottom(),
                card.bounds.bottom() - last.bottom()
            );
            assert_eq!(card.bounds.bottom() - last.bottom(), px(BODY_MARGIN));
            assert_eq!(first.left(), card.inner(true));
            assert_eq!(card.bounds.right() - first.right(), card.inner(false));
            let ports = if input { &spec.inputs } else { &spec.outputs };
            for (row, key) in card.widgets.iter().zip(names) {
                let socket = card.ports.offset(input, ports.get_index_of(key).unwrap());
                assert_eq!(row.bounds.center().y, socket.y);
                assert_eq!(row.bounds.left(), first.left());
                assert_eq!(row.bounds.right(), first.right());
                assert_eq!(row.label_width, Some(px(48.)));
            }
            assert!(!card.needs_measurement());
        }
    }

    #[test]
    fn one_loose_socket_does_not_break_a_dense_bank_of_mounted_sockets() {
        let inputs = (0..13)
            .map(|i| (format!("in{i}"), json!("number")))
            .collect::<serde_json::Map<_, _>>();
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config":{}, "inputs":inputs, "outputs":{"out":"number"},
        }))
        .unwrap();
        let widgets: Vec<Widget> = (0..12)
            .map(|i| {
                serde_json::from_value(json!({
            "type":"ports", "input":format!("in{i}"), "widget":{"type":"number","binding":"gain"}
        })).unwrap()
            })
            .collect();
        let card = CardLayout::new("n", &spec, &widgets, &HashSet::new());
        let y = |i| {
            card.ports
                .offset(true, spec.inputs.get_index_of(&format!("in{i}")).unwrap())
                .y
        };
        for (i, row) in card.widgets.iter().enumerate() {
            assert_eq!(y(i), row.bounds.center().y);
        }
        assert!(y(12) - y(11) >= px(2. * PORT_RADIUS));
        assert!(y(12) + px(PORT_RADIUS) <= card.bounds.bottom());
        assert_eq!(card.ports.offset(false, 0).y, card.bounds.center().y);
    }

    #[test]
    fn stacked_surface_anchors_do_not_add_spare_rows_before_window_measurement() {
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config":{}, "inputs":{"a":"number","b":"number","c":"number"}, "outputs":{}
        }))
        .unwrap();
        let widgets: Vec<Widget> = ["a", "b", "c"]
            .iter()
            .map(|key| {
                serde_json::from_value(json!({
                    "type":"surface", "width":160, "height":28,
                    "root":{"children":[{"anchors":[{"input":key}]}]}
                }))
                .unwrap()
            })
            .collect();
        let mut card = CardLayout::new("n", &spec, &widgets, &HashSet::new());
        let bounds = card.bounds;
        assert_eq!(
            bounds.bottom(),
            card.widgets[2].bounds.bottom() + px(BODY_MARGIN)
        );
        assert!(card.resolve_nested(&spec, |p, size| {
            vec![(
                p.children[0].anchors[0].clone(),
                f32::from(size.height) * 0.5,
            )]
        }));
        assert_eq!(card.bounds, bounds);
        for (i, row) in card.widgets.iter().enumerate() {
            assert_eq!(card.ports.offset(true, i).y, row.bounds.center().y);
        }
        let loose = CardLayout::new("n", &spec, &[], &HashSet::new());
        for i in 1..3 {
            assert_eq!(
                loose.ports.offset(true, i).y - loose.ports.offset(true, i - 1).y,
                px(ROW)
            );
        }
    }

    #[test]
    fn grid_columns_measure_their_own_legends_and_ignore_compact_captions() {
        let widgets: Vec<Widget> = serde_json::from_value(json!([{
            "type":"column", "children":[{"type":"grid","columns":2,"children":[
                {"type":"number","binding":"a","label":"Wide"},
                {"type":"integer","binding":"b","label":"i"},
                {"type":"ports","output":"out","widget":{
                    "type":"readout","label":"iiiiii","source":{"kind":"output","key":"out"}}},
                {"type":"length","binding":"items","label":"ii"},
                {"type":"number","binding":"c","compact":true,"label":"enormous caption"},
                {"type":"item","binding":"items","index":0,"label":"i"}
            ]}]
        }]))
        .unwrap();
        let spec =
            serde_json::from_value(json!({"config":{},"inputs":{},"outputs":{"out":"number"}}))
                .unwrap();
        let card = CardLayout::measured(
            "grid",
            &spec,
            &widgets,
            &HashSet::new(),
            "",
            &Print::default(),
            &|s, _| {
                px(if s == "Wide" {
                    28.
                } else {
                    s.len() as f32 * 3.
                })
            },
        );
        let rows = &card.widgets[0].children[0].children;
        for (row, width) in
            rows.iter()
                .zip([Some(28.), Some(20.), Some(28.), Some(20.), None, Some(20.)])
        {
            assert_eq!(row.label_width, width.map(px));
        }
    }

    #[test]
    fn a_long_legend_in_a_nested_stack_cannot_push_the_column_past_the_grid() {
        let field = |label: &str| json!({"type":"labelValue","label":label,"value":"8"});
        let widgets: Vec<Widget> = serde_json::from_value(json!([
            {"type":"grid","columns":2,"children":[
                field("Tap"),field("Ch"),field("Range"),field("In")
            ]},
            {"type":"column","children":[field("State"),field("Unexpectedly long field name")]}
        ]))
        .unwrap();
        let spec = serde_json::from_value(json!({"config":{},"inputs":{},"outputs":{}})).unwrap();
        let card = CardLayout::measured(
            "sheet",
            &spec,
            &widgets,
            &HashSet::new(),
            "",
            &Print::default(),
            &|s, _| px(s.len() as f32 * 7.),
        );
        let grid = &card.widgets[0];
        let stack = &card.widgets[1];
        let edge = |group: &WidgetLayout, i: usize| {
            let item = &group.children[i];
            group.bounds.left() + item.bounds.left() + item.label_width.unwrap()
        };
        assert_eq!(edge(grid, 0), edge(stack, 0));
        assert_eq!(edge(grid, 2), edge(stack, 0));
        assert!(stack.children[1].caption.is_some());
        assert_eq!(stack.children[1].label_width, None);
        assert_eq!(stack.children[1].bounds.size.width, grid.bounds.size.width);
        assert_eq!(edge(grid, 1), edge(grid, 3));
        assert!(edge(grid, 0) < grid.bounds.left() + grid.children[0].bounds.size.width * 0.5);
        assert!(grid.children[0].label_width > grid.children[1].label_width);
        assert!(!stack.children[1].clipped_label);
        assert!(!stack.children[0].clipped_label);
        assert!(grid.children.iter().all(|field| !field.clipped_label));
    }

    #[test]
    fn stacked_signal_traces_line_up_with_their_sockets() {
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config": {}, "inputs": {"x":"boolean"}, "outputs": {"y":"boolean"}
        }))
        .unwrap();
        let widgets: Vec<Widget> = serde_json::from_value(json!([{
            "type":"ports", "input":"x", "at":0.25, "widget":{
                "type":"ports", "output":"y", "at":0.75, "widget":{
                    "type":"svg", "width":212, "height":96,
                    "markup":"<svg viewBox='0 0 212 96'><path d='M0 24H96M116 72H212' stroke='white'/></svg>"
                }
            }
        }]))
        .unwrap();
        let card = CardLayout::new("node", &spec, &widgets, &HashSet::new());
        let top = card.widgets[0].bounds.top();
        assert_eq!(card.ports.offset(true, 0).y, top + px(24.));
        assert_eq!(card.ports.offset(false, 0).y, top + px(72.));
    }

    #[test]
    fn sparse_and_empty_groups_each_end_with_one_add_row_above_fixed_inputs() {
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config": {}, "outputs": {},
            "inputs": {"bias":"number", "term0":"number", "term8":"number"},
            "variadic": {
                "term":{"shape":"number", "members":["term0","term8"]},
                "other":{"shape":"number", "members":[]}
            }
        }))
        .unwrap();
        let card = CardLayout::new("node", &spec, &[], &HashSet::new());
        let mut y = 60.;
        assert_eq!(card.ports.inputs.len(), 5);
        for slot in [1, 2, 3, 4, 0] {
            assert_eq!(card.ports.offset(true, slot).y, px(y));
            y += ROW;
        }
    }

    #[test]
    fn controls_center_between_both_columns_even_without_sockets() {
        let widgets: Vec<Widget> = serde_json::from_value(json!([
            {"type":"surface","width":124,"height":124,"root":{}},
            {"type":"column","align":"center","children":[
                {"type":"surface","width":120,"height":120,"root":{}}
            ]}
        ]))
        .unwrap();
        for (inputs, outputs) in [(false, true), (true, false), (true, true), (false, false)] {
            let ports = |present| {
                if present {
                    json!({"value":"boolean"})
                } else {
                    json!({})
                }
            };
            let spec = serde_json::from_value(json!({
                "config": {}, "inputs": ports(inputs), "outputs": ports(outputs)
            }))
            .unwrap();
            let card = CardLayout::new("node", &spec, &widgets, &HashSet::new());
            let button = card.widgets[0].bounds;
            let column = &card.widgets[1];
            let lever = column.bounds.left() + column.children[0].bounds.center().x;
            assert_eq!(
                button.left() - card.inner(true),
                card.bounds.right() - card.inner(false) - button.right()
            );
            assert_eq!(lever, button.center().x);
            assert_eq!(button.size, size(px(124.), px(124.)));
        }
    }

    #[test]
    fn a_wide_sibling_centers_the_square_dial_and_the_port_tracks_its_center() {
        let card = layout(
            json!([
                {"type":"number", "binding":"speed"},
                {"type":"ports", "output":"out", "widget":{"type":"surface","width":116,"height":116,"root":{}}}
            ]),
            HashSet::new(),
        );
        let dial = card.widgets[1].bounds;
        assert_eq!(dial.size, size(px(116.), px(116.)));
        assert_eq!(
            dial.left() - card.inner(true),
            card.bounds.right() - card.inner(false) - dial.right()
        );
        assert_eq!(
            card.ports.offset(false, 0),
            point(card.bounds.right() - px(card.ports.inset), dial.center().y)
        );
        assert!(dial.top() > card.widgets[0].bounds.bottom());
    }

    #[test]
    fn rows_sum_preferred_widths_and_only_flexible_widgets_grow() {
        let row = json!({"type":"row", "children":[
            {"type":"surface","width":116,"height":116,"root":{}},
            {"type":"color", "source":{"kind":"config","key":"color"}},
            {"type":"text", "text":"0"}
        ]});
        let card = layout(json!([row]), HashSet::new());
        let natural = &card.widgets[0];
        assert_eq!(natural.bounds.size.width, px(116. + 126. + 116. + 2. * GAP));
        let wide = layout(
            json!([row, {"type":"row", "children":[
                {"type":"number", "binding":"x"}, {"type":"number", "binding":"y"}
            ]}]),
            HashSet::new(),
        );
        let grown = &wide.widgets[0];
        let extra = (grown.bounds.size.width - natural.bounds.size.width) * 0.5;
        assert!(extra > px(0.));
        assert_eq!(grown.children[0].bounds, natural.children[0].bounds);
        for i in 1..=2 {
            assert_eq!(
                grown.children[i].bounds.size.width,
                natural.children[i].bounds.size.width + extra
            );
            assert_eq!(
                grown.children[i].bounds.left(),
                grown.children[i - 1].bounds.right() + px(GAP)
            );
        }
        assert_eq!(grown.children[2].bounds.right(), grown.bounds.size.width);
    }

    #[test]
    fn grid_tracks_align_different_sized_cells_and_their_port_targets() {
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config": {}, "inputs": {"count":"number","flash":"boolean"}, "outputs": {}
        }))
        .unwrap();
        let widgets: Vec<Widget> = serde_json::from_value(json!([{
            "type":"grid", "columns":3, "gap":12, "rowGap":3, "columnGap":5, "align":"center",
            "children":[
                {"type":"ports","input":"count","widget":{"type":"surface","width":16,"height":12,"root":{}}},
                {"type":"surface","width":40,"height":28,"root":{}},
                {"type":"surface","width":71,"height":32,"root":{},"grow":true},
                {"type":"ports","input":"flash","widget":{"type":"surface","width":20,"height":20,"root":{}}},
                {"type":"surface","width":32,"height":24,"root":{}},
                {"type":"surface","width":60,"height":30,"root":{},"grow":true}
            ]
        },{"type":"surface","width":212,"height":80,"root":{}}])).unwrap();
        let card = CardLayout::new("node", &spec, &widgets, &HashSet::new());
        let grid = &card.widgets[0];
        let cell = |i: usize| grid.children[i].bounds;
        assert_eq!(grid.bounds.size, size(px(212.), px(32. + 3. + 30.)));
        assert_eq!(cell(1).left(), cell(4).left());
        assert_eq!(cell(1).left(), cell(3).right() + px(5.));
        assert_eq!(cell(2).left(), cell(5).left());
        assert_eq!(cell(2).left(), cell(1).right() + px(5.));
        assert_eq!(cell(0).size, size(px(16.), px(12.)));
        assert_eq!(cell(5).top(), cell(2).bottom() + px(3.));
        for i in 0..2 {
            let y = cell(i * 3).center().y;
            assert_eq!(cell(i * 3 + 1).center().y, y);
            assert_eq!(cell(i * 3 + 2).center().y, y);
            assert_eq!(cell(i * 3 + 2).right(), grid.bounds.size.width);
            assert_eq!(card.ports.offset(true, i).y, grid.bounds.top() + y);
        }
    }

    #[test]
    fn fixed_groups_can_pack_at_either_edge_or_distribute_the_free_space() {
        for (justify, start, end) in [
            ("start", 0., 61.),
            ("center", 75.5, 136.5),
            ("end", 151., 212.),
            ("between", 0., 212.),
        ] {
            let card = layout(
                json!([{
                "type":"row","gap":1,"justify":justify,"align":"end","children":[
                    {"type":"surface","width":36,"height":38,"root":{}},
                    {"type":"column","gap":0,"align":"end","children":[
                        {"type":"surface","width":24,"height":12,"root":{}},
                        {"type":"ports","output":"out","widget":{"type":"surface","width":10,"height":10,"root":{}}}
                    ]}
                ]
            },{"type":"number","binding":"x"}]),
                HashSet::new(),
            );
            let row = &card.widgets[0];
            let col = &row.children[1];
            assert_eq!(row.children[0].bounds.left(), px(start));
            assert_eq!(col.bounds.right(), px(end));
            assert_eq!(col.bounds.bottom(), row.children[0].bounds.bottom());
            assert_eq!(col.children[1].bounds.right(), col.bounds.size.width);
            assert_eq!(
                col.children[1].bounds.top(),
                col.children[0].bounds.bottom()
            );
            assert_eq!(card.ports.offset(false, 0).y, row.bounds.bottom() - px(5.));
        }
    }

    #[test]
    fn text_entry_follows_visible_fields_through_ports_rows_and_details() {
        let widgets = json!([
            {"type":"details","id":"advanced","children":[
                {"type":"row","children":[
                    {"type":"textEditor","binding":"note"},
                    {"type":"ports","output":"out","widget":{
                        "type":"textEditor","binding":"options","label":"Layout","language":"json"
                    }}
                ]}
            ]},
            {"type":"textEditor","binding":"title"}
        ]);
        let closed = layout(widgets.clone(), HashSet::new());
        assert_eq!(closed.text_fields.len(), 1);
        assert_eq!(closed.text_fields[0].key, "title");
        let open = layout(
            widgets,
            HashSet::from([Target::new("node", "details:advanced")]),
        );
        let fields = &open.text_fields;
        assert_eq!(
            fields.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(),
            ["note", "options", "title"]
        );
        assert_eq!(fields[1].name, "Layout");
        assert_eq!(fields[0].language, Language::Text);
        assert_eq!(fields[1].language, Language::Json);
        assert_eq!(fields[0].bounds.left(), open.widgets[0].bounds.left());
        assert!(fields[0].bounds.right() < fields[1].bounds.left());
        assert_eq!(fields[1].bounds.center().y, open.ports.offset(false, 0).y);
        assert!(fields[1].bounds.bottom() < fields[2].bounds.top());
    }

    #[test]
    fn folded_details_reserve_width_and_restore_field_positions_on_open() {
        let widgets = json!([{"type":"details", "id":"extra", "children":[
            {"type":"row", "children":[
                {"type":"number","binding":"n"},
                {"type":"ports","output":"out","widget":{"type":"colorEditor","binding":"c"}}
            ]}
        ]}]);
        let closed = layout(widgets.clone(), HashSet::new());
        let open = layout(
            widgets,
            HashSet::from([Target::new("node", "details:extra")]),
        );
        assert!(closed.colors.is_empty());
        assert_eq!(
            closed.ports.offset(false, 0).y,
            closed.widgets[0].bounds.center().y
        );
        assert_eq!(closed.header, open.header);
        assert_eq!(closed.bounds.size.width, open.bounds.size.width);
        assert!(closed.bounds.size.height < open.bounds.size.height);
        let swatch = open.colors[0].1;
        assert_eq!(swatch.right(), open.widgets[0].bounds.right());
        assert_eq!(swatch.top(), px(BODY_TOP + TRAY_MARGIN - SEAM));
        assert_eq!(
            swatch.top() + px(view::SAMPLE_Y),
            open.ports.offset(false, 0).y
        );
    }

    #[test]
    fn a_half_open_case_moves_what_is_below_and_covers_what_it_has_not_passed() {
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config": {}, "inputs": {"a":"number","b":"number","end":"number"}, "outputs": {}
        }))
        .unwrap();
        let row = |key| {
            json!({"type":"ports","input":key,
                "widget":{"type":"number","binding":key}})
        };
        let target = Target::new("n", "details:more");
        for components in [true, false] {
            let widgets: Vec<Widget> = serde_json::from_value(json!([
                {"type":"details","id":"more","components":components,"children":[row("a"), row("b")]},
                row("end")
            ]))
            .unwrap();
            let make = |expanded: &HashSet<Target>, ajar| {
                let openings = Openings {
                    expanded,
                    ajar: Option::map(ajar, |open| (&target, open)),
                };
                CardLayout::measured(
                    "n",
                    &spec,
                    &widgets,
                    openings,
                    "",
                    &Print::default(),
                    &|_, _| px(0.),
                )
            };
            let (none, all) = (HashSet::new(), HashSet::from([target.clone()]));
            let (shut, open) = (make(&none, None), make(&all, None));
            assert_eq!(make(&none, Some(0.)).bounds, shut.bounds);
            assert_eq!(make(&all, Some(1.)).bounds, open.bounds);
            let half = make(&none, Some(0.5));
            let y = |card: &CardLayout, i| card.ports.offset(true, i).y;
            let middle = |a: Pixels, b: Pixels| (a + b) * 0.5;
            assert_eq!(
                half.bounds.size.height,
                middle(shut.bounds.size.height, open.bounds.size.height)
            );
            assert_eq!(y(&half, 2), middle(y(&shut, 2), y(&open, 2)));
            let [seam] = half.seams().collect::<Vec<_>>()[..] else {
                panic!("one section, one seam")
            };
            let full = open.seams().next().unwrap();
            assert_eq!((seam.lip - seam.top) * 2., full.lip - full.top);
            if components {
                assert_eq!(shut.hidden.len(), 2);
                assert_eq!(half.hidden, HashSet::from([(true, 1)]));
                assert_eq!(y(&half, 0), y(&open, 0));
                assert!(open.hidden.is_empty());
            } else {
                assert!(half.hidden.is_empty());
                for i in 0..2 {
                    assert_eq!(y(&half, i), middle(y(&shut, i), y(&open, i)));
                }
            }
        }
    }

    #[test]
    fn nested_folds_park_their_own_sockets_and_leave_siblings_aligned() {
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config": {}, "inputs": {"a":"number", "b":"number", "end":"number"},
            "outputs": {"first":"number", "other":"number"}
        }))
        .unwrap();
        let widgets: Vec<Widget> = serde_json::from_value(json!([
            {"type":"details", "id":"outer", "children":[
                {"type":"column", "children":[
                    {"type":"ports","input":"a","output":"first","widget":{
                        "type":"surface","width":284,"height":80,"grow":true,"root":{}}},
                    {"type":"details","id":"inner","children":[
                        {"type":"ports","input":"b","output":"other","at":0.75,"widget":{
                            "type":"surface","width":140,"height":84,"grow":false,"root":{}}}
                    ]}
                ]}
            ]},
            {"type":"ports","input":"end","widget":{"type":"text","text":"End"}}
        ]))
        .unwrap();
        let make = |open: &[&str]| {
            let expanded = open
                .iter()
                .map(|s| Target::new("n", &format!("details:{s}")))
                .collect();
            CardLayout::new("n", &spec, &widgets, &expanded)
        };
        let closed = make(&[]);
        let partial = make(&["outer"]);
        let all = make(&["outer", "inner"]);
        let hidden_inner = make(&["inner"]);
        assert_eq!(closed.bounds, hidden_inner.bounds);
        assert_eq!(closed.bounds.size.width, all.bounds.size.width);
        assert!(closed.bounds.size.height < partial.bounds.size.height);
        assert!(partial.bounds.size.height < all.bounds.size.height);
        for card in [&closed, &hidden_inner, &partial, &all] {
            let y = |i| card.ports.offset(true, i).y;
            assert_eq!(y(0), card.ports.offset(false, 0).y);
            assert_eq!(y(1), card.ports.offset(false, 1).y);
            assert_eq!(y(2), card.widgets[1].bounds.center().y);
            assert!(y(1) - y(0) >= px(2. * PORT_RADIUS));
            assert!(y(2) - y(1) >= px(2. * PORT_RADIUS));
            assert!(card.hidden.is_empty());
        }
        assert_eq!(
            closed.ports.offset(true, 0).y,
            px(BODY_TOP + CONTROL_HEIGHT * 0.5)
        );
        assert!(closed.ports.offset(true, 1).y < closed.widgets[0].bounds.bottom());
        let inner_top = BODY_TOP + TRAY_MARGIN - SEAM + 80. + SECTION_GAP;
        assert_eq!(
            partial.ports.offset(true, 1).y,
            px(inner_top + CONTROL_HEIGHT * 0.5)
        );
        assert_eq!(
            all.ports.offset(true, 1).y,
            px(inner_top + TRAY_MARGIN - SEAM + 63.)
        );
    }

    #[test]
    fn a_long_fold_only_reserves_the_visible_socket_rows() {
        let inputs = (0..12)
            .map(|i| (format!("in{i}"), json!("number")))
            .collect::<serde_json::Map<_, _>>();
        let children = inputs
            .keys()
            .map(|input| {
                json!({"type":"ports","input":input,
            "widget":{"type":"surface","width":160,"height":60,"root":{}}})
            })
            .collect::<Vec<_>>();
        let spec =
            serde_json::from_value(json!({"config":{},"inputs":inputs,"outputs":{}})).unwrap();
        let widgets: Vec<Widget> =
            serde_json::from_value(json!([{"type":"details","children":children}])).unwrap();
        let card = CardLayout::new("n", &spec, &widgets, &HashSet::new());
        assert_eq!(
            card.bounds.bottom(),
            card.widgets[0].bounds.bottom() + px(17.)
        );
        for i in 0..12 {
            assert_eq!(
                card.ports.offset(true, i).y,
                px(BODY_TOP + CONTROL_HEIGHT * (i as f32 + 0.5))
            );
        }
    }

    #[test]
    fn header_and_child_ports_share_sides_without_losing_their_targets() {
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config": {}, "inputs": {"child":"number","section":"number","end":"number"},
            "outputs": {"one":"number","two":"number"}
        }))
        .unwrap();
        let widgets: Vec<Widget> = serde_json::from_value(json!([
            {"type":"ports","input":"section","widget":{
                "type":"ports","output":"one","widget":{
                    "type":"details","id":"more","children":[
                        {"type":"surface","width":200,"height":90,"root":{
                            "children":[{"anchors":[{"input":"child"},{"output":"two","at":0.25}]}]
                        }}
                    ]}
            }},
            {"type":"ports","input":"end","widget":{"type":"text","text":"End"}}
        ]))
        .unwrap();
        let mut folded = CardLayout::new("n", &spec, &widgets, &HashSet::new());
        let header = px(BODY_TOP + CONTROL_HEIGHT * 0.5);
        assert_eq!(folded.ports.offset(true, 1).y, header);
        assert_eq!(folded.ports.offset(false, 0).y, header);
        assert_eq!(folded.ports.offset(true, 0).y, header + px(CONTROL_HEIGHT));
        assert_eq!(folded.ports.offset(false, 1).y, header + px(CONTROL_HEIGHT));
        assert_eq!(
            folded.ports.offset(true, 2).y,
            folded.widgets[1].bounds.center().y
        );
        assert!(!folded.resolve_nested(&spec, |_, _| panic!("a folded child cannot be measured")));
        let mut open = CardLayout::new(
            "n",
            &spec,
            &widgets,
            &HashSet::from([Target::new("n", "details:more")]),
        );
        let top = px(BODY_TOP + TRAY_MARGIN - SEAM);
        let strip = open.widgets[0].bounds.bottom() - px(CONTROL_HEIGHT * 0.5);
        assert!(open.resolve_nested(&spec, |root, room| {
            assert_eq!(room, size(px(200.), px(90.)));
            root.children[0]
                .anchors
                .iter()
                .map(|a| (a.clone(), 8. + 64. * a.at.unwrap_or(0.5)))
                .collect()
        }));
        assert_eq!(open.ports.offset(true, 1).y, strip);
        assert_eq!(open.ports.offset(false, 0).y, strip);
        assert_eq!(open.ports.offset(true, 0).y, top + px(40.));
        assert_eq!(open.ports.offset(false, 1).y, top + px(24.));
        assert_eq!(
            open.ports.offset(true, 2).y,
            open.widgets[1].bounds.center().y
        );
        assert!(!open.resolve_nested(&spec, |_, _| panic!("cached anchors")));
    }

    #[tokio::test]
    async fn a_header_and_pinned_vector_channel_leave_the_other_anchors_intact() {
        use super::super::display::Display;
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.js"), super::super::catalog::BUDGET)
                .unwrap();
        engine
            .register(
                "panel",
                r#"
            const vectorType = { components: "*" };
            export default {
              inputs: { value: input(vectorType, [4, 6]), gain: input(number(), 1) },
              outputs: { value: vectorType, title: number() },
              display: [
                ui.ports(ui.text("Pinned"), { output: "value.1" }),
                ui.ports(ui.details([
                  ui.number("gain"),
                  ui.field(gp.readout(ui.output("value.0"))),
                  ui.vectorEditor("value", { resizable: true }),
                ], { id: "more" }), { output: "title" }),
              ],
            }
        "#,
            )
            .await
            .unwrap();
        let mut live = engine.live(&Default::default()).unwrap();
        let (spec, raw) = live.template("panel").unwrap();
        let panel: Display = serde_json::from_value(raw).unwrap();
        assert_eq!(panel.error, None);
        let input = |key| spec.inputs.get_index_of(key).unwrap();
        let output = |key| spec.outputs.get_index_of(key).unwrap();
        let closed = CardLayout::new("n", &spec, &panel.widgets, &HashSet::new());
        let pinned = closed.widgets[0].bounds.center().y;
        let header = closed.widgets[1].bounds.top() + px(CONTROL_HEIGHT * 0.5);
        assert_eq!(closed.ports.offset(false, output("value.1")).y, pinned);
        assert_eq!(closed.ports.offset(false, output("title")).y, header);
        assert_eq!(closed.ports.offset(true, input("gain")).y, header);
        assert_eq!(
            closed.ports.offset(false, output("value.0")).y,
            header + px(CONTROL_HEIGHT)
        );
        assert_eq!(closed.widgets[1].folded.len(), 4);

        let mut open = CardLayout::new(
            "n",
            &spec,
            &panel.widgets,
            &HashSet::from([Target::new("n", "details:more")]),
        );
        assert!(open.resolve_nested(&spec, |root, _| vec![(root.anchors[0].clone(), 14.)]));
        let first = header + px(TRAY_MARGIN - SEAM);
        let row = px(CONTROL_HEIGHT + GAP);
        assert_eq!(open.ports.offset(false, output("value.1")).y, pinned);
        assert_eq!(open.ports.offset(true, input("gain")).y, first);
        assert_eq!(open.ports.offset(false, output("value.0")).y, first + row);
        assert_eq!(
            open.ports.offset(false, output("value")).y,
            first + row * 2.
        );
        assert_eq!(
            open.ports.offset(true, input("value.0")).y,
            first + row * 3.
        );
        assert_eq!(
            open.ports.offset(true, input("value.1")).y,
            first + row * 4.
        );
    }

    #[tokio::test]
    async fn math_keeps_its_card_across_operations_values_and_missing_samples() {
        use super::super::display::Display;
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.js"), super::super::catalog::BUDGET)
                .unwrap();
        engine
            .register_at(
                "math",
                include_str!("../../libraries/math/math.js"),
                Some(std::path::Path::new("libraries/math/math.js")),
            )
            .unwrap();
        engine
            .register(
                "number",
                r#"export default {
                    config: {value: null}, validate: {value: () => true}, outputs: {value: number()},
                    execute: ({config}) => ({value: config.value}),
                }"#,
            )
            .await
            .unwrap();
        let mut graph: gemma::Graph = serde_json::from_value(json!({
            "nodes":[{"id":"a","kind":"number"},{"id":"b","kind":"number"},{"id":"n","kind":"math"}],
            "connections":[
                {"from":{"node":"a","port":"value"},"to":{"node":"n","port":"a"}},
                {"from":{"node":"b","port":"value"},"to":{"node":"n","port":"b"}}
            ]
        }))
        .unwrap();
        let mut live = engine.live(&graph).unwrap();
        let mut last: Option<String> = None;
        for (op, a, b, result, print, unary) in [
            ("add", json!(null), json!(null), json!(null), "+", false),
            ("mod", json!(13), json!(12), json!(1), "mod", false),
            ("mod", json!(-0.25), json!(1e200), json!(0), "mod", false),
            (
                "divide",
                json!(5),
                json!(0),
                json!(null),
                "B must not be 0",
                false,
            ),
            (
                "subtract",
                json!(1e9),
                json!(1.5e-7),
                json!(1e9 - 1.5e-7),
                "−",
                false,
            ),
            ("sqrt", json!(16), json!(0), json!(4), "√", true),
            (
                "sqrt",
                json!(-16),
                json!(2),
                json!(null),
                "A must be 0 or more",
                true,
            ),
            (
                "round",
                json!(-12.75),
                json!(null),
                json!(-13),
                "round",
                true,
            ),
            ("power", json!(2), json!(10), json!(1024), "^", false),
        ] {
            graph.nodes[0].config.insert("value".into(), a.clone());
            graph.nodes[1].config.insert("value".into(), b.clone());
            graph.nodes[2].config.insert("op".into(), json!(op));
            live.update(&graph).unwrap();
            live.refresh_at(&["n".into()], std::time::Duration::ZERO)
                .unwrap();
            assert!(live.errors().is_empty(), "{:?}", live.errors());
            assert_eq!(
                live.results()["n"]["value"].as_f64(),
                result.as_f64(),
                "{op} {a} {b}"
            );
            let raw = live
                .present(&["n".into()], None)
                .unwrap()
                .displays
                .remove("n")
                .unwrap();
            let register = raw["widgets"][0].to_string();
            assert!(register.contains(&format!("\"text\":\"{print}\"")), "{op}");
            assert_eq!(register.contains("#f2f5f3"), unary, "{op}");
            let display: Display = serde_json::from_value(raw).unwrap();
            assert_eq!(display.error, None);
            let spec = &live.interfaces()["n"];
            assert_eq!(display.role("b") == Some(gemma::Role::Optional), unary);
            let card = CardLayout::new("n", spec, &display.widgets, &HashSet::new());
            let [register, sheets] = card.widgets.as_slice() else {
                panic!("expected only the register and the printed operations")
            };
            assert_eq!(register.bounds.size.width, sheets.bounds.size.width);
            assert_eq!(register.bounds.center().x, card.bounds.center().x);
            let [a, b, op] = [0, 1, 2].map(|i| card.ports.offset(true, i));
            let out = card.ports.offset(false, 0);
            assert_eq!(a.x, card.bounds.right() - out.x);
            assert_eq!(b.y - a.y, px(CONTROL_HEIGHT + GAP));
            assert!(register.bounds.top() < a.y && b.y < out.y);
            assert!(out.y < register.bounds.bottom());
            assert!(sheets.bounds.top() < op.y && op.y < sheets.bounds.bottom());
            let ports = format!("{a:?} {b:?} {op:?} {out:?} {:?}", card.bounds);
            if let Some(before) = last {
                assert_eq!(before, ports);
            }
            last = Some(ports);
        }
    }

    #[tokio::test]
    async fn math_samples_reuse_the_card_and_socket_layout() {
        use super::super::display::Display;
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.js"), super::super::catalog::BUDGET)
                .unwrap();
        engine
            .register_at(
                "math",
                include_str!("../../libraries/math/math.js"),
                Some(std::path::Path::new("libraries/math/math.js")),
            )
            .unwrap();
        engine
            .register(
                "source",
                r#"export default {
                    config:{count:1}, outputs:{count:number(),op:choice("mod","ln")},
                    execute:({config:{count}}) => ({count, op: count < 0 ? null : count % 2 ? "ln" : "mod"}),
                }"#,
            )
            .await
            .unwrap();
        let mut graph: gemma::Graph = serde_json::from_value(json!({
            "nodes":[{"id":"src","kind":"source"},{"id":"n","kind":"math"}],
            "connections":[
                {"from":{"node":"src","port":"count"},"to":{"node":"n","port":"a"}},
                {"from":{"node":"src","port":"count"},"to":{"node":"n","port":"b"}},
                {"from":{"node":"src","port":"op"},"to":{"node":"n","port":"op"}}
            ]
        }))
        .unwrap();
        let mut live = engine.live(&graph).unwrap();
        let mut previous: Option<Display> = None;
        for (local, count) in ["add", "abs"]
            .into_iter()
            .flat_map(|local| [-1., 0., 1., 2., 3., 1e9].map(|count| (local, count)))
        {
            graph.nodes[0].config.insert("count".into(), json!(count));
            graph.nodes[1].config.insert("op".into(), json!(local));
            live.update(&graph).unwrap();
            live.refresh_at(&["n".into()], std::time::Duration::ZERO)
                .unwrap();
            let raw = live
                .present(&["n".into()], None)
                .unwrap()
                .displays
                .remove("n")
                .unwrap();
            assert_eq!(
                raw["driven"].get("op").map(Value::is_null),
                Some(count < 0.)
            );
            assert_eq!(raw.to_string().contains("No operation"), count < 0.);
            let gray = "#a9b4b7";
            assert_eq!(raw["widgets"][1].to_string().contains(gray), count >= 0.);
            let value = live.results()["n"]["value"].as_f64();
            assert_eq!(
                value,
                match count {
                    1. => Some(0.),
                    3. => Some(3_f64.ln()),
                    2. | 1e9 => Some(0.),
                    _ => None,
                },
                "{count}"
            );
            let display: Display = serde_json::from_value(raw).unwrap();
            assert_eq!(display.error, None);
            let logarithm = count == 1. || count == 3.;
            assert_eq!(
                display.role("b"),
                Some(if logarithm {
                    gemma::Role::Optional
                } else {
                    gemma::Role::Required
                }),
                "{local} {count}"
            );
            if let Some(previous) = previous {
                assert!(previous.widgets != display.widgets);
                assert!(previous.same_layout(&display));
            }
            previous = Some(display);
        }
    }

    #[tokio::test]
    async fn a_display_states_the_role_of_an_input_for_the_current_sample() {
        use super::super::display::Display;
        use gemma::Role::{Optional, Override, Required};
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.js"), super::super::catalog::BUDGET)
                .unwrap();
        engine
            .register(
                "node",
                r#"export default {
                    config: {on: false},
                    inputs: {a: number(), b: number(), c: number(), d: number()}, outputs: {out: number()},
                    execute: () => ({out: 1}),
                    display: ({config}) => {
                        const role = config.on ? "required" : "optional";
                        return [
                            ui.ports(instruments.plate(80, p => { p.input(20); p.output(60); }), {input: "a", output: "out", role}),
                            ui.row([ui.ports(ui.text("B"), {input: "b", role: "override"})]),
                            ui.fixed(200, 40, gp.column().child(gp.div().height(40).ports({input: "c", role}))),
                        ];
                    },
                }"#,
            )
            .await
            .unwrap();
        let mut graph: gemma::Graph =
            serde_json::from_value(json!({"nodes":[{"id":"n","kind":"node"}],"connections":[]}))
                .unwrap();
        let mut live = engine.live(&graph).unwrap();
        let mut displays = vec![];
        for (on, role) in [(false, Optional), (true, Required)] {
            graph.nodes[0].config.insert("on".into(), json!(on));
            live.update(&graph).unwrap();
            let frame = live.render(&["n".into()]).unwrap();
            let display: Display = serde_json::from_value(frame.displays["n"].clone()).unwrap();
            assert_eq!(display.error, None);
            assert_eq!(
                ["a", "b", "c", "d", "out"].map(|port| display.role(port)),
                [Some(role), Some(Override), Some(role), None, None]
            );
            displays.push(display);
        }
        assert!(displays[0].widgets != displays[1].widgets);
        assert!(displays[0].same_layout(&displays[1]));
    }

    #[test]
    fn nested_rows_and_columns_only_allocate_spare_width_to_growing_slots() {
        let card = layout(
            json!([
                {"type":"row","children":[
                    {"type":"surface","width":50,"height":50,"grow":false,"root":{}},
                    {"type":"column","children":[
                        {"type":"surface","width":45,"height":28,"grow":true,"root":{}},
                        {"type":"ports","output":"out","widget":{
                            "type":"surface","width":30,"height":20,"grow":false,"root":{}}}
                    ]}
                ]},
                {"type":"surface","width":300,"height":30,"grow":true,"root":{}}
            ]),
            HashSet::new(),
        );
        let row = &card.widgets[0];
        let col = &row.children[1];
        assert_eq!(row.children[0].bounds.size, size(px(50.), px(50.)));
        assert_eq!(col.bounds.size.width, px(300. - 50. - GAP));
        assert_eq!(col.children[0].bounds.size.width, col.bounds.size.width);
        assert_eq!(
            col.children[1].bounds.center().x,
            col.bounds.size.width * 0.5
        );
        assert_eq!(
            card.ports.offset(false, 0).y,
            px(BODY_TOP + 28. + GAP + 10.)
        );
    }
}
