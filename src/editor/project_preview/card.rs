use super::{
    ink::{self, Area, Fill, Ink, Side, Type, ramp},
    surface::{self, Glass, Reading, Tree, number_text, written},
};
use crate::editor::{
    FACE_INSET, HEADER, INSET, PORT_RADIUS, ROW, cable,
    controls::{Hsv, direction_angle, hex_color, packed, rgb_values},
    display::{Control, Display, Widget},
    layout::{self, CardLayout, WidgetLayout, field_label},
    side_rail,
};
use gemma::{Housing, Interface, Role};
use gpui::{Bounds, Pixels, RenderImage, rgba};
use serde_json::Value;
use std::{collections::HashSet, sync::Arc};

const INK: u32 = 0x292e32;
const LEGEND: u32 = 0x424b50;
const MINT: u32 = 0x78edcb;
const IVORY: u32 = 0xf5f4ec;
const AXES: [u32; 4] = [0xa53527, 0x17623a, 0x19538e, 0x6a4091];

pub struct Look<'a> {
    pub title: &'a str,
    pub icon: Option<&'a RenderImage>,
    pub housing: Housing,
}

pub struct Card<'a> {
    pub spec: &'a Interface,
    pub reading: Reading<'a>,
    pub layout: &'a CardLayout,
    pub look: Look<'a>,
}

fn width(text: &str, role: layout::Type) -> Pixels {
    use layout::Type::*;
    let (size, weight) = match role {
        Title => (16., 700.),
        Legend => (layout::LEGEND_SIZE, 600.),
        Drawer => (layout::DRAWER_SIZE, 600.),
        Key => (13., 700.),
        Digits => (13., 600.),
        Encoder(size) => (size, 600.),
        Unit => (layout::UNIT_SIZE, 600.),
        Port(size, weight) => (size, weight),
    };
    gpui::px(ink::width(text, size, weight).ceil())
}

pub fn measure(
    id: &str,
    spec: &Interface,
    reading: Reading,
    expanded: &HashSet<crate::editor::controls::Target>,
    look: &Look,
) -> CardLayout {
    let widgets = &reading.display.widgets;
    let print = reading.display.port_label.unwrap_or_default();
    let mut layout = CardLayout::measured(id, spec, widgets, expanded, look.title, &print, &width)
        .with_housing(look.housing);
    layout.resolve_nested(spec, |root, size| {
        let size = (size.width.into(), size.height.into());
        Tree::new(root, None, size, reading).map_or_else(Vec::new, |tree| tree.anchors())
    });
    layout
}

pub fn terminals(spec: &Interface, title: &str, print: &layout::Print) -> CardLayout {
    CardLayout::terminals(spec, title, true, None, print, &width)
}

pub fn area(bounds: Bounds<Pixels>) -> Area {
    Area::new(
        bounds.origin.x.into(),
        bounds.origin.y.into(),
        bounds.size.width.into(),
        bounds.size.height.into(),
    )
}

fn pill(ink: &mut Ink, area: Area, fill: impl Into<Fill>) {
    ink.rect(area, area.w.min(area.h) / 2., fill);
}

