use super::Pos;
use gpui::{Bounds, Pixels, px};
use serde_json::{Value, json};

const TREMBLE: f32 = 3.;
const CALM: f32 = 40.;
const FINER: [f64; 7] = [1., 0.5, 0.2, 0.1, 0.05, 0.02, 0.01];

fn beyond(at: Pos, part: Bounds<Pixels>) -> [Pixels; 2] {
    let beyond = |at: Pixels, low: Pixels, high: Pixels| (low - at).max(at - high);
    [
        beyond(at.x, part.left(), part.right()),
        beyond(at.y, part.top(), part.bottom()),
    ]
}

fn fineness(beyond: Pixels, shift: bool) -> f64 {
    let step = ((f32::from(beyond) / CALM) as usize).min(FINER.len() - 1);
    FINER[step] * if shift { 0.1 } else { 1. }
}

fn drag(sent: &mut Option<f64>, key: &str, n: f64, fine: f64, tell: impl FnOnce(Value) -> bool) {
    if *sent == Some(n) {
        return;
    }
    let event = json!({"gesture": "drag", "begin": sent.is_none(), key: n, "fine": fine});
    if tell(event) {
        *sent = Some(n);
    }
}

#[derive(Clone, Copy, Default)]
struct Pull {
    at: f64,
    way: f64,
    grain: Option<f64>,
}

impl Pull {
    fn to(&mut self, at: f64, fine: f64) -> Self {
        self.way += fine * (at - std::mem::replace(&mut self.at, at));
        self.grain = Some(self.grain.map_or(fine, |grain| grain.min(fine)));
        *self
    }

    fn pixels(self) -> f64 {
        let parts = (1. / self.grain.unwrap_or(1.)).round();
        (self.way * parts).round() / parts
    }
}

#[derive(Clone, Copy, Default)]
pub struct Flick {
    start: Pixels,
    latched: Option<bool>,
}

impl Flick {
    pub fn at(at: Pos) -> Self {
        Self {
            start: at.y,
            latched: None,
        }
    }

    pub fn to(&mut self, at: Pos, part: Bounds<Pixels>) -> Option<bool> {
        let travel = at.y - self.start;
        let least = f32::from(part.size.height) * 0.12;
        if travel.abs() < px(least.clamp(3., 12.)) {
            return None;
        }
        let on = travel < px(0.);
        (self.latched.replace(on) != Some(on)).then_some(on)
    }

    pub fn end(&mut self, at: Pos, part: Bounds<Pixels>, on: Option<bool>) -> Option<bool> {
        let still = self.latched.is_none();
        self.to(at, part)
            .or_else(|| on.filter(|_| still).map(|on| !on))
    }
}

#[derive(Clone)]
pub struct Grip {
    scale: f32,
    press: Option<Pos>,
    pulls: [Pull; 2],
    moved: bool,
}

impl Grip {
    pub fn new(scale: f32) -> Self {
        Self {
            scale,
            press: None,
            pulls: Default::default(),
            moved: false,
        }
    }

    pub fn hand(&mut self, at: Pos, part: Bounds<Pixels>, shift: bool, held: bool) -> Value {
        let mut event = self.to(at, part, Some(part), shift);
        let point = at - part.origin;
        event["x"] = (f32::from(point.x) / self.scale).into();
        event["y"] = (f32::from(point.y) / self.scale).into();
        event["held"] = held.into();
        event
    }

    fn travel(&mut self, at: Pos, fine: f64) -> [f64; 2] {
        let way = at - *self.press.get_or_insert(at);
        let [x, y] = [way.x, way.y].map(f32::from);
        self.moved |= x.hypot(y) >= TREMBLE;
        let [across, down] = &mut self.pulls;
        [across.to(x.into(), fine), down.to(y.into(), fine)].map(|pull| {
            if self.moved {
                pull.way / f64::from(self.scale)
            } else {
                0.
            }
        })
    }

    fn place(&self, [x, y]: [f64; 2], part: Bounds<Pixels>) -> [f64; 2] {
        let from = self.press.unwrap_or(part.origin) - part.origin;
        [(from.x, x, part.size.width), (from.y, y, part.size.height)].map(|(from, way, most)| {
            let [from, most] = [from, most].map(|n| f64::from(f32::from(n) / self.scale));
            (from + way).clamp(0., most)
        })
    }

    pub fn to(
        &mut self,
        at: Pos,
        part: Bounds<Pixels>,
        frame: Option<Bounds<Pixels>>,
        shift: bool,
    ) -> Value {
        let begin = self.press.is_none();
        let far = frame.map(|frame| {
            let [x, y] = beyond(at, frame);
            x.max(y)
        });
        let fine = fineness(far.unwrap_or_default(), shift);
        let way = self.travel(at, fine);
        let ([x, y], [dx, dy]) = (self.place(way, part), way);
        json!({
            "x": x, "y": y, "dx": dx, "dy": dy, "zoom": self.scale, "shift": shift,
            "fine": fine, "begin": begin,
        })
    }
}

#[derive(Clone)]
pub struct Slide {
    grip: Grip,
    sent: Option<f64>,
}

impl Slide {
    pub fn new(scale: f32) -> Self {
        Self {
            grip: Grip::new(scale),
            sent: None,
        }
    }

