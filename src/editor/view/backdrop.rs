use super::*;
use gpui::{AnyElement, Entity, RenderImage, StyleRefinement};
use std::sync::Arc;

const DOT: f32 = 2.;

#[derive(Clone, Default, PartialEq)]
struct Scenery {
    pan: Pos,
    spacing: f32,
    dots: u32,
    cables: Vec<(WirePath, Look)>,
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
    scenery: Rc<Scenery>,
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
        let scenery = self.scenery.clone();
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
                for (path, look) in &scenery.cables {
                    path.paint(*look, bounds.origin + scenery.pan, window);
                }
            },
        )
        .size_full()
    }
}

impl Editor {
    pub(super) fn backdrop(&self, wires: &[Wire], cx: &mut Context<Self>) -> AnyElement {
        let camera = self.camera;
        let mut spacing = GRID * camera.scale();
        while spacing < 11. {
            spacing *= 2.;
        }
        let scenery = Scenery {
            pan: camera.pan,
            spacing,
            dots: if self.open_group().is_some() {
                group::DOTS
            } else {
                0x2c3039
            },
            cables: wires
                .iter()
                .filter(|wire| wire.seen)
                .map(|wire| (wire.path.clone(), wire.look))
                .collect(),
        };
        let backdrop: &Entity<Backdrop> = &self.canvas.backdrop;
        let view = gpui::AnyView::from(backdrop.clone());
        if *backdrop.read(cx).scenery == scenery {
            view.cached(StyleRefinement::default().size_full())
                .into_any_element()
        } else {
            backdrop.update(cx, |backdrop, _| backdrop.scenery = scenery.into());
            view.into_any_element()
        }
    }
}
