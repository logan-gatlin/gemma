use super::super::surface::Primitive;
use super::*;

const NEAR: f32 = 0.5;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < NEAR
}

#[derive(Clone)]
pub(in crate::editor) struct Strip {
    path: String,
    top: f32,
    height: f32,
    ports: Vec<(bool, String)>,
    stacked: bool,
    inner: Vec<Strip>,
}

#[derive(Clone, Default)]
pub(in crate::editor) struct Lean {
    pub by: f32,
    pub height: Option<[f32; 2]>,
}

impl Strip {
    pub(super) fn under(part: &Primitive, path: &str, found: &Found) -> Vec<Self> {
        let stacked = part.holds != Some(Holds::Row);
        let mut strips = vec![];
        part.parts(path, &mut |part, path| {
            let rect = found.rects.get(path).copied().unwrap_or_default();
            let mut ports = vec![];
            part.visit(&mut |part| {
                for anchor in &part.anchors {
                    ports.extend(anchor.input.clone().map(|name| (true, name)));
                    ports.extend(anchor.output.clone().map(|name| (false, name)));
                }
                ports.extend(part.port.iter().map(|port| (port.input, port.name.clone())));
            });
            let inner = match part.holds {
                Some(_) => Self::under(part, path, found),
                None => vec![],
            };
            strips.push(Self {
                path: path.to_owned(),
                top: rect.top().into(),
                height: rect.size.height.into(),
                ports,
                stacked,
                inner,
            });
        });
        strips
    }

    fn shares(&self, other: &Self) -> bool {
        self.ports.iter().any(|port| other.ports.contains(port))
    }

    fn likeness(&self, other: &Self) -> usize {
        let shares = self.shares(other);
        if !shares && !self.ports.is_empty() && !other.ports.is_empty() {
            return 0;
        }
        2 * usize::from(shares) + 3 * usize::from(near(self.height, other.height))
    }

    fn moved(mut self, by: f32) -> Self {
        self.top += by;
        self.inner = self.inner.into_iter().map(|own| own.moved(by)).collect();
        self
    }

    fn rolls(&self) -> bool {
        self.stacked && self.inner.is_empty()
    }
}

fn paired(old: &[Strip], new: &[Strip]) -> Vec<Option<usize>> {
    let mut best = vec![vec![0; old.len() + 1]; new.len() + 1];
    for (i, a) in new.iter().enumerate().rev() {
        for (j, b) in old.iter().enumerate().rev() {
            let both = best[i + 1][j + 1] + a.likeness(b);
            best[i][j] = both.max(best[i + 1][j]).max(best[i][j + 1]);
        }
    }
    let mut j = 0;
    let pair = |(i, a): (usize, &Strip)| {
        while j < old.len() && best[i][j] > best[i + 1][j] {
            let both = a.likeness(&old[j]);
            j += 1;
            if both > 0 && best[i][j - 1] == best[i + 1][j] + both {
                return Some(j - 1);
            }
        }
        None
    };
    new.iter().enumerate().map(pair).collect()
}

fn slid(before: &[Strip], new: &[Strip], lead: f32, t: f32) -> Vec<Strip> {
    let mut last: Option<(f32, &Strip)> = None;
    let pairs = paired(before, new).into_iter();
    let strips = new.iter().zip(pairs).map(|(strip, pair)| {
        let old = pair.map(|j| &before[j]);
        let old = old.or_else(|| before.iter().find(|old| old.shares(strip)));
        let (top, height) = match (old, last) {
            (Some(old), _) => (old.top, old.height),
            (None, _) if !strip.stacked => (strip.top + lead, strip.height),
            (None, None) => (strip.top + lead, 0.),
            (None, Some((foot, above))) => (foot + strip.top - above.top - above.height, 0.),
        };
        last = Some((top + height, strip));
        let mix = |from: f32, to: f32| from + (to - from) * t;
        let by = mix(top, strip.top) - strip.top;
        let inner = match old {
            Some(old) => slid(&old.inner, &strip.inner, top - strip.top, t),
            None => (strip.inner.iter().cloned())
                .map(|own| own.moved(by))
                .collect(),
        };
        Strip {
            top: strip.top + by,
            height: mix(height, strip.height),
            inner,
            ..strip.clone()
        }
    });
    strips.collect()
}

fn alike(a: &[Strip], b: &[Strip]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            near(a.top, b.top) && near(a.height, b.height) && alike(&a.inner, &b.inner)
        })
}

fn drift(shown: &[Strip], new: &[Strip], port: &(bool, String)) -> f32 {
    let mut both = shown.iter().zip(new);
    let own = both.find(|(strip, _)| strip.ports.contains(port));
    own.map_or(0., |(shown, new)| {
        let holds = |strip: &Strip| strip.ports.contains(port);
        if new.inner.iter().any(holds) {
            drift(&shown.inner, &new.inner, port)
        } else {
            shown.top - new.top
        }
    })
}

fn lean(shown: &[Strip], new: &[Strip], parent: f32, leans: &mut HashMap<String, Lean>) {
    for (shown, new) in shown.iter().zip(new) {
        let by = shown.top - new.top;
        let height = (new.rolls() && !near(shown.height, new.height))
            .then_some([shown.height.max(0.), new.height]);
        if by != parent || height.is_some() {
            let lean = Lean {
                by: by - parent,
                height,
            };
            leans.insert(new.path.clone(), lean);
        }
        lean(&shown.inner, &new.inner, by, leans);
    }
}

