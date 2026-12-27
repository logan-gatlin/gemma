use super::super::surface::Primitive;
use super::*;
use serde::Deserialize;

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Shows {
    pub what: What,
    #[serde(default)]
    pub port: String,
    #[serde(default)]
    pub input: bool,
}

impl Shows {
    pub(in crate::editor) fn legend<'a>(
        &self,
        spec: &gemma::Interface,
        legends: &'a [Legend],
    ) -> Option<&'a Legend> {
        let index = row_of(spec, &self.port, self.input);
        let mut legends = legends.iter();
        legends.find(|own| own.input == self.input && Some(own.index) == index)
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Title,
    State,
    Icon,
    Words,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Holds {
    Face,
    Row,
    Column,
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct Anchor {
    pub input: Option<String>,
    pub output: Option<String>,
    pub at: Option<f32>,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Port {
    pub name: String,
    pub input: bool,
    pub(in crate::editor) toward: Way,
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::editor) enum Slot {
    Fill,
    Held,
    Free,
}

impl Primitive {
    pub fn visit(&self, f: &mut impl FnMut(&Self)) {
        f(self);
        for child in &self.children {
            child.visit(f);
        }
    }

    pub fn has_positions(&self) -> bool {
        self.part.is_some()
            || !self.anchors.is_empty()
            || self.port.is_some()
            || self.opens().is_some()
            || self.children.iter().any(|child| child.has_positions())
    }

    pub(in crate::editor) fn branches<'a>(
        &'a self,
        path: &'a str,
        face: Option<&'a Self>,
    ) -> impl Iterator<Item = (&'a Self, String, Slot)> {
        self.children.iter().enumerate().map(move |(i, child)| {
            if child.holds == Some(Holds::Face)
                && let Some(face) = face
            {
                return (face, "~".to_owned(), Slot::Free);
            }
            let slot = if self.holds.is_some() {
                Slot::Held
            } else {
                Slot::Free
            };
            (child, format!("{path}.{i}"), slot)
        })
    }

    pub(in crate::editor) fn needs_bounds(&self, slot: Slot) -> bool {
        slot == Slot::Held
            || !self.anchors.is_empty()
            || self.port.is_some()
            || self.rides
            || self.part.is_some()
            || self.clips()
                && self
                    .children
                    .iter()
                    .any(|part| part.holds == Some(Holds::Face) || part.has_positions())
            || self.names()
            || self.opens().is_some()
    }

    pub(in crate::editor) fn offsets(
        &self,
        path: &str,
        asked: Option<&Asked<'_>>,
        riders: Option<&Pushes>,
    ) -> (Option<f32>, Option<f32>) {
        let push = asked.and_then(|asked| asked.pushes.get(path));
        let top = riders.filter(|_| self.rides).and_then(|map| map.get(path));
        (push.copied(), top.copied())
    }

    pub fn walk(&self, path: &str, f: &mut impl FnMut(&Self, &str)) {
        f(self, path);
        for (child, path, _) in self.branches(path, None) {
            child.walk(&path, f);
        }
    }

    fn visible(
        &self,
        path: &str,
        face: Option<&Self>,
        found: &Found,
        masks: &mut Vec<(Bounds<Pixels>, f32)>,
        visit: &mut impl FnMut(&Self, Bounds<Pixels>, Bounds<Pixels>, Vec<[f32; 5]>),
    ) {
        let clips = self.clips();
        if self.part.is_some() || self.opens().is_some() || clips {
            let rect = found.rects.get(path).copied().unwrap_or_default();
            if self.part.is_some() || self.opens().is_some() {
                let mut shown = rect;
                let mut rounds = vec![];
                for (mask, radius) in masks.iter() {
                    shown = shown.intersect(mask);
                    if *radius > 0. {
                        let [x, y, w, h] = area(mask);
                        rounds.push([x, y, w, h, *radius]);
                    }
                }
                visit(self, rect, shown, rounds);
            }
            if clips {
                let inner = self.inner_mask(rect);
                let border = f32::from(inner.left() - rect.left());
                masks.push((inner, (self.corner() - border).max(0.)));
            }
        }
        for (child, path, _) in self.branches(path, face) {
            child.visible(&path, face, found, masks, visit);
        }
        if clips {
            masks.pop();
        }
    }

    pub fn parts(&self, path: &str, f: &mut impl FnMut(&Self, &str)) {
        for (child, path, _) in self.branches(path, None) {
            f(child, &path);
        }
    }

    pub fn opens(&self) -> Option<usize> {
        self.canvas.as_ref()?.open
    }

    pub fn names(&self) -> bool {
        let shows = self.shows.as_ref();
        shows.is_some_and(|shows| shows.what == What::Title)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub(in crate::editor) struct Crop {
    pub full: [f32; 4],
    pub rounds: Vec<[f32; 5]>,
}

pub(super) type Layers = Vec<(usize, [f32; 4], Option<Crop>)>;

fn area(rect: &Bounds<Pixels>) -> [f32; 4] {
    [rect.left(), rect.top(), rect.size.width, rect.size.height].map(f32::from)
}

fn overlaps(parts: &[(String, Bounds<Pixels>)], mut cropped: HashMap<usize, Crop>) -> Vec<Layers> {
    if parts.len() < 2 && cropped.is_empty() {
        return vec![];
    }
    let mut roots: Vec<_> = (0..parts.len()).collect();
    let mut order = roots.clone();
    order
        .sort_unstable_by(|&a, &b| f32::from(parts[a].1.top()).total_cmp(&parts[b].1.top().into()));
    let root = |roots: &[usize], mut i: usize| {
        while roots[i] != i {
            i = roots[i];
        }
        i
    };
    let mut joined = false;
    for (at, &i) in order.iter().enumerate() {
        let a = parts[i].1;
        if a.top() >= a.bottom() {
            continue;
        }
        for &j in &order[at + 1..] {
            let b = parts[j].1;
            if b.top() >= a.bottom() {
                break;
            }
            if b.top() < b.bottom() && a.left().max(b.left()) < a.right().min(b.right()) {
                let (x, y) = (root(&roots, i), root(&roots, j));
                roots[x.max(y)] = x.min(y);
                joined = true;
            }
        }
    }
    if !joined && cropped.is_empty() {
        return vec![];
    }
    let mut sets = std::collections::BTreeMap::<_, Layers>::new();
    for (i, (_, rect)) in parts.iter().enumerate() {
        sets.entry(root(&roots, i))
            .or_default()
            .push((i, area(rect), cropped.remove(&i)));
    }
    sets.into_values()
        .filter(|set| set.len() > 1 || set[0].2.is_some())
        .collect()
}

#[derive(Default)]
pub(in crate::editor) struct Found {
    pub size: gpui::Size<Pixels>,
    pub rects: HashMap<String, Bounds<Pixels>>,
}

pub(in crate::editor) type Pushes = HashMap<String, f32>;

pub(in crate::editor) struct Asked<'a> {
    pub root: &'a Primitive,
    pub face: Option<&'a Primitive>,
    pub room: Option<gpui::Size<Pixels>>,
    pub pushes: &'a Pushes,
    pub title: (&'a str, Pixels),
    pub words: &'a dyn Fn(&Shows) -> Vec<String>,
}

type Rows = Vec<(bool, usize, f32)>;

struct Rider {
    path: String,
    input: bool,
    index: usize,
    axis: Pixels,
}

impl Found {
    fn anchors(
        &self,
        spec: &gemma::Interface,
        part: &Primitive,
        path: &str,
        mut add: impl FnMut(bool, usize, f32),
    ) {
        for anchor in &part.anchors {
            let Some(rect) = self.rects.get(path) else {
                return;
            };
            let y = rect.top() + rect.size.height * anchor.at.unwrap_or(0.5);
            for (input, name) in [(true, &anchor.input), (false, &anchor.output)] {
                if let Some(index) = name.as_ref().and_then(|name| row_of(spec, name, input)) {
                    add(input, index, f32::from(y));
                }
            }
        }
    }
}

pub(super) fn anchored(
    spec: &gemma::Interface,
    part: &Primitive,
    path: &str,
    found: &Found,
) -> Rows {
    let mut rows = vec![];
    part.walk(path, &mut |part, path| {
        found.anchors(spec, part, path, |input, index, y| {
            rows.push((input, index, y));
        });
    });
    rows
}

struct Spread<'a> {
    spec: &'a gemma::Interface,
    found: &'a Found,
    feet: &'a [Vec<f32>; 2],
    pushes: Pushes,
}

impl Spread<'_> {
    fn part(&mut self, part: &Primitive, path: &str) -> (Span, Pixels) {
        let mut whole = Span::default();
        let mut shift = px(0.);
        let mut include = |part: &Primitive, path: &str| {
            self.found
                .anchors(self.spec, part, path, |input, index, y| {
                    let side = usize::from(!input);
                    whole.add(side, px(y), px(self.feet[side][index]));
                });
        };
        let Some(holds) = part.holds else {
            part.walk(path, &mut include);
            return (whole, shift);
        };
        include(part, path);
        let mut abreast = vec![];
        for (child, path, _) in part.branches(path, None) {
            let (span, grows) = self.part(child, &path);
            if holds == Holds::Row {
                abreast.push(span);
                shift = shift.max(grows);
                continue;
            }
            let top = whole.place_after(span, shift);
            if top > shift {
                self.pushes.insert(path, f32::from(top - shift));
            }
            shift = top + grows;
        }
        whole.merge(Span::abreast(&abreast));
        (whole, shift)
    }
}

impl CardLayout {
    pub(super) fn settle(
        &mut self,
        spec: &gemma::Interface,
        [root, face]: [Option<&Primitive>; 2],
        width: &dyn Fn(&str, Type) -> Pixels,
        measure: &mut dyn FnMut(Asked<'_>) -> Found,
    ) {
        let Some(root) = root else { return };
        let short = short_title(&self.title, px(MAX_TITLE), width);
        let title = short.as_deref().unwrap_or(&self.title);
        let title = (title, width(title, Type::Title));
        let legends = &self.legends;
        let words = |shows: &Shows| {
            let legend = shows.legend(spec, legends);
            legend.map_or_else(Vec::new, |legend| legend.lines.clone())
        };
        let mut ask = |pushes: &Pushes| {
            measure(Asked {
                root,
                face,
                room: None,
                pushes,
                title,
                words: &words,
            })
        };
        let mut found = ask(&Pushes::default());
        if found.size.width <= px(0.) || found.size.height <= px(0.) {
            *self = Self::measured(spec, None, &self.title, width);
            self.empty = true;
            return;
        }
        let ride = |found: &Found| {
            let mut riders = vec![];
            root.walk("", &mut |part, path| {
                if part.rides
                    && let Some(rect) = found.rects.get(path)
                {
                    part.walk(path, &mut |part, inner| {
                        if let Some(port) = &part.port
                            && let Some(index) = row_of(spec, &port.name, port.input)
                            && let Some(ring) = found.rects.get(inner)
                        {
                            let rider = Rider {
                                path: path.to_owned(),
                                input: port.input,
                                index,
                                axis: ring.center().y - rect.top(),
                            };
                            riders.push((rider, *rect, ring.center().x));
                        }
                    });
                }
            });
            riders
        };
        let mut riders = ride(&found);
        for (rider, rect, _) in &riders {
            let foot = rect.size.height - rider.axis + px(GAP);
            self.ports.set_foot(rider.input, rider.index, foot.into());
        }
        if let Some(face) = face {
            let mut spread = Spread {
                spec,
                found: &found,
                feet: self.ports.feet(),
                pushes: Pushes::default(),
            };
            spread.part(face, "~");
            self.pushes = spread.pushes;
            if !self.pushes.is_empty() {
                found = ask(&self.pushes);
                riders = ride(&found);
            }
        }
        let mut ringed = |part: &Primitive, path: &str| {
            part.walk(path, &mut |part, path| {
                if let Some(port) = &part.port
                    && let Some(index) = row_of(spec, &port.name, port.input)
                    && let Some(rect) = found.rects.get(path)
                    && !(riders.iter())
                        .any(|(rider, ..)| (rider.input, rider.index) == (port.input, index))
                {
                    self.ports.put(port.input, index, *rect, port.toward);
                }
            });
        };
        ringed(root, "");
        let mut size = found.size;
        if let Some(face) = face {
            ringed(face, "~");
            self.ports.wish_all(&anchored(spec, face, "~", &found));
            for (rider, _, x) in &riders {
                self.ports.hang(rider.input, (*x).into());
            }
            size.height = px(self.ports.finish(size.height.into()));
        } else {
            self.ports.put_rest(size);
        }
        self.ports.width = size.width.into();
        self.cut_to(size);
        self.riders = (riders.into_iter())
            .map(|(rider, ..)| {
                let top = self.ports.offset(rider.input, rider.index).y - rider.axis;
                (rider.path, f32::from(top))
            })
            .collect();
        let mut places = vec![];
        self.parts.clear();
        let mut cropped = HashMap::new();
        root.visible(
            "",
            face,
            &found,
            &mut vec![],
            &mut |part, rect, shown, rounds| {
                if let Some(open) = part.opens() {
                    places.push((open, rect.size.map(f32::from)));
                }
                if let Some(key) = &part.part {
                    if shown != rect || !rounds.is_empty() || !part.style.fixed() {
                        cropped.insert(
                            self.parts.len(),
                            Crop {
                                full: area(&rect),
                                rounds,
                            },
                        );
                    }
                    self.parts.push((key.clone(), shown));
                }
            },
        );
        self.layers = overlaps(&self.parts, cropped);
        places.sort_by_key(|(open, _)| *open);
        self.places = places.into_iter().map(|(_, size)| size).collect();
        let mut parts = vec![];
        if let Some(face) = face {
            self.header.size.height = px(HEADER);
            face.parts("~", &mut |_, path| {
                let rect = found.rects.get(path).copied().unwrap_or_default();
                parts.push(rect);
            });
        }
        self.pieces = parts;
        let mut name = None;
        root.walk("", &mut |part, path| {
            if part.names() {
                name = name.or(found.rects.get(path));
            }
        });
        self.short_title = name.and_then(|rect| short_title(&self.title, rect.size.width, width));
    }
}
