use super::*;

pub(in crate::editor) const ENVELOPE: f32 = 418.;
pub(in crate::editor) const FIRST_TAG: f32 = 152.;
pub(in crate::editor) const MARGIN: f32 = 62.;
const FRONT: f32 = MARGIN + 22.;

pub(in crate::editor) struct Door<'a> {
    pub input: &'a str,
    pub end: gemma::Endpoint,
    pub surface: &'a Surface,
}

impl CardLayout {
    pub fn group(
        spec: &gemma::Interface,
        doors: Vec<Door<'_>>,
        width: &dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let mut card = Self::rails(spec, None, width);
        card.ports.width = ENVELOPE;
        card.bounds.size.width = px(ENVELOPE);
        let mut bottom = FIRST_TAG;
        let mut doors = doors.into_iter().peekable();
        for (input, count) in [(true, spec.inputs.len()), (false, spec.outputs.len())] {
            let mut y = FIRST_TAG;
            for index in 0..count {
                let door = input
                    .then(|| doors.next_if(|door| row_of(spec, door.input, true) == Some(index)))
                    .flatten();
                let high = door.as_ref().map_or(0., |d| d.surface.height);
                let extra = (high - (PORT_STEP - GAP)).max(0.) * 0.5;
                y += extra;
                card.ports.wish(input, index, y);
                if let Some(door) = door {
                    card.pieces.push(Bounds::new(
                        pos(MARGIN, y - high * 0.5),
                        size(px(door.surface.width), px(high)),
                    ));
                    card.doors.push(door.end);
                }
                bottom = bottom.max(y + extra);
                y += (PORT_RADIUS + card.ports.foot(input, index)).max(PORT_STEP) + extra;
            }
        }
        card.opening = px(bottom - FIRST_TAG + 64.);
        card.bounds.size.height = px(bottom + 98.);
        card.header = Bounds::new(pos(60., bottom + 28.), size(px(ENVELOPE - 120.), px(52.)));
        card
    }

    pub fn result_area(&self) -> Bounds<Pixels> {
        let strips = !self.doors.is_empty();
        let left = if strips { MARGIN + FIELD + GAP } else { FRONT };
        let right = ENVELOPE - MARGIN - if strips { -6. } else { 22. };
        Bounds::new(
            pos(left, FIRST_TAG - 32.),
            size(px(right - left), self.opening),
        )
    }

    pub fn picture_area(
        &self,
        picture: gpui::Size<Pixels>,
        rows: impl Iterator<Item = usize> + Clone,
        independent: bool,
    ) -> Bounds<Pixels> {
        let room = self.result_area();
        let gap = px(GAP);
        let bottom = self.header.top() - if independent { gap } else { px(0.) };
        let mut best = Bounds::default();
        let mut scale = 0.;
        let mut consider = |left, top, right, bottom| {
            let space: Bounds<Pixels> =
                Bounds::from_corners(point(left, top), point(right, bottom));
            let fit = (space.size.width / picture.width).min(space.size.height / picture.height);
            if fit > scale {
                best = space;
                scale = fit;
            }
        };
        let mut band = |left, top: Pixels, bottom: Pixels| {
            if top >= bottom {
                return;
            }
            let mut y = top;
            let half = px(PORT_STEP * 0.5 + TIGHT_GAP);
            for i in rows.clone() {
                let row = self.ports.offset(false, i).y;
                if row - half >= bottom {
                    break;
                }
                consider(left, y, room.right(), row - half);
                y = y.max(row + half);
            }
            consider(left, y, room.right(), bottom);
            let split = room.right() - room.size.width * 0.48 - gap;
            consider(left, top, split, bottom);
        };
        band(room.left(), room.top(), bottom);
        if !self.doors.is_empty() {
            let mut top = room.top();
            for (_, control) in self.lines() {
                band(px(FRONT), top, control.top() - gap);
                top = control.bottom() + gap;
            }
            band(px(FRONT), top, bottom);
        }
        best
    }

    pub fn lines(&self) -> impl Iterator<Item = (&gemma::Endpoint, &Bounds<Pixels>)> {
        self.doors.iter().zip(&self.pieces)
    }

