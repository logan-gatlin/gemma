use super::display::{Align, Control, Justify, Language, Packing, Widget, single_line};
use super::surface::{Anchor, Primitive};
use super::*;
use crate::fonts;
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
pub(super) use legends::{Legend, PRINT, SIGN_GAP, Spare};
use legends::{feet, legends};
use sockets::{Sockets, Span};
pub(super) use tracks::KeyRows;
use tracks::{Flow, KeyFit, Role, Tracks};

use gemma::ui_metrics::SECTION_GAP;
pub(super) use gemma::ui_metrics::{CONTROL_HEIGHT, FIELD, GAP, PORT_STEP, TIGHT_GAP};
pub(super) const LEGEND_SIZE: f32 = 13.;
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
pub(super) const PREVIEW_ROWS: usize = 5;
pub(super) const PREVIEW_LINE_HEIGHT: f32 = 19.;
pub(super) const PREVIEW_PADDING: f32 = 8.;
pub(super) const PREVIEW_FOOTER: f32 = 18.;
pub(super) const SHEET_STACK: f32 = 7.;
const MIN_BODY: f32 = 116.;

#[derive(Clone, Copy)]
pub(super) enum Type {
    Title,
    Legend,
    Key,
    Digits,
    Encoder(f32),
    Unit,
    Port,
}

pub(super) struct Typography {
    system: std::rc::Rc<gpui::WindowTextSystem>,
    style: gpui::TextStyle,
}

impl Typography {
    pub fn new(window: &Window) -> Self {
        let mut style = window.text_style();
        style.font_family = fonts::TEXT.into();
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
                font.family = fonts::TITLE.into();
                font.weight = FontWeight::BOLD;
                16.
            }
            Type::Legend => {
                font.weight = FontWeight::SEMIBOLD;
                LEGEND_SIZE
            }
            Type::Port => {
                font.weight = FontWeight(PRINT.weight);
                PRINT.size
            }
            Type::Key => {
                font.weight = FontWeight::BOLD;
                13.
            }
            Type::Digits | Type::Encoder(_) | Type::Unit => {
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

struct Measure<'a> {
    spec: &'a gemma::Interface,
    feet: &'a [Vec<f32>; 2],
    width: &'a dyn Fn(&str, Type) -> Pixels,
}

pub(super) struct CardLayout {
    pub bounds: Bounds<Pixels>,
    pub header: Bounds<Pixels>,
    pub short_title: Option<String>,
    pub ports: PortLayout,
    pub placed: HashSet<String>,
    pub widgets: Vec<WidgetLayout>,
    pub text_fields: Vec<TextField>,
    pub legends: Vec<Legend>,
    pending: Vec<(Bounds<Pixels>, Arc<Primitive>)>,
    original: Option<PortLayout>,
}

pub(super) struct TextField {
    pub key: String,
    pub name: String,
    pub language: Language,
    pub help: Vec<(String, String)>,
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
    axis: Option<Pixels>,
    role: Role,
    stretch: bool,
    tracks: Option<Box<Tracks>>,
    keys: Option<Box<KeyFit>>,
    sockets: Sockets,
}

fn mounts(widgets: &[Widget], socket: &str) -> bool {
    widgets.iter().any(|widget| match widget {
        Widget::Ports { input, widget, .. } => {
            input.as_deref() == Some(socket) || mounts(std::slice::from_ref(widget), socket)
        }
        Widget::Row { children, .. } | Widget::Column { children, .. } => mounts(children, socket),
        _ => false,
    })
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
            label_width: None,
            min_value: px(0.),
            center_caption: false,
            caption: None,
            clipped_label: false,
            short_label: None,
            children: vec![],
            sockets: Sockets::default(),
        }
    }
}

const MAX_INLINE: f32 = 76.;
const MAX_CAPTION: f32 = 318.;
const MIN_LABEL: f32 = 20.;

