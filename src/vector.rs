use resvg::{
    tiny_skia::{Path, PathSegment, Point, Transform},
    usvg::{self, Node, Paint},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{self, Read},
    sync::atomic::{AtomicBool, Ordering},
};

pub fn read(text: &str) -> Result<usvg::Tree, usvg::Error> {
    parse(text, usvg::ImageHrefResolver::default())
}

fn parse(text: &str, image_href: usvg::ImageHrefResolver<'_>) -> Result<usvg::Tree, usvg::Error> {
    let fonts = crate::fonts::drawn();
    let resolvers = usvg::Resolvers {
        font: &fonts,
        image_href,
    };
    usvg::Tree::from_str(text, &usvg::Options::default(), &resolvers)
}

#[derive(Serialize)]
struct Contour {
    closed: bool,
    knots: Vec<[f32; 6]>,
}

fn contours(path: &Path) -> Vec<Contour> {
    let mut result = vec![];
    let mut knots: Vec<[f32; 6]> = vec![];
    let mut finish = |knots: &mut Vec<[f32; 6]>| {
        if knots.len() > 1 {
            if knots[0][..2] == knots[knots.len() - 1][..2] {
                let end = knots.pop().unwrap();
                knots[0][2..4].copy_from_slice(&end[2..4]);
            }
            result.push(Contour {
                closed: true,
                knots: std::mem::take(knots),
            });
        }
        knots.clear();
    };
    for segment in path.segments() {
        let corner = |p: Point| [p.x, p.y, 0., 0., 0., 0.];
        match segment {
            PathSegment::MoveTo(p) => {
                finish(&mut knots);
                knots.push(corner(p));
            }
            PathSegment::LineTo(p) => knots.push(corner(p)),
            PathSegment::QuadTo(control, end) => {
                let start = knots.last_mut().unwrap();
                start[4] = (control.x - start[0]) * 2. / 3.;
                start[5] = (control.y - start[1]) * 2. / 3.;
                knots.push([
                    end.x,
                    end.y,
                    (control.x - end.x) * 2. / 3.,
                    (control.y - end.y) * 2. / 3.,
                    0.,
                    0.,
                ]);
            }
            PathSegment::CubicTo(a, b, end) => {
                let start = knots.last_mut().unwrap();
                start[4] = a.x - start[0];
                start[5] = a.y - start[1];
                knots.push([end.x, end.y, b.x - end.x, b.y - end.y, 0., 0.]);
            }
            PathSegment::Close => finish(&mut knots),
        }
    }
    finish(&mut knots);
    result
}

fn matrix(at: Transform) -> [f32; 6] {
    [at.sx, at.ky, at.kx, at.sy, at.tx, at.ty]
}

fn color(ink: usvg::Color, alpha: f32) -> [f32; 4] {
    let [r, g, b] = [ink.red, ink.green, ink.blue].map(|part| f32::from(part) / 255.);
    [r, g, b, alpha]
}

#[derive(Default)]
struct Reader {
    skipped: BTreeSet<&'static str>,
    parts: Vec<Value>,
}

fn one_fill(group: &usvg::Group) -> bool {
    let mut first = None;
    group.children().iter().all(|node| {
        let Node::Path(path) = node else { return false };
        let Some(fill) = path.fill() else {
            return false;
        };
        let Paint::Color(color) = fill.paint() else {
            return false;
        };
        if !path.is_visible() || path.stroke().is_some() || fill.opacity().get() < 1. {
            return false;
        }
        let shape = path.data();
        let points = shape.points();
        if shape
            .segments()
            .filter(|s| matches!(s, PathSegment::MoveTo(_)))
            .count()
            != 1
        {
            return false;
        }
        let area: f32 = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(a, b)| a.x * b.y - a.y * b.x)
            .sum();
        let key = (*color, area.is_sign_positive());
        area != 0. && *first.get_or_insert(key) == key
    })
}

impl Reader {
    fn paint(&mut self, paint: &Paint, alpha: f32, at: Transform) -> Option<Value> {
        let (kind, from, to, gradient): (_, _, _, &usvg::BaseGradient) = match paint {
            Paint::Color(c) => return Some(json!({"fill":color(*c, alpha)})),
            Paint::LinearGradient(g) => ("Linear", [g.x1(), g.y1()], [g.x2(), g.y2()], g),
            Paint::RadialGradient(g) => {
                let map = at.pre_concat(g.transform());
                let x = map.sx.hypot(map.ky);
                let y = map.kx.hypot(map.sy);
                if (x - y).abs() > 1e-5 * x.max(y)
                    || (map.sx * map.kx + map.ky * map.sy).abs() > 1e-5 * x * y
                {
                    self.skipped.insert("elliptical gradient shape");
                }
                if g.cx() != g.fx() || g.cy() != g.fy() {
                    self.skipped.insert("off-center gradient focus");
                }
                (
                    "Radial",
                    [g.cx(), g.cy()],
                    [g.cx() + g.r().get(), g.cy()],
                    g,
                )
            }
            Paint::Pattern(_) => {
                self.skipped.insert("patterns");
                return None;
            }
        };
        if gradient.spread_method() != usvg::SpreadMethod::Pad {
            self.skipped.insert("gradient repeats");
        }
        let stops: Vec<_> = gradient
            .stops()
            .iter()
            .map(|stop| {
                let [r, g, b, a] = color(stop.color(), alpha * stop.opacity().get());
                [stop.offset().get(), r, g, b, a]
            })
            .collect();
        Some(
            json!({"fill":{"gradient":kind,"from":from,"to":to,"stops":stops},
            "transform":matrix(at.pre_concat(gradient.transform()))}),
        )
    }

