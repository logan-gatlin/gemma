use super::*;

const WINDOW: f32 = 96.;
const PITCH: f32 = CONTROL_HEIGHT + GAP;
const BETWEEN: f32 = 14.;

pub(in crate::editor) struct Legend {
    pub input: bool,
    pub port: String,
    pub short: Option<String>,
    pub bounds: Bounds<Pixels>,
}

#[derive(Clone, Copy)]
pub(in crate::editor) struct Spare<'a> {
    pub input: bool,
    pub caption: &'a str,
}

fn share(line: Pixels, [left, right]: [Pixels; 2]) -> [Pixels; 2] {
    if left == px(0.) || right == px(0.) || left + right + px(BETWEEN) <= line {
        return [left.min(line), right.min(line)];
    }
    let room = line - px(BETWEEN);
    let least = left.min(right).min(room * 0.5);
    if left < right {
        [least, room - least]
    } else {
        [room - least, least]
    }
}

impl CardLayout {
    pub fn terminals(
        spec: &gemma::Interface,
        title: &str,
        window: bool,
        spare: Option<Spare<'_>>,
        width: &dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let sides = [&spec.inputs, &spec.outputs];
        let spare_on = |input| usize::from(spare.is_some_and(|spare| spare.input == input));
        let counts = [
            sides[0].len() + spare_on(true),
            sides[1].len() + spare_on(false),
        ];
        let rows = counts[0].max(counts[1]);
        let names = |row| sides.map(|side| side.get_index(row).map(|(name, _)| name));
        let natural = |row| {
            names(row).map(|name| name.map_or(px(0.), |name| width(name, Type::Legend).ceil()))
        };
        let line = |[left, right]: [Pixels; 2]| {
            let both = left > px(0.) && right > px(0.);
            left + right + px(if both { BETWEEN } else { 0. })
        };
        let caption = spare.map_or(px(0.), |spare| width(spare.caption, Type::Legend));
        let widest = (0..rows)
            .map(|row| line(natural(row)))
            .fold(caption.max(width(title, Type::Title)), Pixels::max)
            .min(px(MAX_CAPTION));
        let body = widest.ceil().max(px(if window { FIELD } else { MIN_BODY }));

        let mut top = BODY_TOP;
        if window {
            top += WINDOW + if rows > 0 { SECTION_GAP } else { 0. };
        }
        let lines = rows as f32 * PITCH - if rows > 0 { GAP } else { 0. };
        let size = size(body + px(2. * INSET), px(top + lines + BODY_MARGIN));
        let mut ports = PortLayout::new(size.width.into(), counts[0], counts[1]);
        let mut legends = Vec::new();
        for row in 0..rows {
            let y = top + row as f32 * PITCH;
            for (side, count) in [&mut ports.inputs, &mut ports.outputs]
                .into_iter()
                .zip(counts)
            {
                if row < count {
                    side[row] = Some(y + CONTROL_HEIGHT * 0.5);
                }
            }
            let widths = share(body, natural(row));
            for (i, (name, room)) in names(row).into_iter().zip(widths).enumerate() {
                let Some(name) = name else { continue };
                let input = i == 0;
                let left = px(INSET) + if input { px(0.) } else { body - room };
                let advance = |text: &str| width(text, Type::Legend);
                legends.push(Legend {
                    input,
                    port: name.clone(),
                    short: (advance(name) > room).then(|| ellipsize(name, room, advance)),
                    bounds: Bounds::new(point(left, px(y)), gpui::size(room, px(CONTROL_HEIGHT))),
                });
            }
        }
        let advance = |text: &str| width(text, Type::Title);
        Self {
            bounds: Bounds::new(Pos::default(), size),
            header: Bounds::new(Pos::default(), gpui::size(size.width, px(HEADER))),
            short_title: (advance(title) > body).then(|| ellipsize(title, body, advance)),
            ports,
            hidden: HashSet::new(),
            placed: HashSet::new(),
            widgets: vec![],
            colors: vec![],
            text_fields: vec![],
            legends,
            pending: vec![],
            original: None,
        }
    }

    pub fn has_spare(&self, spec: &gemma::Interface, input: bool) -> bool {
        if input {
            self.ports.inputs.len() > spec.inputs.len() + spec.variadic.len()
        } else {
            self.ports.outputs.len() > spec.outputs.len()
        }
    }

