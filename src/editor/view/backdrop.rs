use super::{
    marks::{Pose, Sheet},
    print::Print,
    radio::Beam,
    shift::{Sway, faded},
    sights::Sight,
    *,
};
use gpui::AnyElement;
use std::time::{Duration, Instant};

#[derive(Clone, Default, PartialEq)]
struct Scenery {
    pan: Pos,
    scale: f32,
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
            sights,
            beams,
        } = self.scenery.clone();
        paper::sheet(pan, scale).child(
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
    ) -> [AnyElement; 4] {
        let pan = cards::whole(self.camera.pan, window);
        window.set_canvas(pan, self.camera.scale());
        let scenery = Scenery {
            pan,
            scale: self.camera.scale(),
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
        let now = self.pace.time;
        for wire in wires.iter().filter(|wire| wire.seen.get()) {
            let inked = self.canvas.inked(&wire.ends, now);
            if inked <= 0. {
                continue;
            }
            let course = &wire.course;
            let mut look = wire.look;
            let mut fade = inked;
            if let Some(trace) = self.value_trace() {
                let lit = trace.wires.get(&wire.ends[1]);
                look.selected = lit == Some(&true);
                look.hovered = lit == Some(&false);
                if lit.is_none() {
                    fade *= 0.2;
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
            let ends = wire.ends.clone();
            decks[wire.deck()].push((ends, print, corner, pose, sway.fade * fade));
        }
        let length = length * window.scale_factor();
        if length > 32_768. || fresh.len() >= 8 && length > 2_048. {
            let sheets = fresh.iter().map(|(print, scale)| (&print.sheet, *scale));
            Sheet::prepare(sheets, window.scale_factor());
        }
        self.canvas.blank |= blank;
        self.canvas.spent = spent;
        let [resting, floating, inner] = decks.map(|mut prints| {
            let editor = cx.weak_entity();
            let cables = canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let _ = editor.read_with(cx, |editor, _| {
                        prints.retain(|(ends, ..)| editor.canvas.links(ends));
                    });
                    for (_, print, corner, pose, fade) in &prints {
                        faded(*fade, window, |window| {
                            print.paint(bounds.origin + *corner, *pose, window, cx);
                        });
                    }
                },
            );
            cables.absolute().size_full()
        });
        let paper = match self.film {
            None => paper,
            Some(_) => gpui::Empty.into_any_element(),
        };
        let [resting, floating, inner] = [resting, floating, inner].map(|deck| {
            let layer = div().absolute().size_full();
            layer.child(deck).into_any_element()
        });
        [paper, resting, floating, inner]
    }

    pub(super) fn still_cables(&self, wires: &[Rc<Wire>], window: &mut Window) -> Div {
        let pan = cards::whole(self.camera.pan, window);
        let seen = wires.iter().filter(|wire| wire.seen.get());
        let prints: Vec<_> = seen
            .map(|wire| {
                let (course, look) = (&wire.course, wire.look);
                let path = &course.first;
                let finest = course.scale / path.scale;
                let same = |cable: &&Cable| cable.look == look && Rc::ptr_eq(&cable.path, path);
                let mut kept = course.print.borrow_mut();
                let print = match kept.as_ref().filter(same) {
                    Some(cable) => cable.print.clone(),
                    None => {
                        let print = Rc::new(Print::of(Sheet::drawn(window, |pen| {
                            path.paint(look, Pos::default(), pen);
                        })));
                        *kept = Some(Cable {
                            path: path.clone(),
                            look,
                            print: print.clone(),
                        });
                        print
                    }
                };
                let pose = Pose {
                    scale: finest,
                    finest,
                    ..Pose::STILL
                };
                (print, pan + course.corner(), pose)
            })
            .collect();
        let cables = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                for (print, corner, pose) in &prints {
                    print.paint(bounds.origin + *corner, *pose, window, cx);
                }
            },
        );
        div().absolute().size_full().child(cables.size_full())
    }
}
