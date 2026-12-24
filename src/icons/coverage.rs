use resvg::{
    tiny_skia::{
        FillRule, GradientStop, LinearGradient, Mask, Paint, Path, PathStroker, Pixmap,
        RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform,
    },
    usvg::{
        self,
        roxmltree::{Document, ParsingOptions},
    },
};
use std::{cell::RefCell, fmt::Write, ops::Range};

const LONG: usize = 32 << 10;
const MOST: usize = 16 << 20;
const COVERS: usize = 4;
const PATHS: usize = 64;
const ID: &str = "gemma-long-path-";
const SVG: &str = "http://www.w3.org/2000/svg";
const PLAIN: [&str; 14] = [
    "svg",
    "g",
    "defs",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "linearGradient",
    "radialGradient",
    "stop",
    "title",
];

struct Shape {
    data: String,
    path: Path,
    bounds: Rect,
    covers: Vec<Cover>,
}

#[derive(PartialEq)]
enum Pen {
    Fill(FillRule),
    Stroke(Stroke),
}

struct Cover {
    pen: Pen,
    transform: Transform,
    smooth: bool,
    mask: Mask,
    bounds: Rect,
}

thread_local! {
    static SHAPES: RefCell<Vec<Shape>> = RefCell::default();
}

pub fn render(
    svg: &str,
    options: &usvg::Options,
    resolvers: &usvg::Resolvers,
    (width, height): (u32, u32),
    fit: impl Fn(usvg::Size) -> Transform,
) -> Option<Pixmap> {
    let long = long_paths(svg);
    if long.is_empty() || long.len() > PATHS {
        return None;
    }
    SHAPES.with_borrow_mut(|known| {
        let (short, starts, mut shapes) = shorten(svg, &long, known)?;
        let picture = plain_tree(&short, &starts, options, resolvers).and_then(|tree| {
            let mut picture = Picture {
                map: Pixmap::new(width, height)?,
                shapes: &mut shapes,
                room: MOST,
            };
            picture.group(tree.root(), fit(tree.size()))?;
            Some(picture.map)
        });
        shapes.append(known);
        shapes.truncate(PATHS);
        let mut room = MOST;
        shapes.retain(|shape| {
            let size = shape.size();
            let fits = size <= room;
            room = if fits { room - size } else { 0 };
            fits
        });
        *known = shapes;
        picture
    })
}

fn long_paths(svg: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while svg.len() - from > LONG
        && found.len() <= PATHS
        && let Some(at) = svg[from..].find(" d=\"")
    {
        let start = from + at + 4;
        let Some(length) = svg[start..].find('"') else {
            break;
        };
        from = start + length;
        if length >= LONG {
            found.push(start..from);
        }
    }
    found
}

