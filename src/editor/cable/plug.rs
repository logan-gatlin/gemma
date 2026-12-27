use super::*;

pub(in crate::editor) const RADIUS: f32 = 3.55;
pub(in crate::editor) const STRAND: f32 = 1.35;
pub(in crate::editor) const LIP: f32 = 12.5;
pub(in crate::editor) const CAP: f32 = 10.5;
pub(in crate::editor) const BEZEL_EDGE: f32 = PORT_INSET + RADIUS;
pub(in crate::editor) const TAIL: f32 = BEZEL_EDGE;
pub(in crate::editor) const BODY: f32 = TAIL + 2.;

pub(in crate::editor) fn magnification(lift: f32) -> f32 {
    1. + 0.16 * lift
}

pub(in crate::editor) const DRAWN_LENGTH: f32 = 8.;

pub(in crate::editor) fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(in crate::editor) fn tilt(delta: Pos) -> f32 {
    let limit = (PORT_INSET / TAIL).acos();
    let slope = f32::from(delta.y).atan2(f32::from(delta.x).max(2. * TAIL));
    (0.8 * slope).clamp(-limit, limit)
}

pub(in crate::editor) fn axis(angle: f32) -> Pos {
    pos(angle.cos(), angle.sin())
}

#[derive(Clone, Copy)]
pub(in crate::editor) struct Head {
    pub shoulder: Pos,
    pub angle: f32,
    pub guided: bool,
    pub alignment: f32,
}

impl Head {
    pub fn straight(shoulder: Pos, angle: f32) -> Self {
        Self {
            shoulder,
            angle,
            guided: false,
            alignment: 1.,
        }
    }

    pub fn seated(seat: Berth) -> Self {
        Self::straight(seat.at, seat.way.back().angle())
    }

    pub fn axis(self) -> Pos {
        axis(self.angle)
    }
}

const SHADE: u32 = 0x03070b8f;
const PLAIN: u32 = 0x5f6a72;
const TIGHT: f32 = 70.;

pub(in crate::editor) enum Part<'a> {
    Shadow {
        radius: f32,
        depth: f32,
        blur: f32,
        color: u32,
    },
    Disk {
        radius: f32,
        ramp: [u32; 2],
    },
    Sleeve {
        edge: &'a [Pos],
        ramp: [u32; 2],
    },
    Lines {
        ends: &'a [[Pos; 2]],
        width: f32,
        color: u32,
    },
}

type Paint<'a> = &'a mut dyn FnMut(Part);

fn shadow(radius: f32, depth: f32) -> Part<'static> {
    Part::Shadow {
        radius,
        depth,
        blur: depth * 1.3,
        color: SHADE,
    }
}

fn disks<const N: usize>(disks: [(f32, u32, u32); N], paint: Paint) {
    for (radius, from, to) in disks {
        let ramp = [from, to];
        paint(Part::Disk { radius, ramp });
    }
}

pub(in crate::editor) const fn collar(role: Option<gemma::Role>) -> Option<u32> {
    match role {
        Some(gemma::Role::Required) => Some(0xe0661a),
        Some(gemma::Role::Override) => Some(0x14958a),
        Some(gemma::Role::Optional) => None,
        None => Some(0x7a55cc),
    }
}

pub(in crate::editor) fn ring(color: Option<u32>, lit: bool, paint: Paint) {
    if !lit && color.is_none() {
        return paint(shadow(LIP, 1.35));
    }
    let color = color.unwrap_or(PLAIN);
    let radius = PORT_RADIUS + if lit { 1.75 } else { 0.5 };
    disks([(radius, color, color)], paint);
}

pub(in crate::editor) fn socket(paint: Paint) {
    let layers = [
        (LIP, 0x636a6e, 0x353b3f),
        (11.4, 0xedf0ee, 0x8e9698),
        (9.1, 0x676e72, 0xe7ebea),
        (7.6, 0x141a1e, 0x50595e),
        (6.0, 0x1b2327, 0x1b2327),
    ];
    disks(layers, paint);
}

pub(in crate::editor) fn shutter(shut: f32, paint: Paint) {
    const HOLE: f32 = 7.6;
    const STEPS: u8 = 16;
    let edge = HOLE * (1. - shut);
    let half = (edge / HOLE).clamp(0., 1.).acos();
    for (side, ramp) in [(-1., [0xc3caca, 0x939c9f]), (1., [0x9fa8aa, 0x747e82])] {
        let bow = (0..=STEPS).map(|step| {
            let angle = half * (f32::from(step) / f32::from(STEPS) * 2. - 1.);
            pos(angle.sin(), side * angle.cos()) * HOLE
        });
        let edge = &bow.collect::<Vec<_>>();
        paint(Part::Sleeve { edge, ramp });
    }
    let lip = HOLE * half.sin();
    let ends = &[-1., 1.].map(|side| [-1., 1.].map(|end| pos(end * lip, side * edge)));
    paint(Part::Lines {
        ends,
        width: 0.9,
        color: 0x2a3338,
    });
}

pub(in crate::editor) fn boot(direction: Pos, length: f32, paint: Paint) {
    if length <= 6. {
        return;
    }
    let normal = gpui::point(-direction.y, direction.x);
    let local = |along, across| direction * along + normal * across;
    let edge = [
        local(0., -8.),
        local(length - 2., -5.),
        local(length, -4.5),
        local(length, 4.5),
        local(length - 2., 5.),
        local(0., 8.),
    ];
    paint(Part::Sleeve {
        edge: &edge,
        ramp: [0x5b636a, 0x0d1217],
    });
    let ridges = [13., 17., 21.];
    let seen = ridges.iter().filter(|x| *x + 1. < length).count();
    let grooves = ridges.map(|x| [local(x, -4.7), local(x, 4.7)]);
    let glints = ridges.map(|x| [local(x + 1., -4.7), local(x + 1., 2.8)]);
    for (ends, width, color) in [(grooves, 1.3, 0x151a1f), (glints, 0.7, 0x60676c)] {
        let ends = &ends[..seen];
        paint(Part::Lines { ends, width, color });
    }
}

pub(in crate::editor) fn cap(angle: f32, turn: f32, paint: Paint) {
    paint(shadow(CAP, 3. - 1.5 * turn));
    let layers = [
        (CAP, 0x182434, 0x0a101b),
        (9.4, 0x8bbaf7, 0x285caa),
        (7.6, 0x7d8893, 0x1a2229),
    ];
    disks(layers, paint);
    let index = axis(angle + TIGHT.to_radians() * (1. - turn));
    paint(Part::Lines {
        ends: &[[index * 6.2, index * 10.]],
        width: 2.,
        color: 0xffffff,
    });
}
