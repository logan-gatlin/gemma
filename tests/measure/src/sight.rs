use crate::{Vec3, add, cross, dot, length};
use std::collections::BTreeSet;

pub struct Triangle {
    pub corners: [Vec3; 3],
    pub normals: [Vec3; 3],
    pub outward: Vec3,
    pub middle: Vec3,
    pub reach: f64,
    pub thing: usize,
    pub face: usize,
}

#[derive(Clone, Copy)]
pub struct Hit {
    pub depth: f64,
    pub level: f64,
    pub sheen: f64,
    pub thing: usize,
    pub face: usize,
    pub back: bool,
}

impl Hit {
    pub fn lit(&self, color: f64) -> f64 {
        self.level * color + self.sheen
    }
}

pub struct World {
    pub axes: [Vec3; 4],
    pub frame: [f64; 2],
    pub perspective: bool,
    pub half: f64,
    pub clip: [f64; 2],
    pub shift: [f64; 2],
    pub triangles: Vec<Triangle>,
    pub light: Vec3,
    pub fill: f64,
}

impl World {
    pub fn put(
        &mut self,
        thing: usize,
        [position, normal, face]: [&[f32]; 3],
        [x, y, z, origin]: [Vec3; 4],
    ) {
        let volume = dot(x, cross(y, z));
        let dual = [cross(y, z), cross(z, x), cross(x, y)];
        let read = |data: &[f32], i: usize| [0, 1, 2].map(|k| f64::from(data[3 * i + k]));
        let carry = |axes: [Vec3; 3], start: Vec3, p: Vec3| {
            (0..3).fold(start, |sum, k| add(sum, axes[k], p[k]))
        };
        for (i, face) in face.iter().enumerate().step_by(3) {
            let order = if volume < 0. { [0, 2, 1] } else { [0, 1, 2] };
            let corners = order.map(|k| carry([x, y, z], origin, read(position, i + k)));
            let normals = order.map(|k| {
                let normal = carry(dual, [0.; 3], read(normal, i + k));
                add([0.; 3], normal, volume.signum() / length(normal))
            });
            let middle = corners
                .iter()
                .fold([0.; 3], |sum, &at| add(sum, at, 1. / 3.));
            let reach = corners.map(|at| length(add(at, middle, -1.)));
            self.triangles.push(Triangle {
                corners,
                normals,
                outward: turn(corners[0], [corners[1], corners[2]]),
                middle,
                reach: reach.into_iter().fold(0., f64::max),
                thing,
                face: *face as usize,
            });
        }
    }

    pub fn ray(&self, [x, y]: [f64; 2]) -> (Vec3, Vec3) {
        let [eye, right, up, forward] = self.axes;
        let [w, h] = self.frame;
        let [aside, rise] = self.shift.map(|n| 2. * n);
        let across = add(
            [0.; 3],
            right,
            (2. * x / w - 1. + aside) * self.half * w / h,
        );
        let side = add(across, up, (1. - 2. * y / h + rise) * self.half);
        if self.perspective {
            (eye, add(forward, side, 1.))
        } else {
            (add(eye, side, 1.), forward)
        }
    }

    pub fn around(&self, place: [f64; 2], pixel: f64) -> Vec<&Triangle> {
        let (from, way) = self.ray(place);
        let spread = 2. * self.half * pixel / self.frame[1];
        let near = |triangle: &&Triangle| {
            let to = add(triangle.middle, from, -1.);
            let deep = dot(to, self.axes[3]) + triangle.reach;
            let aside = length(cross(to, way)) / length(way);
            let spread = if self.perspective {
                spread * deep
            } else {
                spread
            };
            deep > 0. && aside <= triangle.reach + spread
        };
        self.triangles.iter().filter(near).collect()
    }

    pub fn look(&self, place: [f64; 2]) -> Option<Hit> {
        self.meet(place, &self.triangles.iter().collect::<Vec<_>>())
    }