impl Card<'_> {
    pub fn paint(&self, ink: &mut Ink, x: f32, y: f32) {
        let mut size = area(self.layout.bounds);
        (size.x, size.y) = (x, y);
        self.case(ink, size);
        self.header(ink, size);
        for (widget, item) in self
            .reading
            .display
            .widgets
            .iter()
            .zip(&self.layout.widgets)
        {
            self.widget(ink, widget, item, x, y, 1.);
        }
        self.inputs(ink, size);
        let print = &self.layout.print;
        for legend in self.layout.shown() {
            let side = if legend.input {
                Side::Left
            } else {
                Side::Right
            };
            let mut line = area(self.layout.legend_bounds(legend)).moved(x, y);
            line.h = print.line;
            let mut style = Type::new(print.size, print.weight, print.ink).side(side);
            style.color.a = print.opacity(ink.scale);
            for text in &legend.lines {
                ink.label(text, line, style);
                line.y += print.line;
            }
        }
    }

    fn case(&self, ink: &mut Ink, size: Area) {
        let rail = side_rail(self.look.housing);
        ink.shadow(size.moved(0., 9.), 16., 15., rgba(0x00000070));
        ink.shadow(size.moved(0., 3.), 16., 4., rgba(0x0000009c));
        ink.rect(size, 16., 0x1e2225);
        let layer = |inset: f32, bottom: f32, rail: f32| {
            let (x, y) = (size.x + inset + rail, size.y + inset);
            let (w, h) = (size.w - 2. * (inset + rail), size.h - inset - bottom);
            Area::new(x, y, w, h)
        };
        let edge = if rail > 0. {
            ramp(0x656c70, 0x262b30)
        } else {
            ramp(0xffffff, 0x767d80)
        };
        ink.rect(layer(0., 2., 0.), 16., edge);
        ink.rect(layer(1., 3.5, rail), 15., ramp(0xf8f9f6, 0x9ca2a4));
        let face = layer(FACE_INSET, 6., rail);
        ink.rect(face, 13., ramp(0xe9eae7, 0xc1c6c7));
        ink.frame(face, 13., 0.8, rgba(0xffffff74));
        let [left, right] = self.layout.grooves().map(|at| at.map(f32::from));
        let left = left.map(|at| size.x + at);
        let right = right.map(|at| size.right() - at);
        for x in left.into_iter().chain(right) {
            let line = Area::new(x - 0.75, size.y + HEADER + 5., 1.5, size.h - HEADER - 20.);
            ink.rect(line.moved(0., 1.), 0.75, rgba(0xffffffb0));
            ink.rect(line, 0.75, 0x999f9f);
        }
        for seam in self.layout.seams() {
            let (top, lip) = (f32::from(seam.top), f32::from(seam.lip));
            if lip > top + 0.5 {
                let tray = Area::new(size.x + 6., size.y + top, size.w - 12., lip - top);
                ink.rect(tray, 0., ramp(0xb3babb, 0xadb4b6));
            }
            for y in [top, lip] {
                let cut = Area::new(size.x, size.y + y - 0.7, size.w, 1.5);
                ink.rect(cut, 0., 0x1e2225);
                ink.rect(cut.moved(0., 1.5), 0., rgba(0xffffffb0));
            }
        }
    }

    fn header(&self, ink: &mut Ink, size: Area) {
        let inset = self.layout.ports.inset;
        let height = f32::from(self.layout.header.size.height);
        let row = Area::new(size.x, size.y + 9., size.w, height - 9.);
        if let Some(icon) = self.look.icon {
            let middle = row.y + row.h / 2.;
            let plate = Area::new(size.x + inset - 11.5, middle - 11.5, 23., 23.);
            ink.rect(plate.moved(0., 1.), 4., rgba(0xffffffb0));
            ink.rect(plate, 4., ramp(0x161c1f, 0x3a4246));
            ink.image(icon, plate.inset(3.5), 1.);
        }
        let title = Area::new(size.x + INSET, row.y, size.w - 2. * INSET, row.h);
        ink.label(self.look.title, title, Type::new(16., 700., INK));
        let axis = size.right() - inset;
        for i in -2..=2 {
            let x = axis + i as f32 * 3.5 - 0.75;
            let rib = Area::new(x, row.y + row.h / 2. - 5.5, 1.5, 11.);
            ink.rect(rib, 0.75, 0x999f9f);
        }
    }

    fn inputs(&self, ink: &mut Ink, size: Area) {
        let display = self.reading.display;
        for (prefix, group) in &self.spec.variadic {
            if self.layout.placed.contains(prefix) {
                continue;
            }
            let share = 1. / group.members.len().max(1) as f64;
            for name in &group.members {
                let Some(index) = self.spec.inputs.get_index_of(name) else {
                    continue;
                };
                let y = size.y + f32::from(self.layout.ports.offset(true, index).y);
                let (left, right) = (self.layout.inner(true), self.layout.inner(false));
                let (left, right) = (f32::from(left), f32::from(right));
                let row = Area::new(size.x + left, y - ROW / 2., size.w - left - right, ROW);
                if let Some(key) = &group.weights {
                    let color = display.input.get(name).filter(|_| self.reading.live);
                    let color = color.and_then(rgb_values).map(packed);
                    let amount = |name| {
                        let weights = self.spec.config.get(key);
                        weights.and_then(|w| w.get(name)?.as_f64()).unwrap_or(1.)
                    };
                    let total: f64 = group.members.iter().map(amount).sum();
                    let share = if total > 0. {
                        amount(name) / total
                    } else {
                        share
                    };
                    fader(ink, row, share as f32, color.unwrap_or(IVORY));
                    let text = format!("{:.0}%", share * 100.);
                    let window = Area::new(row.right() - 46., row.y + 9., 46., 28.);
                    register(ink, window, &text, Side::Right, 1.);
                } else {
                    let id = format!("input:{name}");
                    let text = display.numeric.get(&id);
                    let text = text.or_else(|| display.readouts.get(&id));
                    let text = text.filter(|text| self.reading.live && *text != "null");
                    let window = Area::new(row.x, row.y + 9., row.w, 28.);
                    register(ink, window, text.map_or("—", |t| t), Side::Right, 1.);
                }
            }
        }
    }

    pub fn jacks(&self, ink: &mut Ink, x: f32, y: f32, plugged: impl Fn(bool, &str) -> bool) {
        for (input, ports) in [(true, &self.spec.inputs), (false, &self.spec.outputs)] {
            for (i, name) in ports.keys().enumerate() {
                if self.layout.hidden.contains(&(input, i)) {
                    continue;
                }
                let at = self.layout.ports.offset(input, i);
                let (x, y) = (x + f32::from(at.x), y + f32::from(at.y));
                let role = self.reading.display.role(name);
                let ring = if !input {
                    0x7a55cc
                } else {
                    match role.unwrap_or_else(|| self.spec.role(name)) {
                        Role::Required => 0xe0661a,
                        Role::Override => 0x14958a,
                        Role::Optional => 0x5f6a72,
                    }
                };
                jack(ink, x, y, Some(ring), plugged(input, name));
            }
        }
        for i in self.spec.inputs.len()..self.layout.ports.inputs.len() {
            let at = self.layout.ports.offset(true, i);
            jack(ink, x + f32::from(at.x), y + f32::from(at.y), None, false);
        }
    }

    pub fn paint_glass(&self, ink: &mut Ink) {
        for (widget, item) in self
            .reading
            .display
            .widgets
            .iter()
            .zip(&self.layout.widgets)
        {
            self.widget(ink, widget, item, 0., 0., 1.);
        }
    }

    pub fn glass(&self) -> Option<Glass> {
        let mut found: Vec<Glass> = vec![];
        for (widget, item) in self
            .reading
            .display
            .widgets
            .iter()
            .zip(&self.layout.widgets)
        {
            self.glasses(widget, item, 0., 0., &mut found);
        }
        let size = |glass: &Glass| glass.area.w * glass.area.h;
        found.into_iter().max_by(|a, b| size(a).total_cmp(&size(b)))
    }

    fn glasses(&self, widget: &Widget, item: &WidgetLayout, x: f32, y: f32, out: &mut Vec<Glass>) {
        let place = area(item.bounds).moved(x, y);
        match widget.content() {
            Widget::Surface(s) => {
                let area = area(item.surface_bounds(item.bounds.origin, s)).moved(x, y);
                let tree = Tree::new(
                    &s.root,
                    item.key_rows.as_deref(),
                    (area.w, area.h),
                    self.reading,
                );
                let glasses = tree.iter().flat_map(Tree::glasses);
                out.extend(glasses.map(|glass| Glass {
                    area: glass.area.moved(area.x, area.y),
                }));
            }
            Widget::Row { children, .. }
            | Widget::Column { children, .. }
            | Widget::Grid { children, .. } => {
                for (child, item) in children.iter().zip(&item.children) {
                    self.glasses(child, item, place.x, place.y, out);
                }
            }
            _ => {}
        }
    }

    fn setting(&self, key: &str) -> &Value {
        if self.reading.live {
            self.reading.display.effective(key, self.reading.config)
        } else {
            self.reading.config.get(key).unwrap_or(&Value::Null)
        }
    }

    fn number(&self, control: &Control) -> String {
        if self.reading.live
            && let Some(text) = &control.formatted
        {
            return format!("{text}{}", control.unit);
        }
        let value = self.setting(&control.binding).pointer(&control.path);
        match value {
            Some(Value::Number(n)) => {
                let text = n.as_f64().map(number_text).unwrap_or_default();
                format!("{text}{}", control.unit)
            }
            other => other.and_then(written).unwrap_or_else(|| "—".into()),
        }
    }

    fn widget(
        &self,
        ink: &mut Ink,
        widget: &Widget,
        item: &WidgetLayout,
        x: f32,
        y: f32,
        opacity: f32,
    ) {
        use Widget::*;
        let widget = widget.content();
        let place = area(item.bounds).moved(x, y);
        let view = ink.view();
        if place.inset(-12.).meet(view).is_empty() {
            return;
        }
        let field = {
            let left = f32::from(item.value_left());
            let top = f32::from(item.caption_height());
            let size = Area::new(place.x + left, place.y + top, place.w - left, 28.);
            if let Some(name) = field_label(widget) {
                let name = item.caption.as_deref().unwrap_or(name);
                let color = match widget {
                    Channel { index, .. } => *AXES.get(*index).unwrap_or(&LEGEND),
                    _ => LEGEND,
                };
                let row = if item.caption.is_some() {
                    Area::new(place.x, place.y, place.w, top)
                } else {
                    let height = match widget {
                        Surface(_) => place.h,
                        _ => 28.,
                    };
                    Area::new(place.x, place.y + top, left.max(0.), height)
                };
                ink.label(name, row, Type::new(layout::LEGEND_SIZE, 600., color));
            }
            size
        };
        match widget {
            Ports { .. } => unreachable!("unwrapped port"),
            Surface(s) => {
                let area = area(item.surface_bounds(item.bounds.origin, s)).moved(x, y);
                let keys = item.key_rows.as_deref();
                if let Some(tree) = Tree::new(&s.root, keys, (area.w, area.h), self.reading) {
                    tree.paint(ink, area.x, area.y, opacity);
                }
            }
            Row { children, .. } | Column { children, .. } | Grid { children, .. } => {
                for (child, item) in children.iter().zip(&item.children) {
                    self.widget(ink, child, item, place.x, place.y, opacity);
                }
            }
            Details {
                children, label, ..
            } => {
                let tray = item.tray.unwrap_or_default();
                let lip = f32::from(tray.lip());
                if tray.open > 0. {
                    let room = Area::new(place.x - 6., place.y - layout::SEAM, place.w + 12., lip);
                    let before = ink.within(room);
                    for (child, item) in children.iter().zip(&item.children) {
                        self.widget(ink, child, item, place.x, place.y, opacity);
                    }
                    ink.clip(before);
                }
                let name = label.as_deref().unwrap_or("Details");
                let wide = (ink::width(name, layout::DRAWER_SIZE, 600.) + 70.).min(place.w);
                let x = place.x + (place.w - wide) / 2.;
                let bar = Area::new(x, place.y + lip + 3.5, wide, 21.);
                ink.shadow(bar.moved(0., 1.6), 4., 1.4, rgba(0x0b101390));
                ink.rect(bar, 4., ramp(0x5b666a, 0x1d2427));
                ink.frame(bar, 4., 1., 0x10171a);
                let style = Type::new(layout::DRAWER_SIZE, 600., IVORY).side(Side::Middle);
                ink.label(name, bar, style);
            }
            ColorEditor { control, .. } => self.wheel(ink, control, place),
            Color {
                source,
                hide_hex,
                face,
            } => {
                if let Some(face) = face {
                    surface::drawing(ink, face, place, opacity);
                    return;
                }
                let value = if self.reading.live {
                    source.read(self.reading.display, self.reading.config)
                } else if let crate::editor::display::Source::Config(key) = source {
                    self.setting(key)
                } else {
                    &Value::Null
                };
                let color = rgb_values(value).map(packed);
                ink.rect(place, 8., color.unwrap_or(0x14181f));
                if let Some(color) = color.filter(|_| !hide_hex) {
                    let light = rgb_values(value).unwrap().iter().sum::<f64>() > 1.5;
                    let text = if light { 0x101216 } else { 0xf1f4fa };
                    let style = Type::new(14., 600., text);
                    ink.label(&hex_color(color, None), place.inset(12.), style);
                }
            }
            Svg(image) => ink.image(&image.texture, place, opacity),
            Text { text, legend } => {
                let side = if *legend { Side::Middle } else { Side::Left };
                let color = if *legend { LEGEND } else { INK };
                ink.label(text, place, Type::new(13., 600., color).side(side));
            }
            TextEditor {
                binding, language, ..
            } => {
                let text = self.setting(binding).as_str().unwrap_or_default();
                paper(ink, place, text, language.multiline_preview());
            }
            Number(c) | Integer(c) if c.standalone => match &c.face {
                Some(face) if self.reading.live => surface::drawing(ink, face, place, opacity),
                _ => {
                    let window = Area::new(place.x, place.y + place.h / 2. - 21., place.w, 42.);
                    let style = Type::new(22., 600., 0xf1f4fa).side(Side::Right);
                    glass(ink, window, 8.);
                    ink.label(&self.number(c), window.inset(9.), style);
                }
            },
            Number(c) | Integer(c) | Slider(c) => {
                if let Some(range) = item.integer_keys.clone() {
                    let now = self.setting(&c.binding).as_i64();
                    let count = range.clone().count().max(1) as f32;
                    let each = field.w / count;
                    ink.rect(field, 4., 0xe6e2d5);
                    ink.frame(field, 4., 1., 0x2c3134);
                    for (i, n) in range.enumerate() {
                        let key = Area::new(field.x + i as f32 * each, field.y, each, field.h);
                        let style = Type::new(13., 600., INK).side(Side::Middle);
                        if now == Some(n) {
                            ink.frame(key, 4., 2., 0xeb9d33);
                        }
                        ink.label(&n.to_string(), key, style);
                    }
                } else {
                    entry(ink, field, &self.number(c), opacity);
                }
                if let Slider(c) = widget {
                    let range = c.min.zip(c.max).filter(|(min, max)| max > min);
                    let now = self.setting(&c.binding).as_f64();
                    let share = range
                        .zip(now)
                        .map(|((min, max), n)| (n - min) / (max - min));
                    let y = field.bottom() + layout::GAP + 5.;
                    let slot = Area::new(place.x + 6., y, place.w - 12., 8.);
                    pill(ink, slot, ramp(0x0a1011, 0x444e50));
                    if let Some(share) = share {
                        let share = share.clamp(0., 1.) as f32;
                        pill(
                            ink,
                            Area {
                                w: slot.w * share,
                                ..slot
                            },
                            MINT,
                        );
                        cap(ink, slot.x + slot.w * share, y + 4., 0.6, IVORY);
                    }
                }
            }
            VectorEditor { control, .. } => {
                let values = self.setting(&control.binding).as_array();
                let left = item
                    .label_width
                    .map_or(0., |w| f32::from(w) + layout::TIGHT_GAP);
                let first = usize::from(control.resizable);
                for (i, value) in values.into_iter().flatten().take(64).enumerate() {
                    let y = place.y + (i + first) as f32 * (layout::CONTROL_HEIGHT + layout::GAP);
                    if y > place.bottom() {
                        break;
                    }
                    let color = *AXES.get(i).unwrap_or(&LEGEND);
                    let name = Area::new(place.x, y, left, 28.);
                    let style = Type::new(layout::LEGEND_SIZE, 600., color);
                    ink.label(&layout::component_name(i), name, style);
                    let window = Area::new(place.x + left, y, place.w - left, 28.);
                    entry(ink, window, &written(value).unwrap_or_default(), opacity);
                }
            }
            AngleEditor(c) => {
                let angle = direction_angle(self.setting(&c.binding));
                let text = angle.map(|a| format!("{}°", number_text(a.to_degrees().round())));
                entry(ink, field, &text.unwrap_or_else(|| "—".into()), opacity);
            }
            Length(c) => {
                let count = self.setting(&c.binding).as_array().map_or(0, Vec::len);
                entry(ink, field, &count.to_string(), opacity);
            }
            Item { binding, index, .. } => {
                let text = self.setting(binding).pointer(index).and_then(written);
                entry(ink, field, &text.unwrap_or_default(), opacity);
            }
            Channel { key, index, .. } => {
                let value = if self.reading.live {
                    let output = self.reading.display.output.get(key);
                    output.unwrap_or_else(|| self.setting(key))
                } else {
                    self.setting(key)
                };
                let text = value.get(*index).and_then(written);
                register(
                    ink,
                    field,
                    &text.unwrap_or_else(|| "—".into()),
                    Side::Right,
                    opacity,
                );
            }
            LabelValue { value, .. } => {
                let text = if self.reading.live { value } else { "—" };
                register(ink, field, text, Side::Right, opacity);
            }
            Readout { source, unit, .. } => {
                let text = self.reading.text(source);
                let text = text.map_or_else(|| "—".into(), |text| format!("{text}{unit}"));
                register(ink, field, &text, Side::Right, opacity);
            }
            Weight { binding, name, .. } => {
                let value = self.setting(binding).get(name).and_then(written);
                entry(ink, field, &value.unwrap_or_else(|| "1".into()), opacity);
            }
            Weights { inputs, .. } => {
                for i in 0..inputs.len() {
                    let row = Area::new(place.x, place.y + i as f32 * ROW, place.w, ROW);
                    fader(ink, row, 1. / inputs.len() as f32, IVORY);
                }
            }
            Vector { source, .. } => {
                ink.rect(place, 8., 0x14181f);
                let value = source.read(self.reading.display, self.reading.config);
                let values: Vec<f64> = match value {
                    Value::Array(items) => {
                        items.iter().filter_map(Value::as_f64).take(64).collect()
                    }
                    other => other.as_f64().into_iter().collect(),
                };
                if !self.reading.live || values.is_empty() {
                    return;
                }
                let most = values.iter().map(|v| v.abs()).fold(1., f64::max);
                let inner = place.inset(8.);
                let each = inner.w / values.len() as f32;
                for (i, v) in values.iter().enumerate() {
                    let height = (v.abs() / most) as f32 * inner.h;
                    let x = inner.x + i as f32 * each;
                    let bar = Area::new(x, inner.bottom() - height, (each * 0.75).max(1.), height);
                    ink.rect(bar, 2., if *v < 0. { 0xe79385 } else { 0x80b7ec });
                }
            }
        }
    }

    fn wheel(&self, ink: &mut Ink, control: &Control, place: Area) {
        const WHEEL: f32 = 188.;
        let value = self.setting(&control.binding);
        let Some(color) = rgb_values(value) else {
            return register(ink, place, "—", Side::Middle, 1.);
        };
        let hsv = Hsv::from_rgb(color);
        let (x, y) = (place.x + WHEEL / 2., place.y + WHEEL / 2.);
        ink.shadow(
            Area::new(place.x, place.y + 2., WHEEL, WHEEL),
            WHEEL / 2.,
            2.,
            rgba(0x00000070),
        );
        ink.disk(x, y, WHEEL / 2., ramp(0x43474a, 0xffffff));
        ink.disk(x, y, WHEEL / 2. - 2., ramp(0x676f72, 0x292c2d));
        ink.disk(x, y, WHEEL / 2. - 3.5, ramp(0x3f4548, 0x202426));
        ink.disk(x, y, 79., 0x0b1012);
        ink.wheel(x, y, 78.);
        let (dx, dy) = hsv.marker();
        let (sx, sy) = (x + dx * 78., y + dy * 78.);
        ink.disk(sx, sy + 1.5, 10., rgba(0x030507a0));
        ink.disk(sx, sy, 8.5, ramp(0xffffff, 0x83898a));
        ink.disk(sx, sy, 6.5, 0x111717);
        ink.disk(sx, sy, 5., packed(color));
        let left = place.x + WHEEL + 9.;
        let strip = Area::new(left + 35., place.y + 14., 16., WHEEL - 28.);
        ink.rect(strip, 4., 0x0c1013);
        let top = gpui::rgb(packed(Hsv { value: 1., ..hsv }.rgb()));
        ink.rect(strip.inset(2.), 2., Fill::Ramp(top, gpui::rgb(0), 180.));
        let slot = Area::new(left + 13., place.y + 16., 6., WHEEL - 32.);
        pill(ink, slot, ramp(0x0b1011, 0x353c3e));
        let at = slot.y + slot.h * (1. - hsv.value as f32);
        let grip = Area::new(left + 1., at - 13., 30., 26.);
        ink.shadow(grip.moved(0., 3.), 3.5, 3., rgba(0x00000088));
        ink.rect(grip, 3.5, ramp(0x545b5d, 0x15191b));
        ink.rect(Area::new(grip.x, at - 2., grip.w, 4.), 0., IVORY);
        let bar = Area::new(place.x, place.y + WHEEL + 9., place.w, 36.);
        glass(ink, bar, 4.);
        let code = Area::new(bar.right() - 114., bar.y, 110., bar.h);
        let swatch = Area::new(bar.x + 2., bar.y + 2., bar.w - 120., bar.h - 4.);
        ink.rect(swatch, 3., packed(color));
        let style = Type::new(14., 500., 0xf1f4fa).side(Side::Middle);
        ink.label(&hex_color(packed(color), None), code, style);
    }
}

