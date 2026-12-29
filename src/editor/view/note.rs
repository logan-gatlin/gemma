use super::{
    flower::Form,
    palette::{CHALK, HEART},
    sights::measure,
    *,
};
use gpui::PathBuilder;

const SMALL: f32 = 0.62;
const MOUSE: f32 = 52.;
const PAST: f32 = 24.;
const LINE: [(f32, f32); 2] = [(0., 14.), (18., 21.)];
const ROUND: f32 = 25.;

impl Editor {
    fn stands_empty(&self, cx: &gpui::App) -> bool {
        self.canvas_shown(cx)
            && self.popup.is_none()
            && self.file().is_some()
            && self.film.is_none()
            && !matches!(self.drag, Some(Drag::Create { .. }))
            && self.worker.ready()
            && self.worker.pending_adds(self.open_group()).next().is_none()
            && self.canvas_cards().next().is_none()
    }

    pub(super) fn empty_note(&self, cx: &gpui::App) -> Option<Div> {
        if !self.stands_empty(cx) {
            return None;
        }
        let middle = self.camera.project(Pos::default());
        let scale = SMALL * self.camera.scale();
        let paint = move |_, (), window: &mut Window, cx: &mut gpui::App| {
            let ink = rgb(CHALK).opacity(0.7);
            let thin = paper::hair(window);
            let at = |x: f32, y: f32| middle + pos(x, y) * scale;
            let form = Form::full();
            let tip = form.reach();
            let mut shape = PathBuilder::stroke(thin * 1.5);
            for seat in &form.seats {
                let edge = form.petal(*seat, 1., 0., 0.);
                let edge: Vec<_> = edge.into_iter().map(|at| middle + at * scale).collect();
                shape.add_polygon(&edge, true);
            }
            let round = (0..48).map(|n| {
                let (sin, cos) = (n as f32 * std::f32::consts::TAU / 48.).sin_cos();
                at(HEART * cos, HEART * sin)
            });
            shape.add_polygon(&round.collect::<Vec<_>>(), true);
            let mut axes = PathBuilder::stroke(thin);
            let end = tip + PAST;
            let mut from = 0.;
            while from < end {
                for (start, stop) in LINE {
                    let [a, b] = [start, stop].map(|far: f32| (from + far).clamp(HEART, end));
                    if a < b {
                        for (x, y) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                            axes.move_to(at(x * a, y * a));
                            axes.line_to(at(x * b, y * b));
                        }
                    }
                }
                from += ROUND;
            }
            for (path, ink) in [(axes, ink.opacity(0.6)), (shape, ink)] {
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            }
            let ends = [-tip, tip].map(|x| at(x, tip + 2. * PAST));
            measure("Right click".into(), ink, ends, window, cx);
        };
        let mouse = px(MOUSE * scale);
        let mouse = symbol("mouse.svg", mouse, CHALK)
            .absolute()
            .left(middle.x - mouse / 2.)
            .top(middle.y - mouse / 2.);
        let paper = canvas(|_, _, _| (), paint).absolute().inset_0();
        Some(div().absolute().inset_0().child(paper).child(mouse))
    }
}