fn shorten(
    svg: &str,
    long: &[Range<usize>],
    known: &mut Vec<Shape>,
) -> Option<(String, Vec<usize>, Vec<Shape>)> {
    let mut shapes = Vec::with_capacity(long.len());
    let mut starts = Vec::with_capacity(long.len());
    let mut short = String::new();
    let mut from = 0;
    for (i, place) in long.iter().enumerate() {
        let data = &svg[place.clone()];
        let shape = match known.iter().position(|shape| shape.data == data) {
            Some(at) => known.remove(at),
            None => Shape::read(data)?,
        };
        short.push_str(&svg[from..place.start]);
        starts.push(short.len());
        let (l, t) = (shape.bounds.left(), shape.bounds.top());
        let (r, b) = (shape.bounds.right(), shape.bounds.bottom());
        write!(short, r#"M{l} {t}L{r} {t}L{r} {b}L{l} {b}" id="{ID}{i}"#).unwrap();
        from = place.end;
        shapes.push(shape);
    }
    short.push_str(&svg[from..]);
    Some((short, starts, shapes))
}

fn plain_tree(
    short: &str,
    starts: &[usize],
    options: &usvg::Options,
    resolvers: &usvg::Resolvers,
) -> Option<usvg::Tree> {
    let parsing = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(short, parsing).ok()?;
    let mut starts = starts.iter();
    for node in document.descendants().filter(|node| node.is_element()) {
        let tag = node.tag_name();
        if tag.namespace() != Some(SVG) || !PLAIN.contains(&tag.name()) {
            return None;
        }
        if node.attribute("id").is_some_and(|id| id.starts_with(ID)) {
            let start = node.attribute_node("d")?.range_value().start;
            if tag.name() != "path" || starts.next() != Some(&start) {
                return None;
            }
        }
    }
    if starts.next().is_some() {
        return None;
    }
    usvg::Tree::from_xmltree(&document, options, resolvers).ok()
}

impl Shape {
    fn read(data: &str) -> Option<Self> {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><path d="{data}"/></svg>"#
        );
        let tree = usvg::Tree::from_str(&svg, &Default::default(), &Default::default()).ok()?;
        let [usvg::Node::Path(path)] = tree.root().children() else {
            return None;
        };
        Some(Self {
            data: data.to_owned(),
            path: path.data().clone(),
            bounds: path.bounding_box()?,
            covers: Vec::new(),
        })
    }

    fn paint(
        &mut self,
        map: &mut Pixmap,
        mut shader: Shader<'static>,
        pen: Pen,
        transform: Transform,
        smooth: bool,
        room: &mut usize,
    ) -> Option<()> {
        let size = (map.width(), map.height());
        let same = |cover: &Cover| {
            cover.pen == pen
                && cover.transform == transform
                && cover.smooth == smooth
                && (cover.mask.width(), cover.mask.height()) == size
        };
        let cover = match self.covers.iter().position(same) {
            Some(at) => self.covers.remove(at),
            None => Cover::new(&self.path, pen, transform, smooth, size)?,
        };
        shader.transform(transform);
        let paint = Paint {
            shader,
            anti_alias: false,
            ..Paint::default()
        };
        let whole = Transform::identity();
        if paint.shader.is_opaque() {
            let mut ink = Pixmap::new(size.0, size.1)?;
            ink.fill_rect(cover.bounds, &paint, whole, None);
            cover.lay(ink.data(), map.data_mut());
        } else {
            map.fill_rect(cover.bounds, &paint, whole, Some(&cover.mask));
        }
        let bytes = cover.mask.data().len();
        if bytes <= *room {
            *room -= bytes;
            self.covers.insert(0, cover);
            self.covers.truncate(COVERS);
        }
        Some(())
    }

    fn size(&self) -> usize {
        let covers = self.covers.iter().map(|cover| cover.mask.data().len());
        self.data.capacity() + self.path.points().len() * 9 + covers.sum::<usize>()
    }
}

impl Cover {
    fn new(
        path: &Path,
        pen: Pen,
        transform: Transform,
        smooth: bool,
        (width, height): (u32, u32),
    ) -> Option<Self> {
        let outline;
        let (path, rule) = match &pen {
            Pen::Fill(rule) => (path, *rule),
            Pen::Stroke(stroke) => {
                let scale = PathStroker::compute_resolution_scale(&transform);
                let dashed = match &stroke.dash {
                    Some(dash) => Some(path.dash(dash, scale)?),
                    None => None,
                };
                outline = dashed.as_ref().unwrap_or(path).stroke(stroke, scale)?;
                (&outline, FillRule::Winding)
            }
        };
        let path = path.clone().transform(transform)?;
        let mut mask = Mask::new(width, height)?;
        mask.fill_path(&path, rule, smooth, Transform::identity());
        let area = path.bounds();
        let across = |x: f32| x.clamp(0., width as f32);
        let down = |y: f32| y.clamp(0., height as f32);
        Some(Self {
            pen,
            transform,
            smooth,
            mask,
            bounds: Rect::from_ltrb(
                across(area.left().floor() - 1.),
                down(area.top().floor() - 1.),
                across(area.right().ceil() + 1.),
                down(area.bottom().ceil() + 1.),
            )?,
        })
    }