fn glass(ink: &mut Ink, area: Area, radius: f32) {
    ink.rect(area.moved(0., 1.), radius, rgba(0xffffffb0));
    ink.rect(area, radius, ramp(0x101a1e, 0x243537));
    ink.frame(area, radius, 1., 0x101718);
}

fn register(ink: &mut Ink, area: Area, text: &str, side: Side, opacity: f32) {
    glass(ink, area, 4.);
    let mut style = Type::new(13., 600., MINT).side(side);
    style.color.a = opacity;
    let room = Area::new(area.x + 6., area.y, area.w - 12., area.h);
    ink.label(text, room, style);
}

fn entry(ink: &mut Ink, area: Area, text: &str, opacity: f32) {
    ink.rect(area, 4., ramp(0xe6e4cf, 0xf9f8e9));
    ink.frame(area, 4., 1., 0x898f8c);
    let mut style = Type::new(13., 500., INK).side(Side::Right);
    style.color.a = opacity;
    let room = Area::new(area.x + 8., area.y, area.w - 16., area.h);
    ink.label(text, room, style);
}

fn paper(ink: &mut Ink, area: Area, text: &str, lines: bool) {
    let page = if lines {
        area
    } else {
        Area::new(area.x, area.y + 22., area.w, area.h - 22.)
    };
    ink.rect(page, 5., ramp(0xe6e4cf, 0xf9f8e9));
    ink.frame(page, 5., 1., 0x898f8c);
    let before = ink.within(page.inset(4.));
    let pitch = layout::PREVIEW_LINE_HEIGHT;
    let rows = if lines { layout::PREVIEW_ROWS } else { 1 };
    if lines {
        for i in 1..=rows {
            let y = page.y + layout::PREVIEW_PADDING + i as f32 * pitch;
            let rule = Area::new(page.x + 8., y, page.w - 16., 0.8);
            ink.rect(rule, 0., rgba(0x4d695a32));
        }
    }
    for (i, line) in text.lines().take(rows).enumerate() {
        let y = page.y + layout::PREVIEW_PADDING + i as f32 * pitch;
        let row = Area::new(page.x + 9., y, page.w - 18., pitch);
        ink.label(line, row, Type::new(13., 400., INK));
    }
    ink.clip(before);
}

