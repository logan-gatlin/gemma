use super::surface::Surface;
use super::widget::{Card, Language, LongText, single_line};
use super::*;

mod legends;
mod plate;
#[cfg(test)]
mod relationships;
mod shorten;
mod sockets;
mod terminals;

#[cfg(not(target_family = "wasm"))]
mod typography;
pub(super) use legends::{Legend, PRINT, SIGN_GAP, Spare};
use legends::{feet, legends};
pub(super) use plate::{Anchor, Asked, Found, Holds, Port, Pushes, Shows, Slot, What};
pub(super) use shorten::ellipsize;
use shorten::short_title;
use sockets::Span;
pub(super) use terminals::Door;
#[cfg(not(target_family = "wasm"))]
pub(super) use typography::Typography;

use gemma::ui_metrics::SECTION_GAP;
pub(super) use gemma::ui_metrics::{FIELD, GAP, PORT_STEP, TIGHT_GAP};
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
    pub parts: Vec<(String, Bounds<Pixels>)>,
    pub layers: Vec<plate::Layers>,
    pub places: Vec<gpui::Size<f32>>,
    pub ports: PortLayout,
    pub pieces: Vec<Bounds<Pixels>>,
    pub text_fields: Vec<TextField>,
    pub legends: Vec<Legend>,
    pub doors: Vec<gemma::Endpoint>,
    pending: Option<(Card, PortLayout)>,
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

const MAX_TITLE: f32 = 318.;

pub(super) fn piece(surface: &Surface, own: Option<gpui::Size<Pixels>>) -> Option<Bounds<Pixels>> {
    let extent = if surface.width <= 0. {
        own?
    } else {
        size(px(surface.width), px(surface.height))
    };
    Some(Bounds::new(Pos::default(), extent))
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
    pub fn new(spec: &gemma::Interface, shown: Option<&Card>) -> Self {
        Self::measured(spec, shown, "", &|_, _| px(0.))
    }

    pub fn measured<'a>(
        spec: &'a gemma::Interface,
        shown: Option<&Card>,
        title: &str,
        width: &'a dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let Some(shown) = shown else {
            return Self::terminals(spec, title, Some(size(px(MIN_BODY), px(0.))), None, width);
        };
        let mut legends = legends(spec, None, width);
        let feet = feet(&legends);
        let names = spec.inputs.keys().enumerate();
        let absent = names.filter(|(_, name)| spec.vacant.contains(*name) && !shown.holds(name));
        let absent: Vec<_> = absent.map(|(index, _)| index).collect();
        legends.retain(|legend| !legend.input || !absent.contains(&legend.index));
        let ports = PortLayout::new(0., feet).without(absent);
        let mut text_fields = vec![];
        shown.visit(&mut |part| text_fields.extend(part.words.iter().map(TextField::from)));
        let mut card = Self {
            bounds: Bounds::default(),
            header: Bounds::default(),
            corner: shown.root.corner(),
            own: true,
            empty: false,
            short_title: None,
            title: title.to_owned(),
            places: vec![],
            riders: HashMap::new(),
            pushes: Pushes::default(),
            parts: vec![],
            layers: vec![],
            pending: Some((shown.clone(), ports.clone())),
            ports,
            pieces: vec![],
            text_fields,
            legends,
            doors: vec![],
        };
        card.cut_to(size(px(FALLBACK_WIDTH), px(FALLBACK_WIDTH)));
        card.ports.put_rest(card.bounds.size);
        card
    }

    fn cut_to(&mut self, size: gpui::Size<Pixels>) {
        let whole = Bounds::new(Pos::default(), size);
        (self.bounds, self.header) = (whole, whole);
    }

    pub fn keep_size(&mut self, old: Option<&Self>) {
        if let Some(old) = old.filter(|old| self.own && old.own) {
            self.cut_to(old.bounds.size);
            self.parts.clone_from(&old.parts);
            self.layers.clone_from(&old.layers);
        }
    }

    pub fn needs_measurement(&self) -> bool {
        self.pending.is_some()
    }

    pub fn resolve_nested(
        &mut self,
        spec: &gemma::Interface,
        width: &dyn Fn(&str, Type) -> Pixels,
        mut measure: impl FnMut(Asked<'_>) -> Found,
    ) -> bool {
        let Some((card, original)) = self.pending.take() else {
            return false;
        };
        self.ports = original;
        self.settle(
            spec,
            [Some(&card.root), card.face.as_deref()],
            width,
            &mut measure,
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_clipped_layer_stops_before_the_next_control() {
        let clip = json!({"overflow":{"x":"Hidden","y":"Hidden"}});
        let shown: Card = serde_json::from_value(json!({"root":{"children":[
            {"style":clip,"children":[{"style":clip,"children":[{"part":"a"}]}]},
            {"part":"b","style":{"size":{"width":"100px","height":"60px"}}}
        ]}}))
        .unwrap();
        let spec = gemma::Interface::default();
        let mut card = CardLayout::new(&spec, Some(&shown));
        let rect = |left, width| Bounds::new(point(px(left), px(0.)), size(px(width), px(60.)));
        card.resolve_nested(&spec, &|_, _| px(0.), |_| Found {
            size: size(px(210.), px(60.)),
            rects: HashMap::from([
                (".0".into(), rect(0., 100.)),
                (".0.0".into(), rect(20., 140.)),
                (".0.0.0".into(), rect(0., 180.)),
                (".1".into(), rect(107., 100.)),
            ]),
        });
        assert_eq!(card.parts[0].1, rect(20., 80.));
        assert_eq!(
            card.layers,
            [vec![(
                0,
                [20., 0., 80., 60.],
                Some(plate::Crop {
                    full: [0., 0., 180., 60.],
                    rounds: vec![]
                })
            )]]
        );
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
        let shown: Card = serde_json::from_value(json!({
            "root":{"children":rings}, "face":{"holds":"face", "children":rows}
        }))
        .unwrap();
        let mut card = CardLayout::new(&spec, Some(&shown));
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
}
