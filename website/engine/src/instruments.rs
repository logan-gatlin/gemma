use super::*;
use std::fmt::Write;

pub(super) type Background = Value;
type Rect = Bounds<Pixels>;

pub(super) fn rgb(color: u32) -> Background {
    json!(format!("#{color:06x}"))
}

pub(super) fn rgba(color: u32) -> Background {
    json!(format!("#{color:08x}"))
}

pub(super) fn ramp(from: u32, to: u32) -> Background {
    json!({"from": rgb(from), "to": rgb(to), "angle": 180})
}

pub(super) fn scaled(room: Rect, s: f32) -> Rect {
    Rect::new(room.origin * s, room.size.map(|v| v * s))
}

pub(super) fn shadow(s: f32, depth: f32, blur: f32, color: u32) -> Value {
    json!({"color": rgba(color), "y": depth*s, "blur": blur*s})
}

pub(super) fn shine(pen: &mut Pen, room: Rect, s: f32) {
    metal(
        pen,
        room,
        4. * s,
        json!({"from": rgba(0x5c3c1638), "to": rgba(0x5c3c1600), "angle": 180}),
    );
}

pub(super) fn label(pen: &mut Pen, label: String, at: Pos, s: f32) {
    pen.0.push(json!({"op":"text", "x": f32::from(at.x), "y": f32::from(at.y) + 6.*s, "text":label, "size":11.*s, "weight":500, "align":"middle", "color":rgb(0x47321a)}));
}

pub(super) fn metal(pen: &mut Pen, room: Rect, radius: f32, color: impl Into<Background>) {
    pen.rect(room, radius)["fill"] = color.into();
}

pub(super) fn rim(pen: &mut Pen, room: Rect, radius: f32, width: f32, color: u32) {
    let rect = pen.rect(room, radius);
    rect["stroke"] = rgb(color);
    rect["strokeWidth"] = json!(width);
}

#[derive(Default)]
pub(super) struct Pen(Vec<Value>);

impl Pen {
    pub fn canvas(self, room: Rect) -> Value {
        let [_, _, width, height] = told(room);
        json!({"width":width, "height":height, "commands":self.0})
    }

    fn rect(&mut self, room: Rect, radius: f32) -> &mut Value {
        let [x, y, width, height] = told(room);
        self.0
            .push(json!({"op":"rect", "x":x,"y":y,"width":width,"height":height,"radius":radius}));
        self.0.last_mut().unwrap()
    }

    pub fn shadow(&mut self, room: Rect, radius: Pixels, shadow: Value) {
        self.rect(room, radius.into())["shadow"] = shadow;
    }

    pub fn polygon(
        &mut self,
        corners: impl IntoIterator<Item = Pos>,
        color: impl Into<Background>,
    ) {
        let mut d = String::new();
        for p in corners {
            let verb = if d.is_empty() { 'M' } else { 'L' };
            write!(d, "{verb}{} {}", f32::from(p.x), f32::from(p.y)).unwrap();
        }
        d.push('Z');
        self.0.push(json!({"op":"path","d":d,"fill":color.into()}));
    }

    pub fn lines(
        &mut self,
        lines: impl IntoIterator<Item = [Pos; 2]>,
        width: f32,
        color: impl Into<Background>,
    ) {
        let color = color.into();
        for [from, to] in lines {
            let along = to - from;
            let length = along.magnitude() as f32;
            if length > 0. {
                let side = point(-along.y, along.x) * (0.5 * width / length);
                self.polygon(
                    [from + side, to + side, to - side, from - side],
                    color.clone(),
                );
            }
        }
    }
}

fn stops(
    jaw: &slots::Jaw,
    bay: &layout::Bay,
    child: &CardLayout,
    graph: &Graph,
    specs: &Interfaces,
) -> Vec<Pos> {
    let clip = &jaw.clip;
    let Some(spec) = specs.get(&clip.child) else {
        return Vec::new();
    };
    let ports = if clip.input {
        &spec.inputs
    } else {
        &spec.outputs
    };
    ports
        .keys()
        .enumerate()
        .filter_map(|(i, port)| {
            let seat = child.ports.seat(clip.input, i)?;
            let at = bay.seat.origin + seat.at * bay.scale;
            if jaw.head.is_some_and(|head| (head.at - at).magnitude() < 1.) {
                return None;
            }
            clip.fitted(graph, specs, Some(port), |host, field, item| {
                graph.fit_slot(specs, host, field, item)
            })?;
            Some(at)
        })
        .collect()
}

pub(super) fn mounted(
    card: &mut Value,
    id: &str,
    layout: &CardLayout,
    layouts: &Layouts,
    graph: &Graph,
    specs: &Interfaces,
) {
    let mut back = Pen::default();
    clips::lining(&mut back, &layout.bays, layout.bounds.size.width, 1., false);
    let mut front = Pen::default();
    let pose = slots::Pose {
        at: Pos::default(),
        scale: 1.,
        visible: true,
    };
    clips::clips(
        &mut front,
        &layout.bays,
        |bay| {
            let child = bay.mount.child.as_ref().and_then(|id| layouts.get(id));
            slots::placed(id, bay, pose, graph, specs, child)
                .into_iter()
                .map(|jaw| {
                    let stops = child
                        .filter(|_| !bay.rack)
                        .map(|child| stops(&jaw, bay, child, graph, specs))
                        .unwrap_or_default();
                    (jaw, stops)
                })
                .collect()
        },
        |id| graph.group(id).is_some(),
    );
    card["lining"] = back.canvas(layout.bounds);
    card["clips"] = front.canvas(layout.bounds);
    let mounts = layout.bays.iter().filter_map(|bay| {
        let child = bay.mount.child.as_deref()?;
        Some(json!({
            "id": child, "at": told(bay.seat), "scale": bay.scale,
            "hidden": bay.mount.mode == layout::MountMode::Grip,
        }))
    });
    let hidden = layout.hidden_ports.iter().map(|(socket, berth)| {
        json!({
            "end": socket.endpoint, "input": socket.input,
            "at": [f32::from(berth.at.x), f32::from(berth.at.y)],
        })
    });
    card["mounts"] = Value::Array(mounts.collect());
    card["hidden"] = Value::Array(hidden.collect());
}