fn fader(ink: &mut Ink, row: Area, share: f32, color: u32) {
    let bed = Area::new(row.x + 14., row.y + 20., row.w - 82., 6.);
    pill(ink, bed, ramp(0x090f11, 0x353c3e));
    for i in 0..=10 {
        let major = i % 5 == 0;
        let x = bed.x + bed.w * i as f32 / 10.;
        let (top, height) = if major { (9., 7.) } else { (12., 4.) };
        let tick = Area::new(x - 0.6, row.y + top, 1.2, height);
        ink.rect(tick, 0., 0x656d6f);
        ink.rect(tick.moved(0., 21.), 0., 0x656d6f);
    }
    cap(
        ink,
        bed.x + bed.w * share.clamp(0., 1.),
        bed.y + 3.,
        1.,
        color,
    );
}

fn cap(ink: &mut Ink, x: f32, y: f32, size: f32, color: u32) {
    let grip = Area::new(x - 13. * size, y - 15. * size, 26. * size, 30. * size);
    ink.shadow(grip.moved(0., 3. * size), 3.5, 3. * size, rgba(0x00000088));
    ink.rect(grip, 3.5 * size, ramp(0x545b5d, 0x15191b));
    let stripe = Area::new(x - 2. * size, grip.y, 4. * size, grip.h);
    ink.rect(stripe, 0., color);
}

