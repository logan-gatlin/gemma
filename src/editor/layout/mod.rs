use super::surface::{Root, Surface};
use super::widget::{Align, Justify, Language, LongText, Packing, Widget, single_line};
use super::*;

mod legends;
mod plate;
#[cfg(test)]
mod relationships;
mod shorten;
mod sockets;
mod terminals;
mod tracks;
#[cfg(not(target_family = "wasm"))]
mod typography;
pub(super) use legends::{Legend, PRINT, SIGN_GAP, Spare};
use legends::{feet, legends};
pub(super) use plate::{Anchor, Asked, Found, Holds, Port, Pushes, Shows, Slot, What};
pub(super) use shorten::ellipsize;
use shorten::short_title;
use sockets::{Sockets, Span};
pub(super) use terminals::Door;
use tracks::{Flow, Role, Tracks};
#[cfg(not(target_family = "wasm"))]
pub(super) use typography::Typography;

use gemma::ui_metrics::SECTION_GAP;
pub(super) use gemma::ui_metrics::{CONTROL_HEIGHT, FIELD, GAP, PORT_STEP, TIGHT_GAP};
pub(super) const VALUE_PAD: f32 = 5.;
pub(super) const PREVIEW_ROWS: usize = 5;
pub(super) const PREVIEW_LINE_HEIGHT: f32 = 19.;
pub(super) const PREVIEW_PADDING: f32 = 8.;
pub(super) const PREVIEW_FOOTER: f32 = 18.;
pub(super) const SHEET_STACK: f32 = 7.;
const MIN_BODY: f32 = 116.;
pub(super) const CORNER: f32 = 16.;
pub(super) const FALLBACK_WIDTH: f32 = FIELD + 2. * (RAIL + GAP);

#[derive(Clone, Copy)]
pub(super) enum Type {
    Title,
    Port,
}

struct Measure<'a> {
    spec: &'a gemma::Interface,
    feet: &'a [Vec<f32>; 2],
}

#[derive(Clone)]
pub(super) struct CardLayout {
    pub bounds: Bounds<Pixels>,
    pub header: Bounds<Pixels>,
    pub corner: f32,
    pub own: bool,
    pub empty: bool,
    pub short_title: Option<String>,
    pub title: String,
    pub riders: HashMap<String, f32>,
    pub pushes: Pushes,
    pub parts: HashMap<String, Bounds<Pixels>>,
    pub places: Vec<gpui::Size<f32>>,
    pub ports: PortLayout,
    pub widgets: Vec<WidgetLayout>,
    pub text_fields: Vec<TextField>,
    pub legends: Vec<Legend>,
    pub doors: Vec<gemma::Endpoint>,
    pending: Vec<(Bounds<Pixels>, Root)>,
    face: Option<Root>,
    original: Option<PortLayout>,
}

impl From<&LongText> for TextField {
    fn from(sheet: &LongText) -> Self {
        Self {
            key: sheet.binding.clone(),
            name: sheet.label.as_ref().unwrap_or(&sheet.binding).clone(),
            language: sheet.language,
            help: sheet.help.clone(),
        }
    }
}

#[derive(Clone)]
pub(super) struct TextField {
    pub key: String,
    pub name: String,
    pub language: Language,
    pub help: Vec<(String, String)>,
}

#[derive(Clone)]
pub(super) struct WidgetLayout {
    pub bounds: Bounds<Pixels>,
    pub children: Vec<Self>,
    axis: Option<Pixels>,
    role: Role,
    stretch: bool,
    tracks: Option<Box<Tracks>>,
    sockets: Sockets,
}

impl WidgetLayout {
    fn leaf(width: f32, height: f32, stretch: bool, role: Role) -> Self {
        Self {
            bounds: Bounds::new(Pos::default(), size(px(width), px(height))),
            stretch,
            role,
            axis: None,
            tracks: None,
            children: vec![],
            sockets: Sockets::default(),
        }
    }

    fn set(bounds: Bounds<Pixels>) -> Self {
        Self {
            bounds,
            ..Self::leaf(0., 0., false, Role::Display)
        }
    }
}