pub(super) fn field_label(widget: &Widget) -> Option<&str> {
    use Widget::*;
    let label: Option<&str> = match widget {
        Readout { label, .. } | LabelValue { label, .. } => Some(label),
        Surface(s) => s.label.as_deref(),
        Number(c) if !c.standalone => Some(c.label.as_deref().unwrap_or(&c.binding)),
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

    fn field(&self, widget: &Widget) -> WidgetLayout {
        use Widget::*;
        let label = field_label(widget).unwrap_or_default();
        let compact = matches!(widget, Number(c) if c.compact);
        let preferred = match widget {
            _ if compact => COMPACT_WIDTH,
            LabelValue { .. } => MIN_BODY,
            _ => FIELD,
        };
        let mut field = WidgetLayout::leaf(preferred, CONTROL_HEIGHT, true, Role::Field);
        let register = px(if compact {
            COMPACT_WIDTH
        } else {
            FIELD - MAX_INLINE - TIGHT_GAP
        });
        field.min_value = match widget {
            Number(c) => {
                let min = register.max(self.number_width(c));
                field.bounds.size.width = field.bounds.size.width.max(min);
                min
            }
            _ => px(76.),
        };
        self.label(&mut field, label, compact, MAX_INLINE);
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
            TextEditor {
                language,
                page: style,
                ..
            } if language.multiline_preview() => {
                let inset = PREVIEW_PADDING + 1.;
                let mut page = style.rows as f32 * PREVIEW_LINE_HEIGHT + 2. * inset;
                if style.footer {
                    page += PREVIEW_FOOTER;
                }
                if style.sheet {
                    page += SHEET_STACK;
                }
                display(style.width.unwrap_or(FIELD), page)
            }
            TextEditor { .. } => display(FIELD, 56.),
            Legend { text } => {
                let width = (self.width)(text, Type::Legend);
                leaf(
                    f32::from(width).clamp(12., MAX_CAPTION),
                    CONTROL_HEIGHT,
                    false,
                    Role::Legend,
                )
            }
            Number(c) if c.standalone => match &c.face {
                Some(d) => leaf(d.width, d.height, false, Role::Display),
                None => leaf(
                    f32::from(self.number_width(c)).max(123.),
                    82.,
                    true,
                    Role::Field,
                ),
            },
            Number(_) | TextLine { .. } | Readout { .. } | LabelValue { .. } => {
                self.field(widget.content())
            }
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
        self.bounds.size.height += px(PORT_STEP);
        for ports in std::iter::once(&mut self.ports).chain(&mut self.original) {
            for slot in ports.inputs.iter_mut().chain(&mut ports.outputs).flatten() {
                if px(*slot) >= y {
                    *slot += PORT_STEP;
                }
            }
        }
        for (rect, _) in &mut self.pending {
            rect.origin.y += px(PORT_STEP);
        }
        for widget in &mut self.widgets {
            widget.bounds.origin.y += px(PORT_STEP);
        }
        for field in &mut self.text_fields {
            field.bounds.origin.y += px(PORT_STEP);
        }
    }

    #[cfg(test)]
    pub fn new(spec: &gemma::Interface, widgets: &[Widget]) -> Self {
        Self::measured(spec, widgets, "", &|_, _| px(0.))
    }

    pub fn measured<'a>(
        spec: &'a gemma::Interface,
        widgets: &[Widget],
        title: &str,
        width: &'a dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let legends = legends(spec, None, width);
        let feet = feet(&legends);
        let ports = PortLayout::new(0., feet.clone());
        let measure = Measure {
            spec,
            feet: &feet,
            width,
        };
        let mut group = measure.group(widgets, Flow::Column, Packing::default());
        let placed: HashSet<String> = spec
            .variadic
            .iter()
            .filter(|(key, group)| group.items.is_some() || mounts(widgets, key))
            .map(|(key, _)| key.clone())
            .collect();
        let groups = spec.variadic.iter().enumerate();
        let rows: Vec<usize> = groups
            .filter(|(_, (key, _))| !placed.contains(*key))
            .flat_map(|(i, (_, group))| {
                let members = group.members.iter();
                members
                    .map(|name| spec.inputs.get_index_of(name).unwrap())
                    .chain([spec.inputs.len() + i])
            })
            .collect();
        let min_width = if rows.is_empty() { MIN_BODY } else { FIELD };
        let title_width = width(title, Type::Title).min(px(MAX_CAPTION));
        let body_width = group.bounds.size.width.max(px(min_width)).max(title_width);
        group.stretch = true;
        group.assign(body_width, Align::Center);
        measure.align_columns(widgets, &mut group.children);
        group.place(&measure);
        let short_title = measure.shortened(title, body_width, Type::Title);
        let body_top = if rows.is_empty() {
            BODY_TOP
        } else {
            HEADER + 9.
        };
        let mut card = Self {
            bounds: Bounds::default(),
            header: Bounds::default(),
            short_title,
            ports,
            placed,
            widgets: vec![],
            text_fields: vec![],
            legends,
            pending: vec![],
            original: None,
        };
        let width = card.inner(true) + body_width + card.inner(false);
        card.ports.width = width.into();
        card.header.size = size(width, px(HEADER));
        let top = card.ports.fill(true, &rows, body_top);
        card.bounds.size = size(width, px(top + BODY_MARGIN) + group.bounds.size.height);
        let left = card.inner(true);
        for (widget, mut item) in widgets.iter().zip(group.children) {
            item.bounds.origin += point(left, px(top));
            card.arrange(widget, &item, Pos::default());
            card.widgets.push(item);
        }
        if !rows.is_empty() {
            let slots = card.ports.inputs.iter().enumerate();
            let fixed = slots.filter(|(_, slot)| slot.is_none());
            let fixed: Vec<_> = fixed.map(|(index, _)| index).collect();
            card.ports.fill(true, &fixed, top);
        }
        if !card.pending.is_empty() {
            card.original = Some(card.ports.clone());
        }
        card.finish_ports();
        card
    }

    fn finish_ports(&mut self) {
        let height = self.ports.finish(self.bounds.size.height.into());
        if self.original.is_none() {
            self.bounds.size.height = px(height);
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
                help,
                ..
            } => self.text_fields.push(TextField {
                key: binding.clone(),
                name: label.clone().unwrap_or_else(|| binding.clone()),
                language: *language,
                help: help.clone(),
                bounds: Bounds::new(origin, item.bounds.size),
            }),
            Widget::Row { children, .. } | Widget::Column { children, .. } => {
                for (child, slot) in children.iter().zip(&item.children) {
                    self.arrange(child, slot, origin);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shown::look;
    use serde_json::{Value, json};

    fn layout(widgets: Value) -> CardLayout {
        let spec = gemma::Interface {
            outputs: [("out".to_string(), gemma::Shape::Number)].into(),
            ..Default::default()
        };
        let widgets: Vec<Widget> = serde_json::from_value(widgets).unwrap();
        CardLayout::new(&spec, &widgets)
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
            let card = CardLayout::measured(&spec, &widgets, "", &|s, _| px(s.len() as f32 * 6.));
            let first = card.widgets[0].bounds;
            let last = card.widgets.last().unwrap().bounds;
            assert_eq!(first.top() - card.header.bottom(), px(BODY_MARGIN));
            assert!(card.bounds.bottom() - last.bottom() >= px(BODY_MARGIN));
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
        let card = CardLayout::new(&spec, &widgets);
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
                    "type":"surface", "width":160, "height":56,
                    "root":{"children":[{"anchors":[{"input":key}]}]}
                }))
                .unwrap()
            })
            .collect();
        let mut card = CardLayout::new(&spec, &widgets);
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
        let loose = CardLayout::new(&spec, &[]);
        for i in 1..3 {
            assert_eq!(
                loose.ports.offset(true, i).y - loose.ports.offset(true, i - 1).y,
                px(PORT_STEP)
            );
        }
    }

    #[test]
    fn columns_measure_their_own_legends_and_ignore_compact_captions() {
        let widgets: Vec<Widget> = serde_json::from_value(json!([{
            "type":"row", "children":[
                {"type":"column","children":[
                    {"type":"number","binding":"a","label":"Wide"},
                    {"type":"ports","output":"out","widget":{
                        "type":"readout","label":"iiiiii","source":{"kind":"output","key":"out"}}},
                    {"type":"number","binding":"c","compact":true,"label":"enormous caption"}
                ]},
                {"type":"column","children":[
                    {"type":"number","binding":"b","label":"i"},
                    {"type":"number","binding":"items","path":"/0","label":"i"}
                ]}
            ]
        }]))
        .unwrap();
        let spec =
            serde_json::from_value(json!({"config":{},"inputs":{},"outputs":{"out":"number"}}))
                .unwrap();
        let card = CardLayout::measured(&spec, &widgets, "", &|s, _| {
            px(if s == "Wide" {
                28.
            } else {
                s.len() as f32 * 3.
            })
        });
        let rows = card.widgets[0]
            .children
            .iter()
            .flat_map(|column| &column.children);
        for (row, width) in rows.zip([Some(28.), Some(28.), None, Some(20.), Some(20.)]) {
            assert_eq!(row.label_width, width.map(px));
        }
    }

    #[test]
    fn a_long_legend_in_a_stack_cannot_push_the_column_past_its_neighbors() {
        let field = |label: &str| json!({"type":"labelValue","label":label,"value":"8"});
        let widgets: Vec<Widget> = serde_json::from_value(json!([
            {"type":"row","children":[
                {"type":"column","children":[field("Tap"),field("Range")]},
                {"type":"column","children":[field("Ch"),field("In")]}
            ]},
            {"type":"column","children":[field("State"),field("Unexpectedly long field name")]}
        ]))
        .unwrap();
        let spec = serde_json::from_value(json!({"config":{},"inputs":{},"outputs":{}})).unwrap();
        let card = CardLayout::measured(&spec, &widgets, "", &|s, _| px(s.len() as f32 * 7.));
        let [row, stack] = &card.widgets[..] else {
            unreachable!()
        };
        let edge = |group: &WidgetLayout, i: usize| {
            let item = &group.children[i];
            group.bounds.left() + item.bounds.left() + item.label_width.unwrap()
        };
        let [left, right] = &row.children[..] else {
            unreachable!()
        };
        assert_eq!(edge(left, 0), edge(left, 1));
        assert_eq!(row.bounds.left() + edge(left, 0), edge(stack, 0));
        assert!(stack.children[1].caption.is_some());
        assert_eq!(stack.children[1].label_width, None);
        assert_eq!(stack.children[1].bounds.size.width, row.bounds.size.width);
        assert_eq!(edge(right, 0), edge(right, 1));
        assert!(edge(left, 0) < left.bounds.size.width * 0.5);
        assert!(left.children[0].label_width > right.children[0].label_width);
        assert!(!stack.children[1].clipped_label);
        assert!(!stack.children[0].clipped_label);
        let fields = left.children.iter().chain(&right.children);
        assert!(fields.into_iter().all(|field| !field.clipped_label));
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
                    "type":"surface", "width":212, "height":96, "root":{}
                }
            }
        }]))
        .unwrap();
        let card = CardLayout::new(&spec, &widgets);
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
        let card = CardLayout::new(&spec, &[]);
        let mut y = card.ports.offset(true, 1).y;
        assert_eq!(card.ports.inputs.len(), 5);
        for slot in [1, 2, 3, 4, 0] {
            assert_eq!(card.ports.offset(true, slot).y, y);
            y += px(PORT_STEP);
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
            let card = CardLayout::new(&spec, &widgets);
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
        let card = layout(json!([
            {"type":"number", "binding":"speed"},
            {"type":"ports", "output":"out", "widget":{"type":"surface","width":116,"height":116,"root":{}}}
        ]));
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
            {"type":"surface","width":126,"height":28,"grow":true,"root":{}},
            {"type":"surface","width":116,"height":28,"grow":true,"root":{}}
        ]});
        let card = layout(json!([row]));
        let natural = &card.widgets[0];
        assert_eq!(natural.bounds.size.width, px(116. + 126. + 116. + 2. * GAP));
        let wide = layout(json!([row, {"type":"row", "children":[
            {"type":"number", "binding":"x"}, {"type":"number", "binding":"y"}
        ]}]));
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
    fn fixed_groups_can_pack_at_either_edge_or_distribute_the_free_space() {
        for (justify, start, end) in [
            ("start", 0., 61.),
            ("center", 75.5, 136.5),
            ("end", 151., 212.),
            ("between", 0., 212.),
        ] {
            let card = layout(json!([{
                "type":"row","gap":1,"justify":justify,"align":"end","children":[
                    {"type":"surface","width":36,"height":38,"root":{}},
                    {"type":"column","gap":0,"align":"end","children":[
                        {"type":"surface","width":24,"height":12,"root":{}},
                        {"type":"ports","output":"out","widget":{"type":"surface","width":10,"height":10,"root":{}}}
                    ]}
                ]
            },{"type":"number","binding":"x"}]));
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
    fn text_entry_follows_visible_fields_through_ports_and_rows() {
        let widgets = json!([
            {"type":"row","children":[
                {"type":"textEditor","binding":"note"},
                {"type":"ports","output":"out","widget":{
                    "type":"textEditor","binding":"options","label":"Layout","language":"json"
                }}
            ]},
            {"type":"textEditor","binding":"title"}
        ]);
        let card = layout(widgets);
        let fields = &card.text_fields;
        assert_eq!(
            fields.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(),
            ["note", "options", "title"]
        );
        assert_eq!(fields[1].name, "Layout");
        assert_eq!(fields[0].language, Language::Text);
        assert_eq!(fields[1].language, Language::Json);
        assert_eq!(fields[0].bounds.left(), card.widgets[0].bounds.left());
        assert!(fields[0].bounds.right() < fields[1].bounds.left());
        assert_eq!(fields[1].bounds.center().y, card.ports.offset(false, 0).y);
        assert!(fields[1].bounds.bottom() < fields[2].bounds.top());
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
                            ui.ports(instruments.screen(80, () => {}), {input: "a", output: "out", role}),
                            ui.row([ui.ports(ui.field(gp.text("B")), {input: "b", role: "override"})]),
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
            let frame = look(&mut live, &["n".into()], None);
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
        let card = layout(json!([
            {"type":"row","children":[
                {"type":"surface","width":50,"height":50,"grow":false,"root":{}},
                {"type":"column","children":[
                    {"type":"surface","width":45,"height":28,"grow":true,"root":{}},
                    {"type":"ports","output":"out","widget":{
                        "type":"surface","width":30,"height":20,"grow":false,"root":{}}}
                ]}
            ]},
            {"type":"surface","width":300,"height":30,"grow":true,"root":{}}
        ]));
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
