use super::surface::Surface;
use super::widget::{Card, Language, LongText, Paper, single_line};
use super::*;

mod bays;
pub(super) use bays::Bay;
pub use bays::{Mount, MountMode};
mod legends;
mod plate;
#[cfg(test)]
mod relationships;
mod shorten;
mod slid;
mod sockets;
mod survey;
mod terminals;

#[cfg(not(target_family = "wasm"))]
mod typography;
pub(super) use legends::{Legend, PRINT, SIGN_GAP, Spare};
use legends::{feet, legends};
pub(super) use plate::{Anchor, Asked, Found, Holds, Port, Pushes, Ride, Shows, Slot, What};
use shorten::short_title;
pub(super) use shorten::{Caption, caption, ellipsize};
pub(super) use slid::{Lean, Strip};
use sockets::Span;
pub(super) use survey::{Kept, Survey};
pub(super) use terminals::{Door, ENVELOPE, FIRST_TAG};
#[cfg(not(target_family = "wasm"))]
pub(super) use typography::Typography;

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
    pub bays: Vec<Bay>,
    pub hidden_ports: Vec<(Socket, Berth)>,
    pub bounds: Bounds<Pixels>,
    pub header: Bounds<Pixels>,
    pub named: Option<Bounds<Pixels>>,
    pub corner: f32,
    pub own: bool,
    pub empty: bool,
    pub short_title: Option<String>,
    pub title: String,
    pub riders: HashMap<String, Ride>,
    pub pushes: Pushes,
    pub leans: HashMap<String, Lean>,
    strips: Vec<Strip>,
    names: [Vec<String>; 2],
    pub places: Vec<gpui::Size<f32>>,
    pub ports: PortLayout,
    pub pieces: Vec<Bounds<Pixels>>,
    pub text_fields: Vec<TextField>,
    pub legends: Vec<Legend>,
    pub doors: Vec<gemma::Endpoint>,
    opening: Pixels,
    pending: Option<(Card, PortLayout)>,
    pub survey: Option<Arc<Survey>>,
}

impl From<&LongText> for TextField {
    fn from(sheet: &LongText) -> Self {
        Self {
            key: sheet.binding.clone(),
            name: sheet.label.as_ref().unwrap_or(&sheet.binding).clone(),
            language: sheet.language,
            paper: sheet.paper(),
            help: sheet.help.clone(),
        }
    }
}

#[derive(Clone)]
pub(super) struct TextField {
    pub key: String,
    pub name: String,
    pub language: Language,
    pub paper: Option<Paper>,
    pub help: Vec<(String, String)>,
}

const MAX_TITLE: f32 = 318.;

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
        let mut text_fields = vec![];
        let mut labels = HashMap::new();
        shown.visit(&mut |part| {
            text_fields.extend(part.words.iter().map(TextField::from));
            for anchor in &part.anchors {
                if let Some(label) = &anchor.label {
                    for (input, port) in [(true, &anchor.input), (false, &anchor.output)] {
                        if let Some(i) = port.as_ref().and_then(|key| row_of(spec, key, input)) {
                            labels.insert((input, i), label.clone());
                        }
                    }
                }
            }
        });
        let mut legends = legends(spec, None, labels, width);
        let feet = feet(&legends);
        let mut absent = vec![];
        let mut trailing = vec![];
        legends.retain(|legend| {
            let input = legend.input;
            let ports = if input { &spec.inputs } else { &spec.outputs };
            let name = ports
                .get_index(legend.index)
                .map(|(name, _)| name)
                .or_else(|| {
                    let group = legend.index.checked_sub(ports.len())?;
                    spec.groups.get_index(group).map(|(name, _)| name)
                });
            let Some(name) = name else {
                return true;
            };
            let hidden = shown.ports.hidden[usize::from(!input)].contains(name)
                || input && spec.vacant.contains(name) && !shown.holds(name);
            if hidden {
                absent.push((input, legend.index));
            } else if !input
                && !shown.ports.outlets.is_empty()
                && let Some(group) = spec.owner(false, name)
                && let Some(&count) = shown.ports.outlets.get(group)
                && let Ok(i) = name[group.len()..].parse::<usize>()
                && i >= count
            {
                trailing.push(legend.index);
            }
            !hidden
        });
        let mut ports = PortLayout::new(0., feet).rows(absent, trailing);
        ports.dimmed = shown
            .ports
            .dimmed
            .each_ref()
            .map(|side| side.iter().map(|name| (name.clone(), 1.)).collect());
        let mut card = Self {
            bays: Bay::of(shown, spec, width),
            hidden_ports: vec![],
            bounds: Bounds::default(),
            header: Bounds::default(),
            named: None,
            corner: shown.root.corner(),
            own: true,
            empty: false,
            short_title: None,
            title: title.to_owned(),
            places: vec![],
            riders: HashMap::new(),
            pushes: Pushes::default(),
            leans: HashMap::new(),
            strips: vec![],
            names: Default::default(),
            pending: Some((shown.clone(), ports.clone())),
            survey: None,
            ports,
            pieces: vec![],
            text_fields,
            legends,
            doors: vec![],
            opening: px(0.),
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
        let mut survey = Survey::begin(self, card.clone());
        let sides = [Some(&*card.root), card.face.as_deref()];
        self.settle(spec, sides, width, &mut |asked| {
            survey.find(asked, &mut measure)
        });
        self.survey = Some(Arc::new(survey));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_change_of_mode_fades_wired_ports_even_when_they_stay_put() {
        let number = json!({"type":"number"});
        let spec = serde_json::from_value(json!({
            "config":{}, "inputs":{"x":number}, "outputs":{"y":number}
        }))
        .unwrap();
        let mode = |dimmed| {
            let face =
                serde_json::from_value(json!({"root":{}, "ports":{"dimmed":dimmed}})).unwrap();
            let mut card = CardLayout::new(&spec, Some(&face));
            card.resolve_nested(&spec, &|_, _| px(0.), |_| Found {
                size: size(px(320.), px(160.)),
                rects: HashMap::new(),
            });
            card
        };
        let a = mode(json!([["x"], []]));
        let b = mode(json!([[], ["y"]]));
        assert!(!a.sits_like(&b));
        let showing = a.toward(&b, 0.25);
        assert_eq!(showing.ports.dim(true, "x"), 0.75);
        assert_eq!(showing.ports.dim(false, "y"), 0.25);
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