fn jack(ink: &mut Ink, x: f32, y: f32, ring: Option<u32>, plugged: bool) {
    if let Some(ring) = ring {
        ink.disk(x, y, PORT_RADIUS + 0.5, ring);
    }
    ink.disk(x, y, cable::LIP, ramp(0x636a6e, 0x353b3f));
    ink.disk(x, y, 11.4, ramp(0xedf0ee, 0x8e9698));
    ink.disk(x, y, 7.6, 0x1b2327);
    if plugged {
        ink.disk(x, y, cable::CAP, ramp(0x182434, 0x0a101b));
        ink.disk(x, y, 9.4, ramp(0x8bbaf7, 0x285caa));
        ink.disk(x, y, 7.6, ramp(0x7d8893, 0x1a2229));
    }
}

pub fn inside(ink: &mut Ink, window: Area, plates: &[(Area, Option<u32>)], threads: &[[f32; 4]]) {
    ink.rect(window, 4., 0x1a2226);
    ink.frame(window, 4., 1., 0x0b0f11);
    let Some(all) = plates.iter().map(|(area, _)| *area).reduce(Area::union) else {
        return;
    };
    let room = window.inset(9.);
    let fit = (room.w / all.w).min(room.h / all.h).min(0.25);
    let x = |v: f32| window.x + window.w / 2. + (v - all.x - all.w / 2.) * fit;
    let y = |v: f32| window.y + window.h / 2. + (v - all.y - all.h / 2.) * fit;
    for &[ax, ay, bx, by] in threads {
        let mut path = resvg::tiny_skia::PathBuilder::new();
        let bend = ((x(bx) - x(ax)).abs() / 2.).max(4.);
        path.move_to(x(ax), y(ay));
        path.cubic_to(x(ax) + bend, y(ay), x(bx) - bend, y(by), x(bx), y(by));
        if let Some(path) = path.finish() {
            ink.line(&path, 0x71828a, 1.5, true);
        }
    }
    for (plate, band) in plates {
        let plate = Area::new(x(plate.x), y(plate.y), plate.w * fit, plate.h * fit);
        let radius = 2_f32.min(plate.w.min(plate.h) * 0.25);
        ink.rect(plate, radius, ramp(0xf0f1ee, 0xb3babb));
        if let Some(band) = band {
            let height = (plate.h * 0.28).clamp(1.8, 4.);
            let band_area = Area { h: height, ..plate };
            ink.plate(band_area, [radius, radius, 0., 0.], *band);
        }
    }
}

