use super::{
    cards::Slot,
    marks::{Pose, Sheet},
    *,
};
use gpui::{AnyElement, RenderImage};
use std::sync::Arc;

const DOT: f32 = 2.;

#[derive(Clone, Copy, Default, PartialEq)]
struct Scenery {
    pan: Pos,
    spacing: f32,
    dots: u32,
}

#[derive(Clone, Copy, PartialEq)]
struct Row {
    step: f32,
    dot: u32,
    width: u32,
    color: u32,
}

impl Row {
    fn image(self) -> Arc<RenderImage> {
        let radius = self.dot as f32 * 0.5;
        let [_, r, g, b] = self.color.to_be_bytes();
        let cover = |x: u32, y: u32| {
            let away = (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius);
            ((radius + 0.5 - away).clamp(0., 1.) * 255.).round() as u8
        };
        let mut pixels = image::RgbaImage::new(self.width + self.dot, self.dot);
        for left in (0..).map(|i| (i as f32 * self.step).round() as u32) {
            if left >= self.width {
                break;
            }
            for (x, y) in (0..self.dot).flat_map(|x| (0..self.dot).map(move |y| (x, y))) {
                pixels.put_pixel(left + x, y, image::Rgba([b, g, r, cover(x, y)]));
            }
        }
        Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
    }
}

#[derive(Default)]
pub(super) struct Backdrop {
    scenery: Scenery,
    row: Option<(Row, Arc<RenderImage>)>,
}

impl Backdrop {
    fn row(&mut self, window: &Window) -> Arc<RenderImage> {
        let pixels = window.scale_factor();
        let row = Row {
            step: self.scenery.spacing * pixels,
            dot: (DOT * pixels).round().max(1.) as u32,
            width: (f32::from(window.viewport_size().width) * pixels).ceil() as u32,
            color: self.scenery.dots,
        };
        match &self.row {
            Some((made, image)) if *made == row => image.clone(),
            _ => {
                let image = row.image();
                self.row = Some((row, image.clone()));
                image
            }
        }
    }
}

impl Render for Backdrop {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = self.row(window);
        let scenery = self.scenery;
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let pixels = window.scale_factor();
                let extent = row.size(0).map(|v| px(v.0 as f32 / pixels));
                let start = scenery
                    .pan
                    .map(|v| px(f32::from(v).rem_euclid(scenery.spacing)));
                window.paint_layer(|window| {
                    let mut y = start.y;
                    while y < bounds.size.height {
                        let at = Bounds::new(bounds.origin + point(start.x, y), extent);
                        let _ =
                            window.paint_image(at, at, Default::default(), row.clone(), 0, false);
                        y += px(scenery.spacing);
                    }
                });
            },
        )
        .size_full()
    }
}

pub(in crate::editor) struct Cable {
    path: Rc<WirePath>,
    look: Look,
    pan: Pos,
    sheet: Option<Rc<Sheet>>,
}

impl Render for Cable {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut draw = || {
            Sheet::drawn(window, |pen| {
                self.path.paint(self.look, Pos::default(), pen)
            })
        };
        let sheet = self.sheet.get_or_insert_with(|| draw().into()).clone();
        let pan = self.pan;
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| sheet.paint(bounds.origin + pan, Pose::STILL, window, cx),
        )
        .size_full()
    }
}

impl Editor {
    pub(super) fn backdrop(&mut self, wires: &[Wire], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let pan = self.camera.pan;
        let mut spacing = GRID * self.camera.scale();
        while spacing < 11. {
            spacing *= 2.;
        }
        let scenery = Scenery {
            pan,
            spacing,
            dots: if self.open_group().is_some() {
                group::DOTS
            } else {
                0x2c3039
            },
        };
        let backdrop = &mut self.canvas.backdrop;
        let same = backdrop.view.update(cx, |backdrop, _| {
            std::mem::replace(&mut backdrop.scenery, scenery) == scenery
        });
        let mut parts = vec![backdrop.show(same, false)];
        let mut old = std::mem::take(&mut self.canvas.cables);
        for Wire { to, path, look, .. } in wires.iter().filter(|wire| wire.seen) {
            let kept = old.remove(to);
            let new = || Cable {
                path: path.clone(),
                look: *look,
                pan,
                sheet: None,
            };
            let mut slot = kept.unwrap_or_else(|| Slot::new(cx.new(|_| new())));
            let same = slot.view.update(cx, |cable, _| {
                let drawn = Rc::ptr_eq(&cable.path, path) && cable.look == *look;
                if !drawn {
                    *cable = new();
                }
                drawn && std::mem::replace(&mut cable.pan, pan) == pan
            });
            parts.push(slot.show(same, false));
            self.canvas.cables.insert(to.clone(), slot);
        }
        parts
    }
}