impl CardLayout {
    pub fn slides(&self) -> bool {
        self.own && !self.empty && !self.strips.is_empty() && !self.needs_measurement()
    }

    fn sockets(&self) -> impl Iterator<Item = (bool, usize, &String)> {
        let sides = [true, false].into_iter().zip(&self.names);
        sides.flat_map(|(input, names)| {
            let names = names.iter().enumerate();
            names.map(move |(index, name)| (input, index, name))
        })
    }

    fn socket(&self, input: bool, name: &str) -> Option<f32> {
        let mut names = self.names[usize::from(!input)].iter();
        let index = names.position(|own| own == name)?;
        Some(self.ports.seat(input, index)?.at.y.into())
    }

    pub fn adds_sockets(&self, old: &Self) -> bool {
        let mut own = self.sockets();
        own.any(|(input, _, name)| {
            self.socket(input, name).is_some() && old.socket(input, name).is_none()
        })
    }

    pub fn sits_like(&self, other: &Self) -> bool {
        #[cfg(not(target_family = "wasm"))]
        if self.bays != other.bays {
            return false;
        }
        near(
            self.bounds.size.height.into(),
            other.bounds.size.height.into(),
        ) && alike(&self.strips, &other.strips)
            && self.names == other.names
            && self.ports.dimmed == other.ports.dimmed
            && self.sockets().all(|(input, _, name)| {
                match (self.socket(input, name), other.socket(input, name)) {
                    (Some(a), Some(b)) => near(a, b),
                    (a, b) => a == b,
                }
            })
    }

    pub fn toward(&self, to: &Self, t: f32) -> Self {
        let mut shown = to.clone();
        if t >= 1. {
            return shown;
        }
        let (from, to_size) = (self.bounds.size, to.bounds.size);
        shown.bounds.size = size(
            from.width + (to_size.width - from.width) * t,
            from.height + (to_size.height - from.height) * t,
        );
        shown.ports.width = self.ports.width + (to.ports.width - self.ports.width) * t;
        #[cfg(not(target_family = "wasm"))]
        for bay in &mut shown.bays {
            if let Some(old) = self.bays.iter().find(|b| {
                b.mount.field == bay.mount.field && (!bay.rack || b.mount.child == bay.mount.child)
            }) {
                bay.room = motion::between(old.room, bay.room, t);
                bay.seat = motion::between(old.seat, bay.seat, t);
            }
        }
        shown.strips = slid(&self.strips, &to.strips, 0., t);
        lean(&shown.strips, &to.strips, 0., &mut shown.leans);
        for (piece, strip) in shown.pieces.iter_mut().zip(&shown.strips) {
            piece.origin.y = px(strip.top);
            if strip.rolls() {
                piece.size.height = px(strip.height.max(0.));
            }
        }
        for (input, index, name) in to.sockets() {
            let before = self.ports.dim(input, name);
            let after = to.ports.dim(input, name);
            if before != after {
                shown.ports.dimmed[usize::from(!input)]
                    .insert(name.clone(), before + (after - before) * t);
            }
            let port = (input, name.clone());
            let drift = drift(&shown.strips, &to.strips, &port);
            if input {
                for (i, rect) in &mut shown.ports.additions {
                    if *i == index {
                        rect.origin.y += px(drift);
                    }
                }
            }
            if to.ports.is_placed(input, index) {
                shown.ports.shift(input, index, drift);
            } else if let Some(y) = to.socket(input, name) {
                let old = self.socket(input, name);
                let by = old.map_or(drift, |old| (old - y) * (1. - t));
                shown.ports.wish(input, index, y + by);
            }
        }
        for rider in shown.riders.values_mut() {
            let [here, there] = [&shown.ports, &to.ports]
                .map(|ports| f32::from(ports.offset(rider.input, rider.index).y));
            rider.top += here - there;
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(rows: &[(&str, f32)]) -> Vec<Strip> {
        let mut top = 0.;
        let strips = rows.iter().enumerate().map(|(i, (port, height))| {
            top += 10.;
            let strip = Strip {
                path: format!("~.{i}"),
                top,
                height: *height,
                ports: vec![(true, (*port).to_owned())],
                stacked: true,
                inner: vec![],
            };
            top += height;
            strip
        });
        strips.collect()
    }

    #[test]
    fn rows_slide_from_where_they_were_and_new_ones_open_between_them() {
        let old = rows(&[("a", 28.), ("add", 28.), ("b", 28.)]);
        let new = rows(&[("a", 28.), ("c", 40.), ("add", 28.), ("b", 100.)]);
        let seen = |t| {
            let strips = slid(&old, &new, 0., t).into_iter();
            strips
                .map(|strip| (strip.top, strip.height))
                .collect::<Vec<_>>()
        };
        assert_eq!(seen(0.), [(10., 28.), (48., 0.), (48., 28.), (86., 28.)]);
        assert_eq!(seen(0.5), [(10., 28.), (48., 20.), (73., 28.), (111., 64.)]);
        assert!(alike(&slid(&old, &new, 0., 1.), &new));
    }
}