    pub fn to(
        &mut self,
        at: Pos,
        part: Bounds<Pixels>,
        shift: bool,
        tell: impl FnOnce(Value) -> bool,
    ) {
        let [_, off] = beyond(at, part);
        let fine = fineness(off, shift);
        let way = self.grip.travel(at, fine);
        let [x, _] = self.grip.place(way, part);
        let at = x * f64::from(self.grip.scale / f32::from(part.size.width));
        drag(&mut self.sent, "at", at.min(1.), fine, tell);
    }
}

#[derive(Clone, Default)]
pub struct Scrub {
    start: Pos,
    across: Option<bool>,
    pull: Pull,
    sent: Option<f64>,
}

impl Scrub {
    pub fn at(start: Pos) -> Self {
        Self {
            start,
            ..Self::default()
        }
    }

    pub fn to(
        &mut self,
        at: Pos,
        part: Bounds<Pixels>,
        stretch: f64,
        shift: bool,
        tell: impl FnOnce(Value) -> bool,
    ) {
        let way = at - self.start;
        let [x, y] = [way.x, way.y].map(f32::from);
        if self.across.is_none() && x.abs().max(y.abs()) < TREMBLE {
            return;
        }
        let [beside, above] = beyond(at, part);
        let (way, off) = match *self.across.get_or_insert(x.abs() > y.abs()) {
            true => (x, above),
            false => (-y, beside),
        };
        let fine = fineness(off, shift);
        let pixels = self.pull.to(f64::from(way) / stretch, fine).pixels();
        drag(&mut self.sent, "pixels", pixels, fine, tell);
    }
}

#[derive(Clone, Default)]
pub struct Draw {
    start: Pos,
    from: f64,
    fine: Option<f64>,
    anew: bool,
    sent: Option<f64>,
}

impl Draw {
    pub fn at(start: Pos) -> Self {
        Self {
            start,
            ..Self::default()
        }
    }

    pub fn clicks(&self) -> bool {
        self.fine.is_none()
    }

    pub fn to(
        &mut self,
        at: Pos,
        part: Bounds<Pixels>,
        stretch: f64,
        shift: bool,
        tell: impl FnOnce(Value, bool) -> bool,
    ) {
        let way = f64::from(f32::from(at.x - self.start.x)) / stretch;
        let way = way - way.clamp(-f64::from(TREMBLE), TREMBLE.into());
        if self.clicks() && way == 0. {
            return;
        }
        let [_, off] = beyond(at, part);
        let fine = fineness(off, shift);
        if self.fine.replace(fine).is_some_and(|held| held != fine) {
            self.from = way;
            self.anew |= self.sent.take().is_some();
        }
        let pixels = way - self.from;
        if pixels == 0. && self.sent.is_none() {
            return;
        }
        drag(&mut self.sent, "pixels", pixels, fine, |mut event| {
            event["room"] = json!(f32::from(part.size.width));
            tell(event, self.anew)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    fn at(x: f32, y: f32) -> Pos {
        point(px(x), px(y))
    }

    #[test]
    fn a_flick_latches_once_per_direction_at_every_zoom() {
        for scale in [0.25, 1., 4.] {
            let part = Bounds::new(at(0., 0.), size(px(10.), px(60. * scale)));
            let mut lever = Flick::at(at(0., 50.));
            let mut to = |y| lever.to(at(0., y), part);
            assert_eq!(to(51.), None);
            assert_eq!(to(50. - 20. * scale), Some(true));
            assert_eq!(to(50. - 22. * scale), None);
            assert_eq!(to(50.), None);
            assert_eq!(to(50. + 20. * scale), Some(false));
            assert_eq!(lever.end(at(0., 50.), part, Some(false)), None);
            let mut lever = Flick::at(at(0., 50.));
            assert_eq!(lever.end(at(0., 51.), part, Some(false)), Some(true));
        }
    }

    #[test]
    fn a_held_part_ignores_a_trembling_press_then_follows_every_pixel_and_slows_when_asked() {
        let mut grip = Grip::new(2.);
        let part = Bounds::new(at(50., 20.), size(px(64.), px(128.)));
        for (x, y, fine, way, place) in [
            (70., 30., 1., [0., 0.], [10., 5.]),
            (72., 31., 1., [0., 0.], [10., 5.]),
            (70., 27.5, 1., [0., 0.], [10., 5.]),
            (86., 50., 1., [8., 10.], [18., 15.]),
            (86., 50., 0.1, [8., 10.], [18., 15.]),
            (106., 30., 0.1, [9., 9.], [19., 14.]),
            (106., 30., 1., [9., 9.], [19., 14.]),
            (206., 30., 1., [59., 9.], [32., 14.]),
            (86., 50., 0.1, [53., 10.], [32., 15.]),
            (70., 10., 1., [45., -10.], [32., 0.]),
        ] {
            assert_eq!(grip.travel(at(x, y), fine), way);
            assert_eq!(grip.place(way, part), place);
        }
    }

    #[test]
    fn a_number_slows_from_where_it_is() {
        let mut pull = Pull::default();
        for (at, fine, pixels) in [
            (40.0006, 1., 40.),
            (40.0006, 0.1, 40.),
            (60.0004, 0.1, 42.),
            (59.9, 1., 41.9),
            (30., 1., 12.),
        ] {
            assert_eq!(pull.to(at, fine).pixels(), pixels);
        }
    }
}
