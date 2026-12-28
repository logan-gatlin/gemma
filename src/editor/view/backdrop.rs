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
            .size_full(),
        )
    }
}

const AWAY: usize = 4096;

pub(in crate::editor) struct Cable {
    path: Rc<WirePath>,
    look: Look,
    print: Rc<Print>,
}

impl Editor {
    pub(super) fn backdrop(
        &mut self,
        wires: &[Wire],
        (sights, beams): (Vec<Sight>, Vec<Beam>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Div; 3] {
        let pan = cards::whole(self.camera.pan, window);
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
        let cables = &mut self.canvas.cables;
        let mut decks = [vec![], vec![], vec![]];
        let (most, mut spent, mut blank) = (cards::room(cx) / 2, Duration::ZERO, false);
        for wire in wires.iter().filter(|wire| wire.seen) {
            let Wire {
                to, course, look, ..
            } = wire;
            let plain = !look.selected && !look.hovered;
            let path = if plain { &course.first } else { &course.path };
            let finest = course.path.scale / path.scale;
            let inner = wire.gathers && wire.sway.is_some();
            let same = |cable: &&Cable| cable.look == *look && Rc::ptr_eq(&cable.path, path);
            let print = match cables.get(to).filter(same) {
                Some(cable) => cable.print.clone(),
                None if inner && spent >= most => {
                    blank = true;
                    continue;
                }
                None => {
                    let start = Instant::now();
                    let print = Print::of(Sheet::drawn(window, |pen| {
                        path.paint(*look, Pos::default(), pen);
                    }));
                    if inner {
                        print.cut(finest, window);
                        spent += start.elapsed();
                    }
                    let print = Rc::new(print);
                    let cable = Cable {
                        path: path.clone(),
                        look: *look,
                        print: print.clone(),
                    };
                    cables.insert(to.clone(), cable);
                    print
                }
            };
            let sway = wire.sway.unwrap_or(Sway::STILL);
            let pose = Pose {
                scale: sway.view.scale() * finest,
                finest,
                ..Pose::STILL
            };
            let print = (print, pan + sway.view.pan, pose, sway.fade);
            decks[wire.deck()].push(print);
        }
        self.canvas.blank |= blank;
        self.canvas.spent = spent;
        if cables.len() > AWAY {
            let shown: HashSet<_> = wires.iter().map(|wire| &wire.to).collect();
            cables.retain(|to, _| shown.contains(to));
        }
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
        let paper = layer().when(laid, |s| s.child(paper));
        [
            paper.child(resting),
            layer().child(floating),
            layer().child(inner),
        ]
    }
}
