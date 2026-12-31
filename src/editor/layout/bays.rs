use super::*;
use gpui::Size;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MountMode {
    Slot,
    Box,
    Grip,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Mount {
    pub field: String,
    pub child: Option<String>,
    pub mode: MountMode,
}

#[derive(Clone, PartialEq)]
pub(in crate::editor) struct Bay {
    pub mount: Mount,
    pub room: Bounds<Pixels>,
    pub seat: Bounds<Pixels>,
    pub lanes: [Pixels; 2],
    pub scale: f32,
    pub rack: bool,
    pub index: usize,
    count: usize,
    minimum: Pixels,
}

fn span(w: f32, h: f32) -> Size<Pixels> {
    size(px(w), px(h))
}

impl Bay {
    pub(super) fn of(
        card: &Card,
        spec: &gemma::Interface,
        width: &dyn Fn(&str, Type) -> Pixels,
    ) -> Vec<Self> {
        let mut bays = vec![];
        card.visit(&mut |part| {
            let Some(mount) = &part.mount else { return };
            let slot = spec.slots.get(&mount.field);
            let rack = slot.is_some_and(|s| s.rack) && mount.mode == MountMode::Slot;
            let items = slot.map_or(&[][..], |s| s.items.as_slice());
            let index = items
                .iter()
                .position(|b| Some(&b.node) == mount.child.as_ref())
                .unwrap_or(items.len());
            let mut lanes = [px(58.); 2];
            let mut minimum = px(0.);
            if let Some(slot) = slot {
                for (lane, ports) in lanes.iter_mut().zip([&slot.offers, &slot.wants]) {
                    for name in ports.keys() {
                        *lane =
                            (*lane).max(width(&gemma::words::capital(name), Type::Port) + px(24.));
                    }
                    minimum =
                        minimum.max(px(75. + PORT_STEP * ports.len().saturating_sub(1) as f32));
                }
            }
            let mut bay = Self {
                mount: mount.clone(),
                room: Bounds::default(),
                seat: Bounds::default(),
                lanes,
                scale: 1.,
                rack,
                index,
                count: items.len(),
                minimum,
            };
            bay.resize(None, px(0.));
            bays.push(bay);
        });
        bays
    }

    fn resize(&mut self, child: Option<Size<Pixels>>, tallest: Pixels) {
        let (offset, room, face) = match self.mount.mode {
            MountMode::Grip => (pos(21., 13.), span(212., 69.), span(170., 35.)),
            MountMode::Box => {
                let face = child.unwrap_or(span(204., 110.));
                (Pos::default(), face, face)
            }
            MountMode::Slot if self.rack => {
                self.scale = 0.74;
                let face = child.map_or(span(156., 113.), |s| s.map(|v| v * self.scale));
                let left = if self.index == 0 { 19. } else { 26. };
                let right = if self.index == self.count { 19. } else { 26. };
                let y = if child.is_some() { 17. } else { 43. };
                let h = (tallest * self.scale + px(29.)).max(face.height + px(y + 12.));
                (
                    pos(left, y),
                    size(face.width + px(left + right), h.ceil()),
                    face,
                )
            }
            MountMode::Slot => {
                let [left, right] = self.lanes;
                let face = child.unwrap_or(span(204., 110.));
                let w = (left + face.width + right).max(px(372.));
                let h = face.height.max(self.minimum) + px(26.);
                (
                    point((w - face.width + left - right) * 0.5, px(13.)),
                    size(w, h),
                    face,
                )
            }
        };
        self.room.size = room;
        self.seat = Bounds::new(offset, face);
    }

    pub(super) fn place(&mut self, room: Bounds<Pixels>) {
        let offset = self.seat.origin - self.room.origin;
        self.room = room;
        if self.mount.mode == MountMode::Box {
            self.scale = (room.size.width / self.seat.size.width)
                .min(room.size.height / self.seat.size.height);
            self.seat = Bounds::centered_at(room.center(), self.seat.size.map(|v| v * self.scale));
        } else {
            self.seat.origin = room.origin + offset;
        }
    }
}

impl CardLayout {
    pub(in crate::editor) fn extend_rails(
        &mut self,
        graph: &gemma::Graph,
        parents: &HashMap<String, String>,
    ) {
        let children: Vec<_> = self
            .bays
            .iter()
            .filter(|bay| bay.mount.mode == MountMode::Grip)
            .filter_map(|bay| bay.mount.child.as_deref())
            .collect();
        if children.is_empty() {
            return;
        }
        self.hidden_ports.clear();
        for input in [true, false] {
            let names = &self.names[usize::from(!input)];
            let mut y = (0..names.len())
                .filter_map(|i| self.ports.seat(input, i))
                .map(|seat| seat.at.y)
                .fold(px(72.5 - PORT_STEP), Pixels::max);
            let x = if input {
                px(PORT_INSET)
            } else {
                self.bounds.size.width - px(PORT_INSET)
            };
            for wire in &graph.connections {
                let endpoint = if input { &wire.to } else { &wire.from };
                let mut chain = std::iter::successors(Some(&endpoint.node), |id| parents.get(*id));
                if !chain.any(|id| children.contains(&id.as_str())) {
                    continue;
                }
                if self
                    .hidden_ports
                    .iter()
                    .any(|(socket, _)| socket.input == input && socket.endpoint == *endpoint)
                {
                    continue;
                }
                y += px(PORT_STEP);
                let berth = Berth {
                    at: point(x, y),
                    way: Way::of(input),
                    bare: false,
                };
                self.hidden_ports.push((
                    Socket {
                        endpoint: endpoint.clone(),
                        input,
                    },
                    berth,
                ));
                self.bounds.size.height = self.bounds.size.height.max(y + px(39.));
            }
        }
    }

    pub(in crate::editor) fn size_bays(
        &mut self,
        layouts: &Layouts,
        opening: Option<(&str, Size<Pixels>)>,
    ) {
        let child = |bay: &Bay| match &bay.mount.child {
            Some(id) => layouts.get(id).map(|layout| layout.bounds.size),
            None => opening
                .filter(|(field, _)| *field == bay.mount.field)
                .map(|(_, s)| s),
        };
        let mut tallest = HashMap::<String, Pixels>::new();
        for bay in &self.bays {
            if bay.rack
                && let Some(s) = child(bay)
            {
                let h = tallest.entry(bay.mount.field.clone()).or_default();
                *h = (*h).max(s.height);
            }
        }
        for bay in &mut self.bays {
            let height = tallest.get(&bay.mount.field).copied().unwrap_or_default();
            bay.resize(child(bay), height);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn mounts(kind: &str) -> Vec<Bay> {
        let fixture: Value =
            serde_json::from_str(include_str!("../../../tests/fixtures/slots.json")).unwrap();
        let card = serde_json::from_value(json!({"root":fixture["bodies"][kind]})).unwrap();
        let spec = gemma::Interface {
            slots: serde_json::from_value(fixture["interfaces"][kind]["slots"].clone()).unwrap(),
            ..Default::default()
        };
        Bay::of(&card, &spec, &|_, _| px(0.))
    }

    #[test]
    fn opening_a_pocket_keeps_its_corner_and_leaves_room_for_both_rails() {
        let mut bay = mounts("empty").pop().unwrap();
        let corner = pos(15., 106.);
        bay.place(Bounds::new(corner, bay.room.size));
        assert_eq!(bay.seat.origin, pos(99., 119.));
        let mut occupied = mounts("map").pop().unwrap();
        occupied.resize(Some(span(416., 274.)), px(0.));
        occupied.place(Bounds::new(corner, occupied.room.size));
        assert_eq!(occupied.seat.origin, pos(73., 119.));
        assert_eq!(
            occupied.room.bottom_right() - occupied.seat.bottom_right(),
            pos(58., 13.)
        );
    }

    #[test]
    fn rack_cards_and_the_trailing_vacancy_share_a_lining_and_even_gaps() {
        let mut bays = mounts("effects");
        assert_eq!(bays.len(), 3);
        let mut left = px(75.);
        for (bay, h) in bays.iter_mut().zip([210., 330., 0.]) {
            bay.resize((h > 0.).then_some(span(362., h)), px(330.));
            bay.place(Bounds::new(point(left, px(49.)), bay.room.size));
            left = bay.room.right();
        }
        for pair in bays.windows(2) {
            assert_eq!(pair[0].room.bottom(), pair[1].room.bottom());
            assert!((pair[1].seat.left() - pair[0].seat.right() - px(52.)).abs() < px(0.01));
        }
        assert_eq!(bays[0].seat.origin, pos(94., 66.));
        assert_eq!(bays[2].seat.size, span(156., 113.));
    }
}
