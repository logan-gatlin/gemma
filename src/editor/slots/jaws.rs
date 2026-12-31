use super::*;
use crate::editor::layout::{Bay, MountMode};

#[derive(Clone, Copy)]
pub(in crate::editor) struct Pose {
    pub at: Pos,
    pub scale: f32,
    pub visible: bool,
}

impl Pose {
    pub fn bounds(self, rect: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::new(
            self.at + rect.origin * self.scale,
            rect.size.map(|v| v * self.scale),
        )
    }

    pub fn port(self, mut berth: Berth) -> Berth {
        berth.at = self.at + berth.at * self.scale;
        berth
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(in crate::editor) struct Clip {
    pub child: String,
    pub input: bool,
    pub name: String,
}

pub(in crate::editor) struct Jaw {
    pub clip: Clip,
    pub head: Option<Berth>,
    pub shared: bool,
    pub elbow: bool,
    pub cap: f32,
    pub tab: Pos,
    pub width: Pixels,
    pub scale: f32,
    pub broken: bool,
}

fn space(jaws: &mut [Jaw], start: Pixels, end: Pixels, pitch: Pixels) {
    jaws.sort_by(|a, b| {
        a.head
            .is_none()
            .cmp(&b.head.is_none())
            .then_with(|| f32::from(a.tab.y).total_cmp(&f32::from(b.tab.y)))
    });
    let mut next = start;
    for jaw in jaws.iter_mut() {
        jaw.tab.y = next.max(jaw.tab.y);
        next = jaw.tab.y + pitch;
    }
    let mut last = end;
    for jaw in jaws.iter_mut().rev() {
        jaw.tab.y = last.min(jaw.tab.y);
        last = jaw.tab.y - pitch;
    }
}

pub(super) fn placed(
    host: &str,
    bay: &Bay,
    pose: Pose,
    graph: &gemma::Graph,
    interfaces: &gemma::Interfaces,
    layout: Option<&CardLayout>,
) -> Vec<Jaw> {
    let Some(child) = &bay.mount.child else {
        return vec![];
    };
    let Some(slot) = interfaces
        .get(host)
        .and_then(|s| s.slots.get(&bay.mount.field))
    else {
        return vec![];
    };
    let Some(item) = slot.items.iter().find(|item| item.node == *child) else {
        return vec![];
    };
    if bay.mount.mode != MountMode::Slot {
        return vec![];
    }
    let seat = pose.bounds(bay.seat);
    let s = pose.scale * bay.scale;
    let top = seat.top() + px(47. * s);
    let bottom = pose.bounds(bay.room).bottom() - px(41. * s);
    let mut all = Vec::new();
    for (input, ports, bindings) in [
        (true, &slot.offers, &item.inputs),
        (false, &slot.wants, &item.outputs),
    ] {
        let width = (bay.lanes[usize::from(!input)] - px(12.)) * s;
        let left = if input { seat.left() } else { seat.right() };
        let dir = if input { -1. } else { 1. };
        let x = left + (width * 0.5 + px(6. * s)) * dir;
        let mut jaws = Vec::new();
        for name in ports.keys() {
            let port = bindings.get(name);
            let head = port.and_then(|port| {
                let spec = interfaces.get(child)?;
                let i = row_of(spec, port, input)?;
                let mount = Pose {
                    at: seat.origin,
                    scale: s,
                    visible: true,
                };
                Some(mount.port(layout?.ports.seat(input, i)?))
            });
            let cap = port
                .and_then(|name| {
                    let i = row_of(interfaces.get(child)?, name, input)?;
                    let area = layout?.ports.area(input, i)?;
                    Some((f32::from(area.size.width.min(area.size.height)) / 22.8).clamp(0.3, 1.))
                })
                .unwrap_or(1.);
            let shared = !input
                && port.is_some_and(|port| {
                    graph
                        .connections
                        .iter()
                        .any(|wire| wire.from.node == *child && wire.from.port == *port)
                });
            let mut y = head.map_or(top, |head| head.at.y);
            let mut elbow = false;
            if shared && let Some(layout) = layout {
                let pitch = px(47. * s);
                let clear = |row: &Pixels| {
                    *row >= top
                        && *row <= bottom
                        && (0..layout.ports.outputs.len())
                            .filter_map(|i| layout.ports.seat(false, i))
                            .all(|port| (seat.top() + port.at.y * s - *row).abs() >= px(25. * s))
                };
                let free = [y - pitch, y + pitch].into_iter().find(clear);
                elbow = free.is_some();
                y = free.unwrap_or_else(|| {
                    if y - pitch >= top {
                        y - pitch
                    } else {
                        y + pitch
                    }
                });
            }
            jaws.push(Jaw {
                clip: Clip {
                    child: child.clone(),
                    input,
                    name: name.clone(),
                },
                head,
                shared,
                elbow,
                cap,
                tab: point(x, y),
                width,
                scale: s,
                broken: slot.errors.contains_key(child),
            });
        }
        space(&mut jaws, top, bottom, px(47. * s));
        all.extend(jaws);
    }
    all
}

impl Clip {
    pub fn fitted(
        &self,
        graph: &gemma::Graph,
        interfaces: &gemma::Interfaces,
        target: Option<&str>,
        fit: impl FnOnce(&str, &str, &gemma::Binding) -> Result<gemma::Binding, String>,
    ) -> Option<gemma::Binding> {
        let (host, field, _) = graph.mounted(&self.child)?;
        let spec = interfaces.get(host)?;
        let slot = spec.slots.get(field)?;
        let mut item = slot.items.iter().find(|b| b.node == self.child)?.clone();
        let map = if self.input {
            &mut item.inputs
        } else {
            &mut item.outputs
        };
        let old = map.shift_remove(&self.name);
        if let Some(port) = target {
            if let Some((_, other)) = map.iter_mut().find(|(_, p)| **p == port) {
                *other = old?;
            }
            map.insert(self.name.clone(), port.to_owned());
        }
        let binding = fit(host, field, &item).ok()?;
        let full = spec.slot_clips(field, &binding, self.input);
        (full.get(&self.name).map(String::as_str) == target).then_some(binding)
    }
}