    pub fn meet(&self, place: [f64; 2], triangles: &[&Triangle]) -> Option<Hit> {
        let (from, way) = self.ray(place);
        let [near, far] = self.clip;
        let mut first: Option<Hit> = None;
        for triangle in triangles {
            let [a, b, c] = triangle.corners;
            let facing = dot(way, triangle.outward);
            let depth = dot(add(a, from, -1.), triangle.outward) / facing;
            if !(near..=far).contains(&depth) || first.is_some_and(|hit| hit.depth <= depth) {
                continue;
            }
            let at = add(from, way, depth);
            let whole = dot(triangle.outward, triangle.outward);
            let share = |side| dot(turn(at, side), triangle.outward) / whole;
            let shares = [share([b, c]), share([c, a]), share([a, b])];
            if shares.iter().any(|&share| share < 0.) {
                continue;
            }
            let normal = (0..3).fold([0.; 3], |sum, k| add(sum, triangle.normals[k], shares[k]));
            let side = if facing > 0. { -1. } else { 1. };
            let normal = add([0.; 3], normal, side / length(normal));
            let to_eye = add([0.; 3], way, -1. / length(way));
            let half = add(to_eye, self.light, 1.);
            let [facing, seen] = [self.light, to_eye].map(|to| dot(normal, to).max(0.));
            let mirrored = 0.04 + 0.96 * (1. - dot(to_eye, half) / length(half)).powi(5);
            let sun = (1. - self.fill) * facing;
            first = Some(Hit {
                depth,
                level: self.fill + sun * (1. - mirrored),
                sheen: sun * mirrored / (1. + facing) / (1. + seen),
                thing: triangle.thing,
                face: triangle.face,
                back: side < 0.,
            });
        }
        first
    }
}

pub fn linear(n: f64) -> f64 {
    let n = n.clamp(0., 1.);
    if n <= 0.04045 {
        n / 12.92
    } else {
        ((n + 0.055) / 1.055).powf(2.4)
    }
}

pub fn display(n: f64) -> f64 {
    if n <= 0.0031308 {
        255. * n * 12.92
    } else {
        255. * (1.055 * n.powf(1. / 2.4) - 0.055)
    }
}

pub fn turn(at: Vec3, [b, c]: [Vec3; 2]) -> Vec3 {
    cross(add(b, at, -1.), add(c, at, -1.))
}

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub image: Vec<u8>,
    pub light: Vec<f32>,
    pub depth: Vec<f32>,
    pub ids: Vec<f32>,
    pub world: World,
}

pub const TAPS: [[f64; 2]; 5] = [
    [0.5, 0.5],
    [0.375, 0.125],
    [0.875, 0.375],
    [0.125, 0.625],
    [0.625, 0.875],
];
pub const CORNERS: [[f64; 2]; 4] = [[0., 0.], [1., 0.], [0., 1.], [1., 1.]];
pub const BLUR: f64 = 1. / 64.;

pub type Tap = Option<[Hit; 4]>;

impl Picture {
    pub fn spot(&self, i: usize, [dx, dy]: [f64; 2]) -> [f64; 2] {
        let [x, y] = [i % self.width, i / self.width].map(|n| n as f64);
        self.place([x + dx, y + dy])
    }

    pub fn around(&self, i: usize) -> Vec<&Triangle> {
        let [w, h] = self.world.frame;
        let pixel = f64::max(w / self.width as f64, h / self.height as f64);
        self.world.around(self.spot(i, [0.5; 2]), pixel)
    }

    pub fn taps(&self, i: usize, around: &[&Triangle]) -> Option<[Tap; 5]> {
        let mut taps = [None; 5];
        for (tap, [x, y]) in taps.iter_mut().zip(TAPS) {
            let blur = |[dx, dy]: [f64; 2]| [x + (2. * dx - 1.) * BLUR, y + (2. * dy - 1.) * BLUR];
            let hits = CORNERS.map(|corner| self.world.meet(self.spot(i, blur(corner)), around));
            if hits.iter().any(|&hit| face(hit) != face(hits[0])) {
                return None;
            }
            *tap = hits[0].map(|_| hits.map(Option::unwrap));
        }
        Some(taps)
    }

    pub fn pixel(&self, i: usize) -> [u8; 4] {
        self.image[4 * i..4 * i + 4].try_into().unwrap()
    }

    pub fn place(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [w, h] = self.world.frame;
        [x / self.width as f64 * w, y / self.height as f64 * h]
    }
}

pub fn face(hit: Option<Hit>) -> Option<(usize, usize, bool)> {
    hit.map(|hit| (hit.thing, hit.face, hit.back))
}

pub fn kind(tap: Tap) -> Option<(usize, usize, bool)> {
    face(tap.map(|hits| hits[0]))
}

pub fn range(values: impl Iterator<Item = f64>) -> [f64; 2] {
    values.fold([f64::INFINITY, -f64::INFINITY], |[low, high], n| {
        [low.min(n), high.max(n)]
    })
}

#[derive(Debug, Default)]
pub struct Seen {
    pub whole: usize,
    pub edges: usize,
    pub empty: usize,
    pub unclear: usize,
    pub backs: usize,
    pub things: BTreeSet<usize>,
}

struct Spot {
    taps: [Tap; 5],
    near: Vec<Hit>,
}

