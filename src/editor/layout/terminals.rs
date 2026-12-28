use super::*;

const WINDOW: gpui::Size<Pixels> = size(px(FIELD), px(96.));
const LEAST_ROW: f32 = 16.;
const AIR: f32 = 5.;

pub(in crate::editor) struct Door<'a> {
    pub input: &'a str,
    pub end: gemma::Endpoint,
    pub surface: &'a Surface,
}

impl CardLayout {
    pub fn group(
        spec: &gemma::Interface,
        title: &str,
        doors: Vec<Door<'_>>,
        width: &dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let mut card = Self::terminals(spec, title, Some(WINDOW), None, width);
        let outputs: Vec<_> = (0..card.ports.outputs.len()).collect();
        let column = card.ports.fill(false, &outputs, BODY_TOP) - BODY_TOP;
        if doors.is_empty() {
            card.opening = card.bounds.size.height - px(BODY_TOP + BODY_MARGIN);
            card.level_outputs();
            return card;
        }
        let taken = doors.iter().map(|door| door.surface.height + GAP);
        let taken = taken.sum::<f32>() - GAP + SECTION_GAP;
        let least = LEAST_ROW * outputs.len() as f32;
        card.opening = WINDOW.height.max(px(least.max(column - taken)));
        let last = outputs.last().map(|last| card.ports.foot(false, *last));
        let level = px(column - last.unwrap_or_default() + PORT_RADIUS + 2. * AIR);
        if level - card.opening <= px(PORT_STEP) {
            card.opening = card.opening.max(level);
        }
        let mut ports = PortLayout::new(card.bounds.size.width.into(), feet(&card.legends));
        let left = card.inner(true);
        let body = card.bounds.size.width - left - card.inner(false);
        let mut top = px(BODY_TOP) + card.opening;
        let mut bottom = px(0.);
        for door in doors {
            let Some(index) = row_of(spec, door.input, true) else {
                continue;
            };
            let height = px(door.surface.height);
            let gap = if card.doors.is_empty() {
                SECTION_GAP
            } else {
                GAP
            };
            let y = (top + px(gap) + height * 0.5).max(bottom + px(PORT_RADIUS));
            ports.wish(true, index, y.into());
            bottom = y + px(ports.foot(true, index));
            top = y + height * 0.5;
            card.pieces.push(Bounds::new(
                point(left, y - height * 0.5),
                size(body, height),
            ));
            card.doors.push(door.end);
        }
        card.ports = ports;
        card.level_outputs();
        let height = card.ports.finish(f32::from(top) + BODY_MARGIN);
        card.bounds.size.height = px(height);
        card
    }

    fn level_outputs(&mut self) {
        let height = self.window().size.height;
        let rows = self.rows(self.ports.outputs.len());
        let ports = &mut self.ports;
        let mut feet = (0..rows.len()).map(|index| ports.foot(false, index));
        if feet.all(|foot| rows[0].size.height >= px(PORT_RADIUS + foot)) {
            for (index, row) in rows.iter().enumerate() {
                ports.wish(false, index, row.center().y.into());
            }
        } else {
            let all: Vec<_> = (0..rows.len()).collect();
            let end = ports.fill(false, &all, BODY_TOP) - BODY_TOP;
            let last = end - ports.foot(false, rows.len() - 1) + PORT_RADIUS;
            let spare = (f32::from(height) - last) * 0.5;
            ports.fill(false, &all, BODY_TOP + spare.clamp(0., AIR));
        }
    }

    pub fn rows(&self, count: usize) -> Vec<Bounds<Pixels>> {
        let window = self.window();
        let height = window.size.height / count.max(1) as f32;
        let row = |index| {
            let top = window.top() + height * index as f32;
            Bounds::new(point(window.left(), top), size(window.size.width, height))
        };
        (0..count).map(row).collect()
    }

    pub fn level_rows(&self) -> Option<Vec<Bounds<Pixels>>> {
        let window = self.window();
        let ports = 0..self.ports.outputs.len();
        let ports: Vec<_> = ports.map(|i| self.ports.offset(false, i).y).collect();
        let edges = ports.iter();
        let edges = edges.map(|y| (*y - window.top()).min(window.bottom() - *y));
        let gaps = ports.windows(2).map(|pair| (pair[1] - pair[0]) * 0.5);
        let half = edges.chain(gaps).fold(window.size.height, Pixels::min);
        let row = |y: Pixels| {
            let corner = point(window.left(), y - half);
            Bounds::new(corner, size(window.size.width, half * 2.))
        };
        (half >= px(PORT_RADIUS - 1.)).then(|| ports.into_iter().map(row).collect())
    }