    pub fn window(&self) -> Bounds<Pixels> {
        let width = self.bounds.size.width - px(2. * INSET);
        Bounds::new(pos(INSET, BODY_TOP), size(width, px(WINDOW)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::Shape;

    fn spec(inputs: &[&str], outputs: &[&str]) -> gemma::Interface {
        let side = |names: &[&str]| {
            let ports = names.iter().map(|name| (name.to_string(), Shape::Number));
            ports.collect()
        };
        gemma::Interface {
            inputs: side(inputs),
            outputs: side(outputs),
            ..Default::default()
        }
    }

    fn advance(text: &str, role: Type) -> Pixels {
        let each = if matches!(role, Type::Title) { 9. } else { 7. };
        px(each * text.chars().count() as f32)
    }

    #[test]
    fn every_jack_is_level_with_its_legend_and_clear_of_the_next_one() {
        let spec = spec(&["rate", "depth", "color"], &["speed"]);
        let card = CardLayout::terminals(&spec, "Wobble", true, None, &advance);
        assert_eq!(card.legends.len(), 4);
        for legend in &card.legends {
            let side = if legend.input {
                &spec.inputs
            } else {
                &spec.outputs
            };
            let row = side.get_index_of(&legend.port).unwrap();
            let jack = card.ports.offset(legend.input, row);
            assert_eq!(jack.y, legend.bounds.center().y);
            assert!(card.bounds.contains(&jack));
            assert!(!card.window().intersects(&legend.bounds));
            assert_eq!(legend.short, None);
        }
        let rows = card.ports.inputs.iter().flatten();
        let steps = rows.clone().skip(1).zip(rows);
        assert!(steps.into_iter().all(|(b, a)| b - a >= 2. * PORT_RADIUS));
        let last = card.ports.offset(true, 2).y + px(PORT_RADIUS);
        assert!(last <= card.bounds.bottom() - px(BODY_MARGIN));
    }

    #[test]
    fn long_names_share_a_line_and_never_touch() {
        let long = "a name that goes on and on until it is far too long for a card";
        for (input, output) in [(long, long), ("x", long), (long, "x")] {
            let card =
                CardLayout::terminals(&spec(&[input], &[output]), long, true, None, &advance);
            let [left, right] = &card.legends[..] else {
                panic!("expected two legends");
            };
            assert!(left.bounds.right() + px(BETWEEN) <= right.bounds.left());
            assert!(left.bounds.left() >= px(INSET));
            assert!(right.bounds.right() <= card.bounds.right() - px(INSET));
            for legend in [left, right] {
                let shown = legend.short.as_ref().unwrap_or(&legend.port);
                assert!(advance(shown, Type::Legend) <= legend.bounds.size.width);
                assert_eq!(legend.short.is_some(), legend.port == long);
            }
            assert!(advance(card.short_title.as_ref().unwrap(), Type::Title) <= px(MAX_CAPTION));
        }
    }

    #[test]
    fn a_spare_row_follows_the_ports_on_its_side() {
        let caption = "Add output";
        for n in 0..3 {
            let names = ["a", "b"];
            let names = &names[..n.min(2)];
            let spare = Some(Spare {
                input: true,
                caption,
            });
            let card = CardLayout::terminals(&spec(names, &[]), "Outputs", false, spare, &advance);
            assert_eq!(card.ports.inputs.len(), names.len() + 1);
            assert!(card.ports.outputs.is_empty());
            let jack = card.ports.offset(true, names.len());
            assert!(
                card.legends
                    .iter()
                    .all(|legend| legend.bounds.bottom() < jack.y)
            );
            assert!(jack.y + px(PORT_RADIUS) <= card.bounds.bottom() - px(BODY_MARGIN));
        }
    }

    #[test]
    fn a_group_without_ports_is_just_its_window() {
        let card = CardLayout::terminals(&spec(&[], &[]), "Notes", true, None, &advance);
        assert_eq!(
            card.window().bottom() + px(BODY_MARGIN),
            card.bounds.bottom()
        );
        assert_eq!(card.window().size.width, px(FIELD));
    }
}
