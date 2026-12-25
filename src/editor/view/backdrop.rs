use super::{
    marks::{Pose, Sheet},
    print::Print,
    sights::Sight,
    *,
};

#[derive(Clone, Default, PartialEq)]
struct Scenery {
    pan: Pos,
    scale: f32,
    inside: bool,
    sights: Vec<Sight>,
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
        } = self.scenery.clone();
        paper::sheet(pan, scale, inside).child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    for sight in sights {
                        sight.paint(pan, scale, bounds, window, cx);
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
    pub(super) fn ground(&self, cx: &gpui::App) -> Div {
        let raised = self.raised(Instant::now(), cx);
        paper::sheet(
            self.camera.pan,
            self.camera.scale(),
            self.open_group().is_some(),
        )
        .when(raised > 0., |s| s.child(paper::plain().opacity(raised)))
    }

    pub(super) fn backdrop(
        &mut self,
        wires: &[Wire],
        sights: Vec<Sight>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let pan = cards::whole(self.camera.pan, window);
        let scenery = Scenery {
            pan,
            scale: self.camera.scale(),
            inside: self.open_group().is_some(),
            sights,
        };
        let backdrop = &mut self.canvas.backdrop;
        let same = backdrop.view.update(cx, |backdrop, _| {
            let same = backdrop.scenery == scenery;
            backdrop.scenery = scenery;
            same
        });
        let paper = backdrop.show(same, false);
        let mut old = std::mem::take(&mut self.canvas.cables);
        let mut prints = vec![];
        for Wire { to, path, look, .. } in wires.iter().filter(|wire| wire.seen) {
            let kept = old.remove(to);
            let kept = kept.filter(|cable| Rc::ptr_eq(&cable.path, path) && cable.look == *look);
            let cable = kept.unwrap_or_else(|| {
                let sheet = Sheet::drawn(window, |pen| path.paint(*look, Pos::default(), pen));
                Cable {
                    path: path.clone(),
                    look: *look,
                    print: Rc::new(Print::of(sheet)),
                }
            });
            prints.push(cable.print.clone());
            self.canvas.cables.insert(to.clone(), cable);
        }
        let cables = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                for print in prints {
                    print.paint(bounds.origin + pan, Pose::STILL, window, cx);
                }
            },
        );
        div()
            .absolute()
            .size_full()
            .when(self.film.is_none(), |s| s.child(paper))
            .child(cables.absolute().size_full())
    }
}
