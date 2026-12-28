use super::hold::{Grasp, Line};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xfixes::ConnectionExt as _,
        xinput::{ConnectionExt as _, Device, EventMask, Fp3232, XIEventMask},
        xproto::{ConnectionExt as _, KeyButMask},
    },
    rust_connection::RustConnection,
};

const REACH: u16 = 4;
const WHEELS: std::ops::RangeInclusive<u32> = 4..=7;

pub(super) struct Fence {
    connection: RustConnection,
    root: u32,
    pointer: [f64; 2],
    scale: f64,
    moved: bool,
    over: bool,
}

impl Fence {
    pub(super) fn around(scale: f32, line: &Line) -> Option<Self> {
        let (connection, screen) = x11rb::connect(None).ok()?;
        let root = connection.setup().roots[screen].root;
        let fences = connection.xfixes_query_version(5, 0).ok()?.reply().ok()?;
        let tells = connection.xinput_xi_query_version(2, 2).ok()?;
        let tells = tells.reply().ok()?;
        if fences.major_version < 5 || (tells.major_version, tells.minor_version) < (2, 2) {
            return None;
        }
        let device = Device::ALL_MASTER.into();
        let events = EventMask {
            deviceid: device,
            mask: vec![XIEventMask::RAW_MOTION | XIEventMask::RAW_BUTTON_RELEASE],
        };
        (connection.xinput_xi_select_events(root, &[events]).ok()?)
            .check()
            .ok()?;
        let at = connection.query_pointer(root).ok()?.reply().ok()?;
        let [x, y] = [at.root_x, at.root_y].map(|n| n.max(0) as u16);
        let [left, top] = [x, y].map(|n| n.saturating_sub(REACH));
        let [right, foot] = [x, y].map(|n| n + 1 + REACH);
        for [x1, y1, x2, y2] in [
            [x, top, x, foot],
            [x + 1, top, x + 1, foot],
            [left, y, right, y],
            [left, y + 1, right, y + 1],
        ] {
            let fence = connection.generate_id().ok()?;
            let every = 0_u8.into();
            (connection.xfixes_create_pointer_barrier(fence, root, x1, y1, x2, y2, every, &[]))
                .ok()?
                .check()
                .ok()?;
        }
        line.holds();
        Some(Self {
            connection,
            root,
            pointer: [x, y].map(f64::from),
            scale: scale.into(),
            moved: false,
            over: false,
        })
    }

    fn told(&mut self, way: [f64; 2], line: &Line) {
        let far = |from: [f64; 2]| (way[0] - from[0]).abs() + (way[1] - from[1]).abs();
        if !self.moved && far(self.pointer) < far([0.; 2]) {
            self.over = true;
            return;
        }
        self.moved = true;
        line.moved(way.map(|n| n / self.scale));
    }

    fn held(&self) -> Option<bool> {
        let at = self.connection.query_pointer(self.root).ok()?;
        let at = at.reply().ok()?;
        let away = |at: i16, pinned: f64| (f64::from(at) - pinned).abs() > 1.;
        let [x, y] = self.pointer;
        Some(at.mask.contains(KeyButMask::BUTTON1) && !away(at.root_x, x) && !away(at.root_y, y))
    }
}

impl Grasp for Fence {
    fn tend(&mut self, line: &Line) -> bool {
        let held = self.held();
        while !self.over
            && let Ok(Some(event)) = self.connection.poll_for_event()
        {
            let motion = match event {
                Event::XinputRawMotion(motion) => motion,
                Event::XinputRawButtonRelease(button) => {
                    self.over = !WHEELS.contains(&button.detail);
                    continue;
                }
                _ => continue,
            };
            let axes = motion.valuator_mask.first().copied().unwrap_or_default();
            let mut told = motion.axisvalues.iter();
            let way = [1, 2].map(|axis| {
                let told = (axes & axis != 0).then(|| told.next()).flatten();
                told.map_or(0., |&Fp3232 { integral, frac }| {
                    f64::from(integral) + f64::from(frac) / 2_f64.powi(32)
                })
            });
            if way != [0.; 2] {
                self.told(way, line);
            }
        }
        held == Some(true) && !self.over
    }
}