    fn rails(
        spec: &gemma::Interface,
        spare: Option<Spare<'_>>,
        width: &dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let legends = legends(spec, spare, HashMap::new(), width);
        let ports = PortLayout::new(0., feet(&legends));
        Self {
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
            #[cfg(not(target_family = "wasm"))]
            bays: vec![],
            #[cfg(not(target_family = "wasm"))]
            hidden_ports: vec![],
            opening: px(0.),
            pending: None,
            title: String::new(),
            riders: HashMap::new(),
            pushes: HashMap::new(),
            leans: HashMap::new(),
            strips: vec![],
            names: Default::default(),
            places: vec![],
        }
    }

    pub fn terminals(
        spec: &gemma::Interface,
        title: &str,
        window: Option<gpui::Size<Pixels>>,
        spare: Option<Spare<'_>>,
        width: &dyn Fn(&str, Type) -> Pixels,
    ) -> Self {
        let mut card = Self::rails(spec, spare, width);
        title.clone_into(&mut card.title);
        if window.is_none() {
            let input = !card.ports.inputs.is_empty();
            let count = card.legends.len();
            let high = card.ports.fill(input, &(0..count).collect::<Vec<_>>(), 16.);
            card.ports.width = 88.;
            card.bounds.size = size(px(88.), px(high + 12.));
            return card;
        }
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
        if self.opening > px(0.) {
            let pad = pos(20., 10.);
            return Bounds::from_corners(pad, self.bounds.bottom_right() - pad);
        }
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

    #[test]
    fn every_legend_stands_under_its_jack_and_clear_of_the_next_one() {
        let spec = spec(&["rate", "noise depth", "color"], &["speed"]);
        let card = CardLayout::group(&spec, vec![], &advance);
        assert_eq!(card.legends.len(), 4);
        for legend in &card.legends {
            let jack = card.ports.offset(legend.input, legend.index);
            let bounds = card.legend_bounds(legend);
            assert_eq!(jack.x, bounds.center().x);
            assert_eq!(jack.y + px(PORT_RADIUS - 0.5), bounds.top());
            assert!(bounds.bottom() < card.bounds.bottom());
            assert!(card.bounds.contains(&jack));
            assert!(!card.result_area().intersects(&bounds));
            assert!(!legend.clipped);
        }
        let rows = card.ports.inputs.iter().flatten();
        let steps = rows.clone().skip(1).zip(rows);
        assert!(steps.into_iter().all(|(b, a)| b - a >= PORT_STEP));
    }

    #[test]
    fn a_square_picture_uses_the_full_height_beside_a_readout() {
        let spec = spec(&[], &["Points", "Code"]);
        let card = CardLayout::group(&spec, vec![], &advance);
        let area = card.picture_area(size(px(180.), px(180.)), [0].into_iter(), false);
        assert!(area.size.width >= area.size.height);
        assert_eq!(area.top(), card.result_area().top());
        assert_eq!(area.bottom(), card.header.top());
        assert!(area.right() + px(100.) <= card.result_area().right());
    }

    #[test]
    fn long_names_keep_to_their_strip() {
        let long = "a name that goes on and on until it is far too long for a card";
        for (input, output) in [(long, long), ("x", long), (long, "x")] {
            let spec = spec(&[input], &[output]);
            let card = CardLayout::group(&spec, vec![], &advance);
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
            let room = f32::from(card.header.size.width);
            let width = |s: &str, size: f32| s.chars().count() as f32 * size * 0.5;
            let title = caption(long, [33., 22.], [room; 3], width);
            assert!(title.clipped && title.lines.len() == 2);
            assert!(title.lines.iter().all(|s| width(s, title.size) <= room));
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
            let card = CardLayout::terminals(&spec(names, &[]), "Outputs", None, spare, &advance);
            assert_eq!(card.ports.inputs.len(), names.len() + 1);
            assert!(card.ports.outputs.is_empty());
            let jack = card.ports.offset(true, names.len());
            assert_eq!(card.legends.last().unwrap().lines.join(" "), caption);
            assert!(jack.y + px(PORT_RADIUS) <= card.bounds.bottom() - px(BODY_MARGIN));
        }
    }

    #[test]
    fn adding_ports_keeps_the_punched_holes_in_place() {
        let small = CardLayout::group(&spec(&["a"], &["x"]), vec![], &advance);
        let large = CardLayout::group(&spec(&["a", "b", "c"], &["x", "y"]), vec![], &advance);
        for input in [false, true] {
            assert_eq!(small.ports.offset(input, 0), large.ports.offset(input, 0));
        }
        assert!(large.header.top() > large.ports.offset(true, 2).y);
    }
}
