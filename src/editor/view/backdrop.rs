use super::{
    marks::{Pose, Sheet},
    print::Print,
    radio::Beam,
    shift::{Sway, faded},
    sights::Sight,
    *,
};
use std::time::{Duration, Instant};

#[derive(Clone, Default, PartialEq)]
struct Scenery {
    pan: Pos,
    scale: f32,
    inside: bool,
    sights: Vec<Sight>,
    beams: Vec<Beam>,
}

#[derive(Default)]
pub(super) struct Backdrop {
    scenery: Scenery,
}

impl Render for Backdrop {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let Scenery {
            pan,
            scale,
            inside,
            sights,
            beams,
        } = self.scenery.clone();
        paper::sheet(pan, scale, inside).child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    for sight in sights {
                        sight.paint(pan, scale, bounds, window, cx);
                    }
                    for beam in &beams {
                        beam.paint(bounds.origin, window);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}

pub(in crate::editor) struct Cable {
    path: Rc<WirePath>,
    look: Look,
    print: Rc<Print>,
}

impl Editor {
    pub(super) fn backdrop(
        &mut self,
        wires: &[Rc<Wire>],
        (sights, beams): (Vec<Sight>, Vec<Beam>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Div; 3] {
        let pan = cards::whole(self.camera.pan, window);
        window.set_canvas(pan, self.camera.scale());
        let scenery = Scenery {
            pan,
            scale: self.camera.scale(),
            inside: self.open_group().is_some(),
            sights,
            beams,
        };
        let backdrop = &mut self.canvas.backdrop;
        let same = backdrop.view.update(cx, |backdrop, _| {
            let same = backdrop.scenery == scenery;
            backdrop.scenery = scenery;
            same
        });
        let paper = backdrop.show(same, false);
        let mut decks = [vec![], vec![], vec![]];
        let mut fresh = vec![];
        let mut length = 0.;
        let (most, mut spent, mut blank) = (cards::room(cx) / 2, Duration::ZERO, false);
        for wire in wires.iter().filter(|wire| wire.seen.get()) {
            let course = &wire.course;
            let mut look = wire.look;
            let mut fade = 1.;
            if let Some(trace) = self.value_trace() {
                let lit = trace.wires.get(&wire.ends[1]);
                look.selected = lit == Some(&true);
                look.hovered = lit == Some(&false);
                if lit.is_none() {
                    fade = 0.2;
                }
            }
            let plain = !look.selected && !look.hovered;
            let path = if plain { &course.first } else { course.path() };
            let finest = course.scale / path.scale;
            let inner = wire.gathers && wire.sway.is_some();
            let same = |cable: &&Cable| cable.look == look && Rc::ptr_eq(&cable.path, path);
            let mut kept = course.print.borrow_mut();
            let print = match kept.as_ref().filter(same) {
                Some(cable) => cable.print.clone(),
                None if inner && spent >= most => {
                    blank = true;
                    continue;
                }
                None => {
                    let start = Instant::now();
                    let print = Print::of(Sheet::drawn(window, |pen| {
                        path.paint(look, Pos::default(), pen);
                    }));
                    if inner {
                        print.cut(finest, window);
                        spent += start.elapsed();
                    }
                    let print = Rc::new(print);
                    if !inner && wire.sway.is_none() {
                        length += path.length() * course.scale;
                        fresh.push((print.clone(), finest));
                    }
                    *kept = Some(Cable {
                        path: path.clone(),
                        look,
                        print: print.clone(),
                    });
                    print
                }
            };
            let sway = wire.sway.unwrap_or(Sway::STILL);
            let pose = Pose {
                scale: sway.view.scale() * finest,
                finest,
                ..Pose::STILL
            };
            let corner = if plain {
                course.corner()
            } else {
                Pos::default()
            };
            let corner = pan + sway.view.pan + corner * sway.view.scale();
            let print = (print, corner, pose, sway.fade * fade);
            decks[wire.deck()].push(print);
        }
        let length = length * window.scale_factor();
        if length > 32_768. || fresh.len() >= 8 && length > 2_048. {
            let sheets = fresh.iter().map(|(print, scale)| (&print.sheet, *scale));
            Sheet::prepare(sheets, window.scale_factor());
        }
        self.canvas.blank |= blank;
        self.canvas.spent = spent;
        let [resting, floating, inner] = decks.map(|prints| {
            let cables = canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    for (print, corner, pose, fade) in &prints {
                        faded(*fade, window, |window| {
                            print.paint(bounds.origin + *corner, *pose, window, cx);
                        });
                    }
                },
            );
            cables.absolute().size_full()
        });
        let layer = || div().absolute().size_full();
        let laid = self.film.is_none();
        let paper = layer().when(laid, |s| {
            s.child(paper).children(self.unfolded_under(window, cx))
        });
        [
            paper.child(resting),
            layer().child(floating),
            layer().child(inner),
        ]
    }
}
