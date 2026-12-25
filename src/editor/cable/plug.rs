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
    pub fn straight(shoulder: Pos) -> Self {
        Self {
            shoulder,
            angle: 0.,
            guided: false,
            alignment: 1.,
        }
    }

    pub fn axis(self) -> Pos {
        axis(self.angle)
    }
}
