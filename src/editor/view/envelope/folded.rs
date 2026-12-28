use super::*;
use gpui::RenderImage;
use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
use std::{cell::RefCell, collections::VecDeque, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
struct Key {
    paper: u32,
    height: f32,
    lift: f32,
    full: bool,
    tiny: bool,
    split: bool,
}

struct Folded {
    key: Key,
    back: Arc<RenderImage>,
    front: Option<Arc<RenderImage>>,
}

thread_local! {
    static PAPERS: RefCell<VecDeque<Folded>> = const { RefCell::new(VecDeque::new()) };
}

impl Folded {
    fn new(envelope: &Envelope, key: Key) -> Self {
        let scale = if key.tiny { 0.5_f32 } else { 1.5 }.min(2048. / (key.height + 4.));
        let w = (W * scale).ceil().max(1.) as u32;
        let h = ((key.height + 4.) * scale).ceil() as u32;
        let transform = Transform::from_scale(w as f32 / W, h as f32 / (key.height + 4.));
        let layer = |back: bool| {
            let mut sheet = Pixmap::new(w, h).unwrap();
            let mut lay = |edge: &[[f32; 2]], color: u32, width: f32| {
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
                lay(&edge.map(|[x, y]| [x, y + 4.]), 0x05112254, 0.);
                lay(&edge, envelope.dark() << 8 | 255, 0.);
            }
            if !back || !key.split {
                envelope.folds(key.lift, key.height, 0., key.tiny, lay);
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
    let key = Key {
        paper: envelope.paper,
        height: envelope.height,
        lift,
        full: envelope.full,
        tiny,
        split: !envelope.slips.is_empty() || envelope.count > 2,
    };
    let (back, front) = PAPERS.with_borrow_mut(|cache| {
        let item = cache
            .iter()
            .position(|entry| entry.key == key)
            .and_then(|i| cache.remove(i))
            .unwrap_or_else(|| Folded::new(envelope, key));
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
