use super::*;
use gpui::RenderImage;
use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::{cell::RefCell, collections::VecDeque, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
struct Key {
    paper: u32,
    height: f32,
    lift: f32,
    full: bool,
    tiny: bool,
    split: bool,
    contents: Option<u64>,
}

struct Folded {
    key: Key,
    back: Arc<RenderImage>,
    front: Option<Arc<RenderImage>>,
}

thread_local! {
    static PAPERS: RefCell<VecDeque<Folded>> = const { RefCell::new(VecDeque::new()) };
}

fn contents(envelope: &Envelope) -> u64 {
    let mut hash = DefaultHasher::new();
    (
        envelope.count,
        envelope.paper,
        envelope.full,
        envelope.height.to_bits(),
    )
        .hash(&mut hash);
    for slip in &envelope.slips {
        (
            &slip.name,
            slip.accent,
            slip.plot(),
            slip.nested.as_deref().map(contents),
        )
            .hash(&mut hash);
    }
    hash.finish()
}

fn print_slips(
    envelope: &Envelope,
    key: Key,
    sheet: &mut Pixmap,
    transform: Transform,
    window: &mut Window,
) {
    let plane = Plane {
        origin: Pos::default(),
        scale: 1.,
        angle: 0.,
    };
    let slips = marks::Sheet::drawn(window, |pen| {
        envelope.slips(plane, None, key.lift, key.tiny, pen)
    });
    for (at, shape) in slips.shapes() {
        let mut path = PathBuilder::new();
        let mut polygon = |edge: &[Pos]| {
            path.move_to(edge[0].x.into(), edge[0].y.into());
            for p in &edge[1..] {
                path.line_to(p.x.into(), p.y.into());
            }
            path.close();
        };
        match &shape.outline {
            marks::Outline::Polygon(edge) => polygon(edge),
            marks::Outline::Bars(bars) => bars.iter().for_each(|edge| polygon(edge)),
            marks::Outline::Drawn(steps, [sx, sy]) => {
                let x = |v: f64| f32::from(at.x) + v as f32 * sx;
                let y = |v: f64| f32::from(at.y) + v as f32 * sy;
                for step in &**steps {
                    match *step {
                        Segment::MoveTo { x: a, y: b } => path.move_to(x(a), y(b)),
                        Segment::LineTo { x: a, y: b } => path.line_to(x(a), y(b)),
                        Segment::Quadratic { x1, y1, x: a, y: b } => {
                            path.quad_to(x(x1), y(y1), x(a), y(b))
                        }
                        Segment::CurveTo {
                            x1,
                            y1,
                            x2,
                            y2,
                            x: a,
                            y: b,
                        } => path.cubic_to(x(x1), y(y1), x(x2), y(y2), x(a), y(b)),
                        Segment::ClosePath => path.close(),
                    }
                }
            }
            _ => continue,
        }
        let Some(path) = path.finish() else { continue };
        let color = u32::from(gpui::Rgba::from(shape.color.as_solid().unwrap()));
        let [r, g, b, a] = color.to_be_bytes();
        let mut paint = Paint::default();
        paint.set_color_rgba8(b, g, r, a);
        sheet.fill_path(&path, &paint, FillRule::Winding, transform, None);
    }
}

impl Folded {
    fn new(envelope: &Envelope, key: Key, window: &mut Window) -> Self {
        let scale = if key.tiny { 0.5_f32 } else { 1.5 }.min(2048. / (key.height + 4.));
        let w = (W * scale).ceil().max(1.) as u32;
        let h = ((key.height + 4.) * scale).ceil() as u32;
        let transform = Transform::from_scale(w as f32 / W, h as f32 / (key.height + 4.));
        let mut layer = |back: bool| {
            let mut sheet = Pixmap::new(w, h).unwrap();
            let lay = |sheet: &mut Pixmap, edge: &[[f32; 2]], color: u32, width: f32| {
                let mut path = PathBuilder::new();
                path.move_to(edge[0][0], edge[0][1]);
                for &[x, y] in &edge[1..] {
                    path.line_to(x, y);
                }
                let [r, g, b, a] = color.to_be_bytes();
                let mut paint = Paint::default();
                paint.set_color_rgba8(b, g, r, a);
                if width > 0. {
                    let stroke = Stroke {
                        width,
                        ..Stroke::default()
                    };
                    sheet.stroke_path(&path.finish().unwrap(), &paint, &stroke, transform, None);
                } else {
                    path.close();
                    sheet.fill_path(
                        &path.finish().unwrap(),
                        &paint,
                        FillRule::Winding,
                        transform,
                        None,
                    );
                }
            };
            if back {
                let edge = envelope.back();
                lay(&mut sheet, &edge.map(|[x, y]| [x, y + 4.]), 0x05112254, 0.);
                lay(&mut sheet, &edge, envelope.dark() << 8 | 255, 0.);
                if key.contents.is_some() {
                    print_slips(envelope, key, &mut sheet, transform, window);
                }
            }
            if !back || !key.split {
                envelope.folds(key.lift, key.height, 0., key.tiny, |edge, color, width| {
                    lay(&mut sheet, edge, color, width)
                });
            }
            let pixels = image::RgbaImage::from_raw(w, h, sheet.take_demultiplied()).unwrap();
            Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
        };
        Self {
            key,
            back: layer(true),
            front: key.split.then(|| layer(false)),
        }
    }
}

pub(super) fn paint(
    envelope: &Envelope,
    p: Plane,
    lift: f32,
    tiny: bool,
    rim: Option<Hsla>,
    pen: &mut Pen,
) {
    let filled = !envelope.slips.is_empty() || envelope.count > 2;
    let flat = filled && envelope.comparing && pen.window.element_opacity() < 1.;
    let key = Key {
        paper: envelope.paper,
        height: envelope.height,
        lift,
        full: envelope.full,
        tiny,
        split: filled && !flat,
        contents: flat.then(|| contents(envelope)),
    };
    let (back, front) = PAPERS.with_borrow_mut(|cache| {
        let item = cache
            .iter()
            .position(|entry| entry.key == key)
            .and_then(|i| cache.remove(i))
            .unwrap_or_else(|| Folded::new(envelope, key, pen.window));
        let pictures = (item.back.clone(), item.front.clone());
        cache.push_front(item);
        cache.truncate(32);
        pictures
    });
    let bounds = Bounds::new(
        p.origin,
        size(px(W * p.scale), px((envelope.height + 4.) * p.scale)),
    );
    pen.image(bounds, back);
    if let Some(front) = front {
        envelope.slips(p, rim, lift, tiny, pen);
        pen.image(bounds, front);
    }
}
