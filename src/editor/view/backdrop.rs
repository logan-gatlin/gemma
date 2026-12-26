use super::{
    marks::{Pose, Sheet},
    print::Print,
    radio::Beam,
    sights::Sight,
    *,
};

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
    ) -> [Div; 2] {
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
        let mut old = std::mem::take(&mut self.canvas.cables);
        let mut decks = [vec![], vec![]];
        for wire in wires.iter().filter(|wire| wire.seen) {
            let Wire {
                to, course, look, ..
            } = wire;
            let plain = !look.selected && !look.hovered;
            let path = if plain { &course.first } else { &course.path };
            let kept = old.remove(to);
            let same = |cable: &Cable| cable.look == *look && Rc::ptr_eq(&cable.path, path);
            let cable = match kept {
                Some(cable) if same(&cable) => cable,
                _ => Cable {
                    path: path.clone(),
                    look: *look,
                    print: Rc::new(Print::of(Sheet::drawn(window, |pen| {
                        path.paint(*look, Pos::default(), pen);
                    }))),
                },
            };
            let pose = Pose {
                scale: course.path.scale / path.scale,
                ..Pose::STILL
            };
            decks[usize::from(wire.afloat)].push((cable.print.clone(), pan, pose));
            self.canvas.cables.insert(to.clone(), cable);
        }
        let [resting, floating] = decks.map(|prints| {
            let cables = canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    for (print, corner, pose) in &prints {
                        print.paint(bounds.origin + *corner, *pose, window, cx);
                    }
                },
            );
            cables.absolute().size_full()
        });
        let layer = || div().absolute().size_full();
        let laid = self.film.is_none() && !self.sheer;
        let paper = layer().when(laid, |s| s.child(paper));
        [paper.child(resting), layer().child(floating)]
    }
}