impl Spot {
    fn of(picture: &Picture, i: usize) -> Option<Self> {
        let around = picture.around(i);
        let taps = picture.taps(i, &around)?;
        let near = CORNERS.map(|corner| picture.world.meet(picture.spot(i, corner), &around));
        let near = near.into_iter().flatten();
        let near = near.chain(taps.iter().flatten().flatten().copied());
        Some(Self {
            taps,
            near: near.collect(),
        })
    }
}

fn parts(spots: &[Option<Spot>], width: usize, i: usize) -> Option<Vec<(f64, &Spot, &Tap)>> {
    let [x, y, right, low] =
        [i % width, i / width, width - 1, spots.len() / width - 1].map(|n| n as i32);
    let mut parts = Vec::new();
    for [dx, dy] in (0..9).map(|k| [k % 3 - 1, k / 3 - 1]) {
        let [at, down] = [(x + dx).clamp(0, right), (y + dy).clamp(0, low)];
        let spot = spots[down as usize * width + at as usize].as_ref()?;
        for (tap, [a, b]) in spot.taps.iter().zip(TAPS).skip(1) {
            let [a, b] = [(a, dx), (b, dy)].map(|(n, step)| (n - 0.5 + f64::from(step)).abs());
            if a < 1. && b < 1. {
                parts.push(((1. - a) * (1. - b) / 4., spot, tap));
            }
        }
    }
    Some(parts)
}

pub fn compare(picture: &Picture, colors: &[Vec3], name: &str) -> Seen {
    let far = picture.world.clip[1];
    let mut seen = Seen::default();
    let spots: Vec<_> = (0..picture.width * picture.height)
        .map(|i| Spot::of(picture, i))
        .collect();
    for (i, spot) in spots.iter().enumerate() {
        let Some(spot) = spot else {
            seen.unclear += 1;
            continue;
        };
        let taps = &spot.taps;
        let at = format!("{name} at {}, {}", i % picture.width, i / picture.width);
        let depth = f64::from(picture.depth[i]);
        let id = taps[0].map_or(0, |hits| hits[0].thing + 1);
        assert_eq!(picture.ids[i], id as f32, "{at}");
        match taps[0] {
            Some(hits) => {
                let [low, high] = range(hits.iter().map(|hit| hit.depth));
                let slack = 1e-6 * high;
                assert!(
                    (low - slack..=high + slack).contains(&depth),
                    "{at}: {depth}, not {low} to {high}"
                );
            }
            None => assert_eq!(picture.depth[i], far as f32, "{at}"),
        }
        let met: Vec<_> = taps[1..].iter().flatten().collect();
        match met.len() {
            0 => seen.empty += 1,
            4 => seen.whole += 1,
            _ => seen.edges += 1,
        }
        seen.things.extend(met.iter().map(|hits| hits[0].thing));
        seen.backs += usize::from(!met.is_empty() && met.iter().all(|hits| hits[0].back));
        let Some(mut parts) = parts(&spots, picture.width, i) else {
            continue;
        };
        let mixed = parts.iter().any(|part| kind(*part.2) != kind(taps[0]));
        if !mixed {
            parts = vec![(1., spot, &taps[0])];
        }
        parts.retain(|part| part.2.is_some());
        let alpha: f64 = parts.iter().map(|part| part.0).sum();
        let opacity = f64::from(picture.light[4 * i + 3]);
        assert!((opacity - alpha).abs() < 5e-3, "{at}");
        if alpha == 0. {
            assert_eq!(picture.pixel(i), [0; 4], "{at}");
            continue;
        }
        for (channel, &light) in picture.light[4 * i..4 * i + 3].iter().enumerate() {
            let mut ends = [0.; 2];
            for &(share, there, tap) in &parts {
                let known = there.near.iter().chain(&spot.near);
                let same = known.filter(|&&hit| face(Some(hit)) == kind(*tap));
                let color = linear(colors[tap.unwrap()[0].thing][channel]);
                let levels = range(same.map(|hit| hit.lit(color)));
                ends = [0, 1].map(|k| ends[k] + levels[k] * share / alpha);
            }
            let give = if mixed { 0.05 } else { 0. };
            let ends = [ends[0] - give, ends[1] + give].map(display);
            let level = display(f64::from(light) / opacity);
            let slack = 0.5 + level / 1024.;
            assert!(
                (ends[0] - slack..=ends[1] + slack).contains(&level),
                "{at}: {level}, not {ends:?}"
            );
        }
    }
    assert!(
        seen.unclear < 40 + picture.width * picture.height / 20,
        "{name}: {seen:?}"
    );
    seen
}
