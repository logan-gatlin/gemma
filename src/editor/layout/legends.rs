use super::*;
use gemma::ui_metrics::LEGEND;

pub(in crate::editor) struct Print {
    pub size: f32,
    pub tally: f32,
    pub line: f32,
    pub weight: f32,
    pub ink: u32,
    pub lit: u32,
    pub room: f32,
    pub fade: [f32; 2],
}

pub(in crate::editor) const PRINT: Print = Print {
    size: 10.5,
    tally: 9.,
    line: gemma::ui_metrics::PORT_LINE,
    weight: 500.,
    ink: LEGEND,
    lit: 0x105ea2,
    room: RAIL - FACE_INSET - 2.,
    fade: [0.2, 0.4],
};

impl Print {
    pub fn sign(&self) -> f32 {
        0.72 * self.tally
    }

    pub fn opacity(&self, scale: f32) -> f32 {
        let [none, full] = self.fade;
        ((scale - none) / (full - none).max(f32::EPSILON)).clamp(0., 1.)
    }
}

#[derive(Clone)]
pub(in crate::editor) struct Legend {
    pub input: bool,
    pub index: usize,
    pub lines: Vec<String>,
    pub clipped: bool,
}

#[derive(Clone, Copy)]
pub(in crate::editor) struct Spare<'a> {
    pub input: bool,
    pub caption: &'a str,
}

pub(in crate::editor) const SIGN_GAP: f32 = 2.;

fn halves(text: &str, width: impl Fn(&str) -> Pixels) -> Option<[&str; 2]> {
    let cuts = text.match_indices(char::is_whitespace);
    let halves = cuts.map(|(i, _)| [text[..i].trim(), text[i..].trim()]);
    let widest = |[a, b]: &[&str; 2]| width(a).max(width(b));
    halves
        .filter(|[_, tail]| !tail.chars().all(|c| c.is_ascii_digit()))
        .min_by(|a, b| widest(a).partial_cmp(&widest(b)).unwrap())
}

pub(super) fn legends(
    spec: &gemma::Interface,
    spare: Option<Spare<'_>>,
    mut labels: HashMap<(bool, usize), String>,
    width: &dyn Fn(&str, Type) -> Pixels,
) -> Vec<Legend> {
    let width = |text: &str| width(text, Type::Port);
    let room = px(PRINT.room);
    let sides = [true, false].map(|input| {
        let ports = if input { &spec.inputs } else { &spec.outputs };
        let names = ports
            .keys()
            .map(|name| single_line(spec.label(input, name)).trim().to_owned());
        let more = spec.groups.keys().filter(|_| input).map(|name| {
            let label = spec.label(true, name);
            let mut letters = label.chars();
            let first = letters.next().into_iter().flat_map(char::to_lowercase);
            format!("Add {}", first.chain(letters).collect::<String>())
        });
        let spare = spare.filter(|spare| spare.input == input);
        let texts = names
            .chain(more)
            .chain(spare.map(|spare| spare.caption.to_owned()));
        let legend = |(index, text): (usize, String)| {
            let text = labels
                .remove(&(input, index))
                .map_or(text, |s| single_line(&s).trim().to_owned());
            let parts = match halves(&text, width) {
                Some(pair) if width(&text) > room => pair.to_vec(),
                _ => vec![text.as_str()],
            };
            let clipped = parts.iter().any(|part| width(part) > room);
            let fit = |part: &str| {
                if width(part) > room {
                    ellipsize(part, room, width)
                } else {
                    part.to_owned()
                }
            };
            Legend {
                input,
                index,
                lines: parts.into_iter().map(fit).collect(),
                clipped,
            }
        };
        texts.enumerate().map(legend).collect::<Vec<_>>()
    });
    sides.into_iter().flatten().collect()
}

pub(super) fn feet(legends: &[Legend]) -> [Vec<f32>; 2] {
    [true, false].map(|input| {
        let side = legends.iter().filter(|legend| legend.input == input);
        side.map(|legend| PORT_RADIUS + PRINT.line * legend.lines.len() as f32 + GAP)
            .collect()
    })
}

impl CardLayout {
    pub fn rail(&self, input: bool) -> f32 {
        if self.ports.has_rail(input) {
            RAIL
        } else {
            BARE_RAIL
        }
    }

    pub fn inner(&self, input: bool) -> Pixels {
        px(self.rail(input) + GAP)
    }

    pub fn hub(&self, input: bool) -> f32 {
        PORT_INSET - (RAIL - self.rail(input)) * 0.5
    }

    pub fn legend_bounds(&self, legend: &Legend) -> Bounds<Pixels> {
        let jack = self.ports.offset(legend.input, legend.index);
        let size = size(px(PRINT.room), px(PRINT.line * legend.lines.len() as f32));
        Bounds::new(jack + point(size.width * -0.5, px(PORT_RADIUS - 0.5)), size)
    }
}
