use super::*;

const WINDOW: f32 = 96.;
const PITCH: f32 = CONTROL_HEIGHT + GAP;

impl CardLayout {
    pub fn terminals(
        spec: &gemma::Interface,
        title: &str,
        window: bool,
        spare: Option<Spare<'_>>,
        print: &Print,
        width: &dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let spare_on = |input| usize::from(spare.is_some_and(|spare| spare.input == input));
        let counts = [
            spec.inputs.len() + spare_on(true),
            spec.outputs.len() + spare_on(false),
        ];
        let heading = width(title, Type::Title).min(px(MAX_CAPTION));
        let (legends, strips) = legends(spec, spare, print, None, width);
        let (legends, strips, body) = if window {
            (
                legends,
                strips,
                px(FIELD).max(heading - strips[0] - strips[1]),
            )
        } else {
            let names = spec.inputs.keys().chain(spec.outputs.keys());
            let widest = names
                .map(|name| width(name, Type::Port(print.size, print.weight)))
                .fold(heading.max(px(MIN_BODY)), Pixels::max)
                .min(px(MAX_CAPTION));
            let (legends, strips) = self::legends(spec, spare, print, Some(widest), width);
            (legends, strips, px(0.))
        };
        let rows = counts[0].max(counts[1]);
        let least = if window { WINDOW } else { 0. };
        let lines = (rows as f32 * PITCH - GAP).max(least);
        let size = size(
            body + px(2. * INSET) + strips[0] + strips[1],
            px(BODY_TOP + lines + BODY_MARGIN),
        );
        let mut ports = PortLayout::new(size.width.into(), counts[0], counts[1]);
        for (side, count) in [&mut ports.inputs, &mut ports.outputs]
            .into_iter()
            .zip(counts)
        {
            let top = if window {
                BODY_TOP + (lines - (count as f32 * PITCH - GAP)) * 0.5
            } else {
                BODY_TOP
            };
            for (row, slot) in side.iter_mut().enumerate() {
                *slot = Some(top + row as f32 * PITCH + CONTROL_HEIGHT * 0.5);
            }
        }
        let room = size.width - px(2. * INSET);
        let advance = |text: &str| width(text, Type::Title);
        Self {
            bounds: Bounds::new(Pos::default(), size),
            header: Bounds::new(Pos::default(), gpui::size(size.width, px(HEADER))),
            short_title: (advance(title) > room).then(|| ellipsize(title, room, advance)),
            ports,
            hidden: HashSet::new(),
            placed: HashSet::new(),
            widgets: vec![],
            colors: vec![],
            text_fields: vec![],
            legends,
            strips,
            print: *print,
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
        let (left, right) = (self.inner(true), self.inner(false));
        let height = self.bounds.size.height - px(BODY_TOP + BODY_MARGIN);
        let width = self.bounds.size.width - left - right;
        Bounds::new(point(left, px(BODY_TOP)), size(width, height))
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

    fn card(
        spec: &gemma::Interface,
        title: &str,
        window: bool,
        spare: Option<Spare>,
    ) -> CardLayout {
        CardLayout::terminals(spec, title, window, spare, &Print::default(), &advance)
    }

    #[test]
    fn every_jack_is_level_with_its_legend_and_clear_of_the_next_one() {
        let spec = spec(&["rate", "noise depth", "color"], &["speed"]);
        let card = card(&spec, "Wobble", true, None);
        assert_eq!(card.legends.len(), 4);
        for legend in &card.legends {
            let jack = card.ports.offset(legend.input, legend.index);
            let bounds = card.legend_bounds(legend);
            assert_eq!(jack.y, bounds.center().y);
            assert!(card.bounds.contains(&jack));
            assert!(!card.window().intersects(&bounds));
            assert!(!legend.clipped);
        }
        let rows = card.ports.inputs.iter().flatten();
        let steps = rows.clone().skip(1).zip(rows);
        assert!(steps.into_iter().all(|(b, a)| b - a >= 2. * PORT_RADIUS));
        let last = card.ports.offset(true, 2).y + px(PORT_RADIUS);
        assert!(last <= card.bounds.bottom() - px(BODY_MARGIN));
    }

    #[test]
    fn long_names_keep_to_their_strip() {
        let long = "a name that goes on and on until it is far too long for a card";
        for (input, output) in [(long, long), ("x", long), (long, "x")] {
            let spec = spec(&[input], &[output]);
            let card = card(&spec, long, true, None);
            let print = Print::default();
            for legend in &card.legends {
                let bounds = card.legend_bounds(legend);
                for line in &legend.lines {
                    let width = advance(line, Type::Port(print.size, print.weight));
                    assert!(width <= bounds.size.width);
                }
                assert!(bounds.size.height <= px(2. * PORT_RADIUS));
                let name = if legend.input { input } else { output };
                assert_eq!(legend.clipped, name == long);
            }
            let title = advance(card.short_title.as_ref().unwrap(), Type::Title);
            assert!(title <= card.bounds.size.width - px(2. * INSET));
        }
    }

    #[test]
    fn a_spare_row_follows_the_ports_on_its_side() {
        let caption = "Add output";
        for n in 0..3 {
            let names = &["a", "b"][..n];
            let spare = Some(Spare {
                input: true,
                caption,
            });
            let card = card(&spec(names, &[]), "Outputs", false, spare);
            assert_eq!(card.ports.inputs.len(), names.len() + 1);
            assert!(card.ports.outputs.is_empty());
            let jack = card.ports.offset(true, names.len());
            assert_eq!(card.legends.last().unwrap().lines, [caption]);
            assert!(jack.y + px(PORT_RADIUS) <= card.bounds.bottom() - px(BODY_MARGIN));
        }
    }

    #[test]
    fn a_group_without_ports_is_just_its_window() {
        let card = card(&spec(&[], &[]), "Notes", true, None);
        assert_eq!(
            card.window().bottom() + px(BODY_MARGIN),
            card.bounds.bottom()
        );
        assert_eq!(card.window().size.width, px(FIELD));
    }
}