    pub fn lines(&self) -> impl Iterator<Item = (&gemma::Endpoint, &Bounds<Pixels>)> {
        self.doors.iter().zip(&self.pieces)
    }

    pub fn terminals(
        spec: &gemma::Interface,
        title: &str,
        window: Option<gpui::Size<Pixels>>,
        spare: Option<Spare<'_>>,
        width: &dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let legends = legends(spec, spare, width);
        let ports = PortLayout::new(0., feet(&legends));
        let mut card = Self {
            bounds: Bounds::default(),
            header: Bounds::default(),
            corner: CORNER,
            own: false,
            empty: false,
            short_title: None,
            ports,
            pieces: vec![],
            text_fields: vec![],
            legends,
            doors: vec![],
            opening: px(0.),
            pending: None,
            title: String::new(),
            riders: HashMap::new(),
            pushes: HashMap::new(),
            leans: HashMap::new(),
            strips: vec![],
            names: Default::default(),
            places: vec![],
        };
        let heading = width(title, Type::Title).min(px(MAX_TITLE));
        let least = window.unwrap_or_default();
        let body = heading.max(least.width);
        let all = [card.ports.inputs.len(), card.ports.outputs.len()].map(|n| (0..n).collect());
        let [inputs, outputs]: [Vec<usize>; 2] = all;
        let sides = [(true, inputs), (false, outputs)];
        let sides = sides.map(|(input, ports)| (card.ports.fill(input, &ports, 0.), input, ports));
        let lines = sides[0].0.max(sides[1].0).max(least.height.into());
        let size = size(
            card.inner(true) + body + card.inner(false),
            px(BODY_TOP + lines + BODY_MARGIN),
        );
        for (tall, input, ports) in sides {
            let spare = match window {
                Some(_) => (lines - tall) * 0.5,
                None => 0.,
            };
            card.ports.fill(input, &ports, BODY_TOP + spare);
        }
        card.ports.width = size.width.into();
        card.bounds.size = size;
        card.header.size = gpui::size(size.width, px(HEADER));
        card.short_title = short_title(title, body, width);
        card
    }

    pub fn has_spare(&self, spec: &gemma::Interface, input: bool) -> bool {
        if input {
            self.ports.inputs.len() > spec.inputs.len() + spec.groups.len()
        } else {
            self.ports.outputs.len() > spec.outputs.len()
        }
    }

    pub fn window(&self) -> Bounds<Pixels> {
        let (left, right) = (self.inner(true), self.inner(false));
        let height = if self.doors.is_empty() {
            self.bounds.size.height - px(BODY_TOP + BODY_MARGIN)
        } else {
            self.opening
        };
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
        CardLayout::terminals(spec, title, window.then_some(WINDOW), spare, &advance)
    }

    #[test]
    fn every_legend_stands_under_its_jack_and_clear_of_the_next_one() {
        let spec = spec(&["rate", "noise depth", "color"], &["speed"]);
        let card = card(&spec, "Wobble", true, None);
        assert_eq!(card.legends.len(), 4);
        for legend in &card.legends {
            let jack = card.ports.offset(legend.input, legend.index);
            let bounds = card.legend_bounds(legend);
            assert_eq!(jack.x, bounds.center().x);
            assert_eq!(jack.y + px(PORT_RADIUS - 0.5), bounds.top());
            assert!(bounds.bottom() < card.bounds.bottom());
            assert!(card.bounds.contains(&jack));
            assert!(!card.window().intersects(&bounds));
            assert!(!legend.clipped);
        }
        let rows = card.ports.inputs.iter().flatten();
        let steps = rows.clone().skip(1).zip(rows);
        assert!(steps.into_iter().all(|(b, a)| b - a >= PORT_STEP));
    }

    #[test]
    fn long_names_keep_to_their_strip() {
        let long = "a name that goes on and on until it is far too long for a card";
        for (input, output) in [(long, long), ("x", long), (long, "x")] {
            let spec = spec(&[input], &[output]);
            let card = card(&spec, long, true, None);
            for legend in &card.legends {
                let bounds = card.legend_bounds(legend);
                for line in &legend.lines {
                    let width = advance(line, Type::Port);
                    assert!(width <= bounds.size.width);
                }
                assert!(bounds.size.height <= px(2. * PORT_RADIUS));
                let name = if legend.input { input } else { output };
                assert_eq!(legend.clipped, name == long);
            }
            let title = advance(card.short_title.as_ref().unwrap(), Type::Title);
            assert!(title <= card.bounds.size.width - card.inner(true) - card.inner(false));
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
            assert_eq!(card.legends.last().unwrap().lines.join(" "), caption);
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