const MAX_TITLE: f32 = 318.;

impl Measure<'_> {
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
                leaf(s.width, s.height, s.grow, role)
            }
            TextEditor(sheet) if sheet.language.multiline_preview() => {
                let style = &sheet.page;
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
            TextEditor(_) => display(FIELD, 56.),
            Card { .. } => leaf(FALLBACK_WIDTH, FALLBACK_WIDTH, false, Role::Display),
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

pub(super) fn piece(
    spec: &gemma::Interface,
    widget: &Widget,
    room: f32,
    own: Option<gpui::Size<Pixels>>,
) -> Option<WidgetLayout> {
    if matches!(widget, Widget::Surface(surface) if surface.width <= 0.) {
        let own = own?.map(|side| side * 1.02 + px(1.));
        return Some(WidgetLayout::set(Bounds::new(Pos::default(), own)));
    }
    let inputs = spec.inputs.len() + spec.groups.len();
    let feet = [inputs, spec.outputs.len()].map(|count| vec![0.; count]);
    let measure = Measure { spec, feet: &feet };
    let mut item = measure.widget(widget);
    let room = item.bounds.size.width.max(px(room));
    item.assign(room, Align::Center);
    item.place(&measure);
    item.bounds.origin = Pos::default();
    Some(item)
}

impl CardLayout {
    pub fn reserve_row(&mut self, y: Pixels) {
        self.bounds.size.height += px(PORT_STEP);
        let ports = &mut self.ports;
        for slot in ports.inputs.iter_mut().chain(&mut ports.outputs).flatten() {
            if px(*slot) >= y {
                *slot += PORT_STEP;
            }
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
        let mut legends = legends(spec, None, width);
        let feet = feet(&legends);
        let names = spec.inputs.keys().enumerate();
        let absent = names.filter(|(_, name)| {
            spec.vacant.contains(*name) && !widgets.iter().any(|widget| widget.holds(name))
        });
        let absent: Vec<_> = absent.map(|(index, _)| index).collect();
        legends.retain(|legend| !legend.input || !absent.contains(&legend.index));
        let ports = PortLayout::new(0., feet.clone()).without(absent);
        let measure = Measure { spec, feet: &feet };
        let mut group = measure.group(widgets, Flow::Column, Packing::default());
        let title_width = width(title, Type::Title).min(px(MAX_TITLE));
        let body_width = group.bounds.size.width.max(px(MIN_BODY)).max(title_width);
        group.stretch = true;
        group.assign(body_width, Align::Center);
        group.place(&measure);
        let short_title = short_title(title, body_width, width);
        let mut card = Self {
            bounds: Bounds::default(),
            header: Bounds::default(),
            corner: CORNER,
            own: false,
            empty: false,
            short_title,
            title: String::new(),
            places: vec![],
            riders: HashMap::new(),
            pushes: Pushes::default(),
            parts: HashMap::new(),
            ports,
            widgets: vec![],
            text_fields: vec![],
            legends,
            doors: vec![],
            pending: vec![],
            face: None,
            original: None,
        };
        if let [Widget::Card { root, face }] = widgets {
            card.title = title.to_owned();
            card.face.clone_from(face);
            card.corner = root.corner();
            card.own = true;
            for root in std::iter::once(root).chain(face) {
                root.visit(&mut |part| {
                    card.text_fields
                        .extend(part.words.iter().map(TextField::from));
                });
            }
            card.widgets = group.children;
            card.pending.push((Bounds::default(), root.clone()));
            card.original = Some(card.ports.clone());
            card.cut_to(card.widgets[0].bounds.size);
            card.ports.put_rest(card.bounds.size);
            return card;
        }
        let width = card.inner(true) + body_width + card.inner(false);
        card.ports.width = width.into();
        card.header.size = size(width, px(HEADER));
        let height = px(BODY_TOP + BODY_MARGIN) + group.bounds.size.height;
        card.bounds.size = size(width, height);
        let left = card.inner(true);
        for (widget, mut item) in widgets.iter().zip(group.children) {
            item.bounds.origin += point(left, px(BODY_TOP));
            card.arrange(widget, &item, Pos::default());
            card.widgets.push(item);
        }
        if !card.pending.is_empty() {
            card.original = Some(card.ports.clone());
        }
        card.finish_ports();
        card
    }

    fn cut_to(&mut self, size: gpui::Size<Pixels>) {
        let whole = Bounds::new(Pos::default(), size);
        (self.bounds, self.header) = (whole, whole);
        self.widgets[0].bounds = whole;
    }

    pub fn keep_size(&mut self, old: Option<&Self>) {
        if let Some(old) = old.filter(|old| self.own && old.own) {
            self.cut_to(old.bounds.size);
            self.parts.clone_from(&old.parts);
        }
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
        width: &dyn Fn(&str, Type) -> Pixels,
        mut measure: impl FnMut(Asked<'_>) -> Found,
    ) -> bool {
        let Some(original) = self.original.take() else {
            return false;
        };
        self.ports = original;
        for (rect, root) in std::mem::take(&mut self.pending) {
            if self.own {
                let face = self.face.take();
                self.settle(spec, [Some(&*root), face.as_deref()], width, &mut measure);
                return true;
            }
            let found = measure(Asked {
                root: &root,
                face: None,
                room: Some(rect.size),
                pushes: &Pushes::default(),
                title: ("", px(0.)),
                words: &|_| vec![],
            });
            for (input, index, y) in plate::anchored(spec, &root, "", &found) {
                let y = f32::from(rect.top()) + y.clamp(0., f32::from(rect.size.height));
                self.ports.wish(input, index, y);
            }
        }
        self.finish_ports();
        true
    }

    fn arrange(&mut self, widget: &Widget, item: &WidgetLayout, parent: Pos) {
        let origin = parent + item.bounds.origin;
        item.sockets.install(item, &mut self.ports, origin.y);
        match widget.content() {
            Widget::Surface(s) if s.root.has_ports() => {
                let bounds = Bounds::new(origin, item.bounds.size);
                self.pending.push((bounds, s.root.clone()));
            }
            Widget::TextEditor(sheet) => self.text_fields.push(sheet.into()),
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
    use serde_json::{Value, json};

    fn window() -> Value {
        json!({"type":"surface","width":212,"height":28,"grow":true,"root":{}})
    }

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
            .map(|k| (k.to_string(), json!({"type":"number"})))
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
                    let row = json!({"type":"ports", "ends":[{(side):key}], "widget":window()});
                    serde_json::from_value(row).unwrap()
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
            }
            assert!(!card.needs_measurement());
        }
    }

    #[test]
    fn one_loose_socket_does_not_break_a_dense_bank_of_mounted_sockets() {
        let inputs = (0..13)
            .map(|i| (format!("in{i}"), json!({"type":"number"})))
            .collect::<serde_json::Map<_, _>>();
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config":{}, "inputs":inputs, "outputs":{"out":{"type":"number"}},
        }))
        .unwrap();
        let widgets: Vec<Widget> = (0..12)
            .map(|i| {
                let row =
                    json!({"type":"ports", "ends":[{"input":format!("in{i}")}], "widget":window()});
                serde_json::from_value(row).unwrap()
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
            "config":{}, "inputs":{"a":{"type":"number"},"b":{"type":"number"},"c":{"type":"number"}}, "outputs":{}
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
        assert!(card.resolve_nested(&spec, &|_, _| px(0.), |asked| {
            let size = asked.room.unwrap();
            let rect = Bounds::new(Pos::default(), size);
            let rects = [(".0".to_owned(), rect)].into();
            Found { size, rects }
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
    fn low_parts_of_a_plate_move_apart_until_their_rings_have_room() {
        let number = json!({"type":"number"});
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config":{}, "inputs":{"a":number,"b":number,"c":number}, "outputs":{}
        }))
        .unwrap();
        let ring = |key: &str| {
            let port = json!({"name":key,"input":true,"toward":"left"});
            json!({"rides":true,"children":[{"port":port}]})
        };
        let row = |key: &str| json!({"holds":"row", "anchors":[{"input":key}]});
        let rings = ["a", "b", "c"].map(ring);
        let rows = json!([row("a"), {"holds":"column", "children":[row("b"), row("c")]}]);
        let widgets: Vec<Widget> = serde_json::from_value(json!([{
            "type":"card", "root":{"children":rings}, "face":{"holds":"face", "children":rows}
        }]))
        .unwrap();
        let mut card = CardLayout::new(&spec, &widgets);
        let mut centers = [px(0.); 3];
        card.resolve_nested(&spec, &|_, _| px(0.), |asked| {
            let square =
                |top: f32, side: f32| Bounds::new(point(px(0.), px(top)), size(px(side), px(side)));
            let mut top = BODY_TOP;
            let mut rects = HashMap::new();
            for (i, path) in ["~.0", "~.1.0", "~.1.1"].into_iter().enumerate() {
                if i == 1 {
                    top += asked.pushes.get("~.1").copied().unwrap_or_default();
                }
                top += asked.pushes.get(path).copied().unwrap_or_default();
                let rect = square(top, 28.);
                centers[i] = rect.center().y;
                rects.insert(path.to_owned(), rect);
                rects.insert(format!(".{i}"), square(0., 40.));
                rects.insert(format!(".{i}.0"), square(0., 28.));
                top += 35.;
            }
            let size = size(px(300.), px(top));
            Found { size, rects }
        });
        let y = |i| card.ports.offset(true, i).y;
        assert_eq!([y(0), y(1), y(2)], centers);
        assert!(y(1) - y(0) >= px(PORT_STEP) && y(2) - y(1) >= px(PORT_STEP));
    }

    #[test]
    fn stacked_signal_traces_line_up_with_their_sockets() {
        let spec: gemma::Interface = serde_json::from_value(json!({
            "config": {}, "inputs": {"x":{"type":"boolean"}}, "outputs": {"y":{"type":"boolean"}}
        }))
        .unwrap();
        let widgets: Vec<Widget> = serde_json::from_value(json!([{
            "type":"ports", "ends":[{"input":"x", "at":0.25}, {"output":"y", "at":0.75}], "widget":{
                "type":"surface", "width":212, "height":96, "root":{}
            }
        }]))
        .unwrap();
        let card = CardLayout::new(&spec, &widgets);
        let top = card.widgets[0].bounds.top();
        assert_eq!(card.ports.offset(true, 0).y, top + px(24.));
        assert_eq!(card.ports.offset(false, 0).y, top + px(72.));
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
                    json!({"value":{"type":"boolean"}})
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
            window(),
            {"type":"ports","ends":[{"output":"out"}],"widget":{"type":"surface","width":116,"height":116,"root":{}}}
        ]));
        let dial = card.widgets[1].bounds;
        assert_eq!(dial.size, size(px(116.), px(116.)));
        assert_eq!(
            dial.left() - card.inner(true),
            card.bounds.right() - card.inner(false) - dial.right()
        );
        assert_eq!(
            card.ports.offset(false, 0),
            point(card.bounds.right() - px(PORT_INSET), dial.center().y)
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
        let wide = layout(json!([row, {"type":"row", "children":[window(), window()]}]));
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
                        {"type":"ports","ends":[{"output":"out"}],"widget":{"type":"surface","width":10,"height":10,"root":{}}}
                    ]}
                ]
            }, window()]));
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
                {"type":"ports","ends":[{"output":"out"}],"widget":{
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
    }

    #[test]
    fn nested_rows_and_columns_only_allocate_spare_width_to_growing_slots() {
        let card = layout(json!([
            {"type":"row","children":[
                {"type":"surface","width":50,"height":50,"grow":false,"root":{}},
                {"type":"column","children":[
                    {"type":"surface","width":45,"height":28,"grow":true,"root":{}},
                    {"type":"ports","ends":[{"output":"out"}],"widget":{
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
