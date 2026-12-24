use super::*;

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(in crate::editor) struct Print {
    pub size: f32,
    pub line: f32,
    pub weight: f32,
    pub ink: u32,
    pub lit: u32,
    pub gap: f32,
    pub room: f32,
    pub fade: [f32; 2],
}

impl Default for Print {
    fn default() -> Self {
        Self {
            size: 11.5,
            line: 13.,
            weight: 500.,
            ink: 0x424b50,
            lit: 0x105ea2,
            gap: 4.,
            room: 72.,
            fade: [0.2, 0.4],
        }
    }
}

impl Print {
    pub fn sign(&self) -> f32 {
        0.72 * self.size
    }

    pub fn opacity(&self, scale: f32) -> f32 {
        let [none, full] = self.fade;
        ((scale - none) / (full - none).max(f32::EPSILON)).clamp(0., 1.)
    }
}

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

pub(in crate::editor) const SIGN_GAP: f32 = 2.5;
const SHORT: Pixels = px(40.);

fn halves(text: &str, width: impl Fn(&str) -> Pixels) -> Option<([&str; 2], Pixels)> {
    if width(text) <= SHORT {
        return None;
    }
    let cuts = text.match_indices(char::is_whitespace);
    let halves = cuts.map(|(i, _)| [text[..i].trim(), text[i..].trim()]);
    halves
        .filter(|[_, tail]| !tail.chars().all(|c| c.is_ascii_digit()))
        .map(|pair| (pair, width(pair[0]).max(width(pair[1]))))
        .min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
}

pub(super) fn legends(
    spec: &gemma::Interface,
    spare: Option<Spare<'_>>,
    print: &Print,
    fixed: Option<Pixels>,
    width: &dyn Fn(&str, Type) -> Pixels,
) -> (Vec<Legend>, [Pixels; 2]) {
    let width = |text: &str| width(text, Type::Port(print.size, print.weight));
    let mut legends = vec![];
    let strips = [true, false].map(|input| {
        let ports = if input { &spec.inputs } else { &spec.outputs };
        let mut texts: Vec<String> = ports
            .keys()
            .map(|name| single_line(spec.label(input, name)).trim().to_owned())
            .collect();
        if input {
            let more = spec.variadic.keys().map(|name| {
                let label = spec.label(true, name);
                let mut letters = label.chars();
                let first = letters.next().into_iter().flat_map(char::to_lowercase);
                format!("Add {}", first.chain(letters).collect::<String>())
            });
            texts.extend(more);
        }
        texts.extend(
            spare
                .filter(|spare| spare.input == input)
                .map(|spare| spare.caption.to_owned()),
        );
        if texts.is_empty() {
            return px(0.);
        }
        let folded: Vec<_> = texts.iter().map(|text| halves(text, width)).collect();
        let narrow = |(text, folded): (&String, &Option<(_, Pixels)>)| {
            folded.map_or(px(f32::MAX), |(_, w)| w).min(width(text))
        };
        let strip = fixed.unwrap_or_else(|| {
            let widest = texts.iter().zip(&folded).map(narrow);
            let tally = px(print.sign() + SIGN_GAP - 0.5 * print.gap) + width("000");
            widest.fold(tally, Pixels::max).min(px(print.room))
        });
        for (index, (text, folded)) in texts.iter().zip(&folded).enumerate() {
            let parts = match folded {
                Some((pair, _)) if width(text) > strip => pair.to_vec(),
                _ => vec![text.as_str()],
            };
            let clipped = parts.iter().any(|part| width(part) > strip);
            let fit = |part: &str| {
                if width(part) > strip {
                    ellipsize(part, strip, width)
                } else {
                    part.to_owned()
                }
            };
            legends.push(Legend {
                input,
                index,
                lines: parts.into_iter().map(fit).collect(),
                clipped,
            });
        }
        let edge = port_inset(gemma::Housing::Panel) + PORT_RADIUS;
        strip + px(2. * print.gap - (PORT_DIVIDER - edge))
    });
    (legends, strips)
}

impl CardLayout {
    pub fn inner(&self, input: bool) -> Pixels {
        px(INSET) + self.strips[usize::from(!input)]
    }

    pub fn shown(&self) -> impl Iterator<Item = &Legend> {
        self.legends
            .iter()
            .filter(|legend| !self.hidden.contains(&(legend.input, legend.index)))
    }

    pub fn legend_bounds(&self, legend: &Legend) -> Bounds<Pixels> {
        let jack = self.ports.offset(legend.input, legend.index);
        let reach = px(PORT_RADIUS + self.print.gap);
        let groove = px(PORT_DIVIDER - self.print.gap) + self.strips[usize::from(!legend.input)];
        let (left, right) = if legend.input {
            (jack.x + reach, groove)
        } else {
            (self.bounds.size.width - groove, jack.x - reach)
        };
        let height = px(self.print.line * legend.lines.len() as f32);
        Bounds::new(
            point(left, jack.y - height * 0.5),
            size(right - left, height),
        )
    }

    pub fn grooves(&self) -> [Option<Pixels>; 2] {
        let body = self.bounds.size.width - self.inner(true) - self.inner(false);
        self.strips
            .map(|strip| (strip == px(0.) || body > px(0.)).then_some(px(PORT_DIVIDER) + strip))
    }
}