    fn path(&mut self, path: &usvg::Path, alpha: f32, at: Transform, layers: &mut Vec<Value>) {
        if !path.is_visible() {
            return;
        }
        let stroke_first = path.paint_order() == usvg::PaintOrder::StrokeAndFill;
        for outline in [stroke_first, !stroke_first] {
            let (mut layer, data) = if outline {
                let Some(stroke) = path.stroke() else {
                    continue;
                };
                let Some(layer) = self.paint(stroke.paint(), alpha * stroke.opacity().get(), at)
                else {
                    continue;
                };
                let pen = stroke.to_tiny_skia();
                let scale = at.sx.hypot(at.ky).max(at.sy.hypot(at.kx)).max(1.);
                let shape = path.data();
                let dashed = pen
                    .dash
                    .as_ref()
                    .and_then(|pattern| shape.dash(pattern, scale));
                let Some(line) = dashed.as_ref().unwrap_or(shape).stroke(&pen, scale) else {
                    continue;
                };
                (layer, line)
            } else {
                let Some(fill) = path.fill() else { continue };
                let Some(layer) = self.paint(fill.paint(), alpha * fill.opacity().get(), at) else {
                    continue;
                };
                if fill.rule() == usvg::FillRule::EvenOdd {
                    self.skipped.insert("even-odd fill rule");
                }
                (layer, path.data().clone())
            };
            if let Some(placed) = data.transform(at) {
                layer["path"] = json!({"contours":contours(&placed)});
                layers.push(layer);
            }
        }
    }

    fn group(
        &mut self,
        group: &usvg::Group,
        alpha: f32,
        at: Transform,
        mut part: Option<&mut Vec<Value>>,
    ) {
        let alpha = alpha * group.opacity().get();
        if group.clip_path().is_some() {
            self.skipped.insert("clipping");
        }
        if group.mask().is_some() {
            self.skipped.insert("masks");
        }
        if !group.filters().is_empty() {
            self.skipped.insert("filters");
        }
        let translucent = group.opacity().get() < 1.;
        let join = translucent && group.children().len() > 1 && one_fill(group);
        if translucent
            && !join
            && !matches!(group.children(), [Node::Path(p)] if p.stroke().is_none() || p.fill().is_none())
        {
            self.skipped.insert("group opacity at overlaps");
        }
        for (index, node) in group.children().iter().enumerate() {
            let mut own = vec![];
            let nested = !node.id().is_empty() || part.is_some();
            let layers = part.as_deref_mut().unwrap_or(&mut own);
            match node {
                Node::Group(next) => {
                    self.group(
                        next,
                        alpha,
                        at.pre_concat(next.transform()),
                        nested.then_some(layers),
                    );
                }
                Node::Path(path) => {
                    self.path(path, alpha, at, layers);
                    if join
                        && index == 0
                        && let Some(layer) = layers.last_mut()
                    {
                        layer["join"] = group.children().len().into();
                    }
                }
                Node::Text(text) => self.group(text.flattened(), alpha, at, Some(layers)),
                Node::Image(_) => {
                    self.skipped.insert("embedded images");
                }
            }
            if !own.is_empty() {
                self.parts.push(json!({"name":node.id(),"layers":own}));
            }
        }
    }
}

fn drawing(text: &str) -> Result<Value, usvg::Error> {
    let linked = AtomicBool::new(false);
    let embedded = AtomicBool::new(false);
    let tree = parse(
        text,
        usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _, _| {
                linked.store(true, Ordering::Relaxed);
                None
            }),
            resolve_data: Box::new(|_, _, _, _| {
                embedded.store(true, Ordering::Relaxed);
                None
            }),
        },
    )?;
    let size = tree.size();
    let center = Transform::from_row(1., 0., 0., -1., -size.width() / 2., size.height() / 2.);
    let mut reader = Reader::default();
    if linked.into_inner() {
        reader.skipped.insert("linked images");
    }
    if embedded.into_inner() {
        reader.skipped.insert("embedded images");
    }
    reader.group(tree.root(), 1., center, None);
    Ok(json!({"parts":reader.parts,"skipped":reader.skipped}))
}

pub fn command() -> i32 {
    let mut text = String::new();
    if io::stdin().read_to_string(&mut text).is_err() {
        return 1;
    }
    match drawing(&text) {
        Ok(value) => i32::from(serde_json::to_writer(io::stdout().lock(), &value).is_err()),
        Err(error) => {
            eprintln!("Could not read the SVG: {error}");
            1
        }
    }
}