    fn lay(&self, ink: &[u8], map: &mut [u8]) {
        let width = self.mask.width() as usize;
        let columns = self.bounds.left() as usize..self.bounds.right() as usize;
        let ink = ink.as_chunks::<4>().0;
        let map = map.as_chunks_mut::<4>().0;
        for row in self.bounds.top() as usize..self.bounds.bottom() as usize {
            let row = row * width + columns.start..row * width + columns.end;
            let covers = &self.mask.data()[row.clone()];
            for ((to, from), cover) in map[row.clone()].iter_mut().zip(&ink[row]).zip(covers) {
                match *cover {
                    0 => (),
                    255 => *to = *from,
                    cover => {
                        let cover = u16::from(cover);
                        for (to, from) in to.iter_mut().zip(from) {
                            let mixed = u16::from(*to) * (255 - cover) + u16::from(*from) * cover;
                            *to = mixed.div_ceil(256) as u8;
                        }
                    }
                }
            }
        }
    }
}

struct Picture<'a> {
    map: Pixmap,
    shapes: &'a mut [Shape],
    room: usize,
}

impl Picture<'_> {
    fn group(&mut self, group: &usvg::Group, transform: Transform) -> Option<()> {
        for node in group.children() {
            match node {
                usvg::Node::Group(group) if !group.should_isolate() => {
                    self.group(group, transform.pre_concat(group.transform()))?;
                }
                usvg::Node::Path(path) if !path.is_visible() => (),
                usvg::Node::Path(path) => self.path(path, transform)?,
                _ => return None,
            }
        }
        Some(())
    }

    fn path(&mut self, path: &usvg::Path, transform: Transform) -> Option<()> {
        let fill = |picture: &mut Self| {
            path.fill().map_or(Some(()), |fill| {
                let rule = match fill.rule() {
                    usvg::FillRule::NonZero => FillRule::Winding,
                    usvg::FillRule::EvenOdd => FillRule::EvenOdd,
                };
                picture.part(
                    path,
                    Pen::Fill(rule),
                    shader(fill.paint(), fill.opacity())?,
                    transform,
                )
            })
        };
        let stroke = |picture: &mut Self| {
            path.stroke().map_or(Some(()), |stroke| {
                picture.part(
                    path,
                    Pen::Stroke(stroke.to_tiny_skia()),
                    shader(stroke.paint(), stroke.opacity())?,
                    transform,
                )
            })
        };
        if path.paint_order() == usvg::PaintOrder::FillAndStroke {
            fill(self)?;
            stroke(self)
        } else {
            stroke(self)?;
            fill(self)
        }
    }

    fn part(
        &mut self,
        path: &usvg::Path,
        pen: Pen,
        shader: Option<Shader<'static>>,
        transform: Transform,
    ) -> Option<()> {
        let Some(shader) = shader else {
            return Some(());
        };
        let smooth = path.rendering_mode().use_shape_antialiasing();
        let widest = f32::hypot(transform.sx, transform.ky).max(transform.kx.hypot(transform.sy));
        let thin = matches!(&pen, Pen::Stroke(stroke) if stroke.width * widest <= 1.);
        let shape = match path.id().strip_prefix(ID) {
            Some(number) => Some(self.shapes.get_mut(number.parse::<usize>().ok()?)?),
            None => None,
        };
        let data = shape.as_ref().map_or(path.data(), |shape| &shape.path);
        let flat = data.bounds().width() == 0. || data.bounds().height() == 0.;
        if flat && matches!(pen, Pen::Fill(_)) {
            return Some(());
        }
        let path = match shape {
            Some(shape) if !thin => {
                return shape.paint(
                    &mut self.map,
                    shader,
                    pen,
                    transform,
                    smooth,
                    &mut self.room,
                );
            }
            Some(shape) => &shape.path,
            None => path.data(),
        };
        let paint = Paint {
            shader,
            anti_alias: smooth,
            ..Paint::default()
        };
        match pen {
            Pen::Fill(rule) => self.map.fill_path(path, &paint, rule, transform, None),
            Pen::Stroke(stroke) => self.map.stroke_path(path, &paint, &stroke, transform, None),
        }
        Some(())
    }
}