pub fn plain(spec: &Interface) -> Arc<Display> {
    use serde_json::json;
    let entry = |(key, value): (&String, &Value)| {
        Some(match value {
            Value::Array(items) if items.len() == 3 && rgb_like(items) => {
                json!({"type": "color", "source": {"kind": "config", "key": key}})
            }
            Value::String(text) if text.len() > 24 || text.contains('\n') => {
                json!({"type": "textEditor", "binding": key, "language": "text"})
            }
            Value::Number(_) => {
                json!({"type": "number", "binding": key, "label": key, "compact": true})
            }
            Value::String(_) | Value::Bool(_) => {
                json!({"type": "readout", "label": key, "source": {"kind": "config", "key": key}})
            }
            Value::Array(items)
                if (1..=4).contains(&items.len()) && items.iter().all(Value::is_number) =>
            {
                json!({"type": "vectorEditor", "binding": key})
            }
            _ => return None,
        })
    };
    let port = |side: &str, name: &String| json!({"type": "ports", side: name, "widget": {"type": "text", "text": name, "legend": true}});
    let mut widgets: Vec<_> = spec
        .outputs
        .keys()
        .map(|name| port("output", name))
        .collect();
    widgets.extend(spec.inputs.keys().map(|name| port("input", name)));
    widgets.extend(spec.config.iter().filter_map(entry).take(5));
    let widgets = widgets
        .into_iter()
        .filter_map(|w| serde_json::from_value(w).ok());
    Arc::new(Display {
        widgets: widgets.collect(),
        ..Display::default()
    })
}

fn rgb_like(items: &[Value]) -> bool {
    let unit = |v: &Value| v.as_f64().is_some_and(|v| (0. ..=1.).contains(&v));
    items.iter().all(unit) && items.iter().any(|v| v.is_f64())
}