fn shader(paint: &usvg::Paint, opacity: usvg::Opacity) -> Option<Option<Shader<'static>>> {
    let color = |c: usvg::Color, opacity: usvg::Opacity| {
        resvg::tiny_skia::Color::from_rgba8(c.red, c.green, c.blue, opacity.to_u8())
    };
    let stops = |gradient: &usvg::BaseGradient| {
        let stops = gradient.stops().iter();
        (gradient.color_interpolation() == usvg::ColorInterpolation::SRGB).then(|| {
            stops
                .map(|s| {
                    GradientStop::new(s.offset().get(), color(s.color(), s.opacity() * opacity))
                })
                .collect()
        })
    };
    let spread = |gradient: &usvg::BaseGradient| match gradient.spread_method() {
        usvg::SpreadMethod::Pad => SpreadMode::Pad,
        usvg::SpreadMethod::Reflect => SpreadMode::Reflect,
        usvg::SpreadMethod::Repeat => SpreadMode::Repeat,
    };
    Some(match paint {
        usvg::Paint::Color(c) => Some(Shader::SolidColor(color(*c, opacity))),
        usvg::Paint::LinearGradient(g) => LinearGradient::new(
            (g.x1(), g.y1()).into(),
            (g.x2(), g.y2()).into(),
            stops(g)?,
            spread(g),
            g.transform(),
        ),
        usvg::Paint::RadialGradient(g) => RadialGradient::new(
            (g.fx(), g.fy()).into(),
            g.fr().get(),
            (g.cx(), g.cy()).into(),
            g.r().get(),
            stops(g)?,
            spread(g),
            g.transform(),
        ),
        usvg::Paint::Pattern(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (240, 160);

    fn flower(petals: f32) -> String {
        let point = |i: u16| {
            let turn = f32::from(i) / 3000. * std::f32::consts::TAU;
            let radius = 60. + 12. * (petals * turn).sin();
            let (x, y) = (radius * turn.cos(), radius * turn.sin());
            format!("{}{x} {y}", if i == 0 { 'M' } else { 'L' })
        };
        (0..3000).map(point).collect::<String>() + "Z"
    }

    fn svg(body: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 80">{body}</svg>"#)
    }

    fn fit(size: usvg::Size) -> Transform {
        Transform::from_scale(SIZE.0 as f32 / size.width(), SIZE.1 as f32 / size.height())
    }

    fn covered(svg: &str) -> Option<Pixmap> {
        render(svg, &Default::default(), &Default::default(), SIZE, fit)
    }

    fn check(svg: &str) {
        let tree = usvg::Tree::from_str(svg, &Default::default(), &Default::default()).unwrap();
        let mut plain = Pixmap::new(SIZE.0, SIZE.1).unwrap();
        resvg::render(&tree, fit(tree.size()), &mut plain.as_mut());
        for _ in 0..2 {
            let picture = covered(svg).unwrap();
            assert!(picture == plain, "{}", &svg[..svg.len().min(300)]);
        }
    }

    fn masks() -> Vec<*const u8> {
        SHAPES.with_borrow(|shapes| {
            let covers = shapes.iter().flat_map(|shape| &shape.covers);
            covers.map(|cover| cover.mask.data().as_ptr()).collect()
        })
    }

    #[test]
    fn long_paths_look_as_in_a_plain_drawing() {
        let (one, other) = (flower(9.), flower(14.));
        let gradient = |rest: &str| {
            format!(
                r##"<linearGradient id="g" {rest}><stop offset="0" stop-color="#fc3"/>
                <stop offset=".4" stop-color="#f45" stop-opacity=".5"/>
                <stop offset="1" stop-color="#42a"/></linearGradient>"##
            )
        };
        let user = r#"gradientUnits="userSpaceOnUse" x1="-50" y1="-20" x2="30" y2="60""#;
        let sized = r#"gradientTransform="rotate(30)" spreadMethod="reflect" x2=".3""#;
        let radial = r##"<radialGradient id="g" cx=".4" r=".3"><stop stop-color="#fff"/>
            <stop offset="1" stop-color="#05a"/></radialGradient>"##;
        let place = "translate(60 40) scale(.6 -.6)";
        let picture = |defs: &str, place: &str, a: &str, b: &str| {
            svg(&format!(
                r##"{defs}<path d="M3 3H90V9Z" fill="#0a0"/><g transform="{place}">
                <path d="{one}" {a}/><path d="{other}" {b}/></g>"##
            ))
        };
        let filled = r#"fill="url(#g)""#;
        let line = r#"fill="none" stroke="black" stroke-width="5""#;
        let dashed = r##"fill="none" stroke="#123" stroke-opacity=".6" stroke-width="4"
            stroke-dasharray="7 3" stroke-linecap="round""##;
        for svg in [
            picture(&gradient(user), place, filled, line),
            picture(&gradient(sized), place, filled, line),
            picture(radial, place, filled, dashed),
            picture(radial, "matrix(.5 .1 -.3 .4 60 40)", filled, dashed),
            picture(radial, place, r#"fill="red" fill-opacity=".3""#, line),
            picture(radial, place, line, r#"fill="url(#g)" fill-rule="evenodd""#),
            picture(radial, place, line, r#"stroke="url(#g)" stroke-width=".4""#),
            picture(radial, place, filled, r#"visibility="hidden""#),
            picture(
                radial,
                "translate(90 9)",
                filled,
                r##"shape-rendering="crispEdges" stroke="#fff" stroke-width="3" paint-order="stroke""##,
            ),
            svg(&format!(
                r##"{}<path transform="translate(9 9) scale(.5)" d="{}" fill="url(#g)"
                stroke="#000" stroke-width="2" stroke-dasharray="5 2"/>"##,
                gradient(sized),
                "M0 0C70 0 90 90 9 90S-20 20 0 0Z".repeat(1200)
            )),
            picture(&gradient(user), "translate(500 0)", filled, line),
            picture(&gradient(user), "scale(0)", filled, line),
        ] {
            check(&svg);
        }
    }

    #[test]
    fn a_long_path_never_stands_in_for_another_shape() {
        let jagged = |n: u32| {
            (0..n).fold("M0 0L100 0L100 100".to_owned(), |mut data, i| {
                write!(data, "L{} {}", 100 - 90 * i / n, 100 - 37 * (i % 2)).unwrap();
                data
            }) + "L0 100Z"
        };
        let (long, other) = (jagged(6000), jagged(7000));
        let boxes = [
            "M0 0L100 0L100 100L0 100L0 100L0 100",
            "M0 0L100 0L100 100L0 100",
            "M0 0L100 0L100 100L0 100L0 100",
            "M0 0H100V100H0Z",
        ];
        for data in boxes {
            let one =
                format!(r##"<path d="{long}" fill="#e33" transform="translate(4 9) scale(.4)"/>"##);
            let two = format!(
                r##"<path d="{other}" fill="#3a3" stroke="#000" stroke-width="3" stroke-dasharray="9 4" transform="matrix(.3 .1 -.1 .4 70 20)"/>"##
            );
            let short = format!(
                r##"<path d="{data}" fill="#36c" fill-opacity=".7" transform="translate(30 25) scale(.5)"/>"##
            );
            check(&svg(&format!("{one}{short}")));
            check(&svg(&format!("{short}{one}")));
            check(&svg(&format!(
                "{short}{two}{short}{one}{one}<rect width='9' height='7'/>"
            )));
        }
    }

    #[test]
    fn a_straight_line_has_no_inside_at_any_angle() {
        let line = |n: u32| {
            (0..n).fold("M0 0".to_owned(), |mut data, i| {
                write!(data, "L{}.{} 0", i * 37 % 100, i % 7).unwrap();
                data
            })
        };
        for turn in (0..360).step_by(17) {
            let place = |data: &str, y: u32| {
                format!(
                    r##"<path d="{data}" fill="#123" stroke="#e33" stroke-opacity=".3"
                    transform="translate(60 {y}) rotate({turn}) scale(.6)"/>"##
                )
            };
            check(&svg(&(place(&line(6000), 40) + &place(&line(90), 30))));
        }
    }

    #[test]
    fn many_long_paths_keep_their_order_up_to_a_limit() {
        let shapes: Vec<_> = (0..=PATHS).map(|i| flower(i as f32 / 8.)).collect();
        let picture = |n: usize| {
            svg(&shapes[..n]
                .iter()
                .enumerate()
                .fold(String::new(), |mut all, (i, data)| {
                    write!(
                    all,
                    r##"<path d="{data}" fill="#{:06x}" transform="translate({} 40) scale(.4)"/>"##,
                    i * 199_999 % 0xff_ffff,
                    30 + i
                )
                .unwrap();
                    all
                }))
        };
        check(&picture(PATHS));
        assert!(covered(&picture(PATHS + 1)).is_none());
        assert!(SHAPES.with_borrow(Vec::len) <= PATHS);
    }

    #[test]
    fn a_new_paint_keeps_the_coverage() {
        let shape = flower(5.);
        let picture = |paint: &str, x: u32| {
            covered(&svg(&format!(
                r#"<path transform="translate({x} 40)" d="{shape}" fill="{paint}"/>"#
            )))
            .unwrap()
        };
        SHAPES.take();
        let red = picture("red", 60);
        let first = masks();
        let blue = picture("blue", 60);
        assert_eq!((first.len(), masks()), (1, first));
        assert_eq!(red.pixel(120, 80).unwrap().red(), 255);
        assert_eq!(blue.pixel(120, 80).unwrap().blue(), 255);
        assert_ne!(picture("blue", 20).data(), blue.data());
        assert_eq!(masks().len(), 2);
    }

    #[test]
    fn everything_else_is_left_to_resvg() {
        let long = flower(7.);
        let shape = format!(r#"<path d="{long}"/>"#);
        for body in [
            r#"<path d="M0 0H9V9Z"/>"#.to_owned(),
            format!(r#"<g opacity=".5">{shape}</g>"#),
            format!(r#"<clipPath id="c">{shape}</clipPath><path d="{long}" clip-path="url(#c)"/>"#),
            format!(
                r#"<marker id="m"><path d="M0 0H9V9Z"/></marker><path d="{long}" marker-mid="url(#m)"/>"#
            ),
            format!(
                r#"<pattern id="p" width="9" height="9" patternUnits="userSpaceOnUse"><path d="M0 0H9V9Z"/>
                </pattern><path d="{long}" fill="url(#p)"/>"#
            ),
            format!(
                r##"<linearGradient id="g" color-interpolation="linearRGB"><stop/><stop offset="1"
                stop-color="red"/></linearGradient><path d="{long}" fill="url(#g)"/>"##
            ),
            format!(r##"<path id="p" d="{long}"/><use href="#p" x="30"/>"##),
            format!(r##"<g id="p">{shape}</g><use href="#p" x="30"/>"##),
            format!(r#"<style>path {{ fill: red }}</style>{shape}"#),
            format!(r#"<text> d="{long}" </text>"#),
            format!(r#"<title> d="{long}" </title><rect width="9" height="9"/>"#),
            format!(r#"<!-- d="{long}" --><rect width="9" height="9"/>"#),
            format!(r#"<g class=' d="{long}"'><rect width="9" height="9"/></g>"#),
            format!(r#"<rect width="9" height="9" d="{long}"/>"#),
            format!(r#"<x:path xmlns:x="other" d="{long}"/>"#),
            format!(r#"{shape}<path id="{ID}0" d="M0 0H9V9Z"/>"#),
            format!(r#"<!-- d="{long}" --><path id="{ID}0" d="M0 0H9V9Z"/>"#),
        ] {
            assert!(covered(&svg(&body)).is_none(), "{}", &body[..30]);
        }
    }

    #[test]
    fn what_stays_is_bounded() {
        for petals in 0..12 {
            let shape = flower(f32::from(petals as u8));
            let svg = svg(&format!(r#"<path d="{shape}" stroke="red"/>"#));
            render(
                &svg,
                &Default::default(),
                &Default::default(),
                (2048, 1024),
                fit,
            )
            .unwrap();
            let size: usize = SHAPES.with_borrow(|shapes| shapes.iter().map(Shape::size).sum());
            assert!(size > 0 && size <= MOST);
        }
    }
}
