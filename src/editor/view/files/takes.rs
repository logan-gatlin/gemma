use super::{browser::PRINT, *};
use crate::editor::{
    disk::PATIENCE,
    history::Way,
    layout::PORT_STEP,
    plugs::seats,
    projects,
    shoot::{Film, Inserted, Photo, Shot},
};
use gemma::{Endpoint, Shape};
use std::sync::{Arc, LazyLock};

const USUAL: f64 = 10.;
pub(in crate::editor) const CEL: &str = "@gemma/graphics#cel";
const SHEET: &str = "image";
const LAYER: &str = "drawing";

impl Editor {
    pub(in crate::editor::view) fn picture_given(
        &self,
        card: &str,
        at: Pos,
    ) -> Option<(Endpoint, Option<String>)> {
        let layout = self.layouts.get(card)?;
        let spec = self.worker.snapshot.interfaces.get(card)?;
        let outputs = spec.outputs.iter().enumerate();
        let pictures = outputs.filter(|(_, (_, shape))| matches!(shape, Shape::Texture));
        let pictures: Vec<_> = pictures.map(|(row, (port, _))| (row, port)).collect();
        let local = self.camera.unproject(at) - *self.positions.get(card)?;
        let aimed = pictures.iter().find(|(row, _)| {
            let far = local - layout.ports.offset(false, *row);
            far.y.abs() < px(0.5 * PORT_STEP)
        });
        let (_, port) = aimed.or(pictures.first())?;
        let several = pictures.len() > 1;
        let name = several.then(|| spec.label(false, port).to_owned());
        let from = Endpoint {
            node: card.to_owned(),
            port: (*port).clone(),
        };
        let from = self.worker.snapshot.routes.source(&from)?;
        Some((from.clone(), name))
    }

    pub(in crate::editor::view) fn drawing_given(&self, card: &str) -> Option<Endpoint> {
        let cel = self.worker.library.get(CEL).filter(|cel| cel.listed)?;
        let layer = &cel.interface.groups.get(LAYER)?.shape;
        let spec = self.worker.snapshot.interfaces.get(card)?;
        let mut outputs = spec.outputs.iter();
        let (port, _) = outputs.find(|(_, shape)| seats(layer, shape))?;
        Some(Endpoint {
            node: card.to_owned(),
            port: port.clone(),
        })
    }

    pub(in crate::editor::view) fn sheet_of(&self, drawing: &Endpoint) -> Option<Endpoint> {
        let snapshot = &self.worker.snapshot;
        let mut wires = snapshot.graph.connections.iter();
        let alone = |id: &str| {
            let wires = snapshot.graph.connections.iter();
            let layers = wires.filter(|wire| wire.to.node == id && wire.to.port.starts_with(LAYER));
            layers.count() == 1
        };
        let wire = wires.find(|wire| {
            let cel = self.node_kind(&wire.to.node) == Some(CEL);
            wire.from == *drawing && cel && alone(&wire.to.node)
        })?;
        Some(sheet(&wire.to.node))
    }

    pub(in crate::editor::view) fn lay_on_cel(
        &mut self,
        errand: Errand,
        drawing: Endpoint,
        view: gpui::Size<Pixels>,
    ) {
        let (Some(at), Some(layout)) = (
            self.positions.get(&drawing.node).copied(),
            self.layouts.get(&drawing.node),
        ) else {
            return;
        };
        let bounds = layout.footprint() + at;
        let (_, room) = self.shape_of(CEL, None);
        let aim = point(
            bounds.right() + room.size.width * 0.5 + px(2. * PORT_STEP),
            bounds.center().y,
        );
        let at = self.initial_position(CEL, aim, view);
        self.reveal_new(CEL, None, at, view);
        self.unshot = Some((errand, None));
        let canvas = self.open_group().map(str::to_owned);
        let edit = Edit::adding(canvas, CEL.into(), at);
        let wire = WireSource::Output(drawing);
        self.worker.queue(Edit::Plug(Box::new(edit), vec![wire]));
    }

    pub(in crate::editor::view) fn shoot_new_cel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((errand, Some(cel))) = self.unshot.take_if(|(_, cel)| cel.is_some()) {
            self.begin_order(errand, sheet(&cel), window, cx);
            if self.file_bar.read(cx).flow.errand() == Some(errand) {
                self.wanted = Some(Inserted {
                    laid: self.history.last(),
                });
            }
        }
    }

    pub(in crate::editor::view) fn take_back_cel(&mut self, cx: &mut Context<Self>) {
        if self.file_bar.read(cx).flow.errand().is_some() {
            return;
        }
        let laid = self.wanted.take().and_then(|order| order.laid);
        if laid.is_some() && laid == self.history.last() {
            self.travel(Way::Undo, cx);
        }
    }

    pub(in crate::editor::view) fn begin_order(
        &mut self,
        errand: Errand,
        from: Endpoint,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = match errand {
            Errand::Film => "Films",
            Errand::Page => "Web pages",
            _ => "Pictures",
        };
        let wish = Wish {
            errand,
            kind: kind.into(),
            endings: vec![errand.ending().into()],
        };
        self.browse_files(wish, String::new(), Some(from), window, cx);
    }

    pub(super) fn prepare_order(
        &mut self,
        errand: Errand,
        from: Endpoint,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (String, Option<Film>) {
        let title = projects::title(self.file().unwrap_or(Path::new("")));
        let root = self.worker.snapshot.project.root.clone();
        if errand == Errand::Film {
            let shown = from.clone();
            let feeds = self.worker.ask(move |live| live.feeds(&shown));
            let graph = self.capture(&self.worker.snapshot.graph).graph;
            let prepare = move || {
                let feeds = feeds
                    .recv_timeout(PATIENCE)
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())?;
                Ok((graph, feeds))
            };
            let film: Film = Arc::new(LazyLock::new(Box::new(prepare)));
            let shot = Shot {
                root,
                from,
                work: film.clone(),
            };
            let ware = Ware::Film(Arc::new(shot), self.film_length());
            self.browser
                .update(cx, |browser, _| browser.goods = Some(Ok(ware)));
            return (title, Some(film));
        }
        let still = self.worker.photo(from.clone());
        let photo: Photo = Arc::new(LazyLock::new(Box::new(move || {
            still.recv().unwrap_or_default()
        })));
        if errand == Errand::Picture {
            let shot = Shot {
                root,
                from,
                work: photo,
            };
            self.browser.update(cx, |browser, _| {
                browser.goods = Some(Ok(Ware::Picture(Arc::new(shot))))
            });
            return (title, None);
        }
        let card = (self.pictured().as_ref() != Some(&from)).then(|| {
            let snapshot = &self.worker.snapshot;
            let mut nodes = snapshot.graph.nodes.iter();
            let node = nodes.find(|node| node.id == from.node)?;
            Some(self.worker.title(snapshot, node).to_owned())
        });
        let title = match card.flatten() {
            Some(card) => format!("{title} {card}"),
            None => title,
        };
        let room = (PRINT * window.scale_factor()).round() as u32;
        let woven = self.plan_web(from, Some(photo), room);
        let plan = |leash: &_| woven.web(leash).map(|web| Ware::Page(Arc::new(web)));
        self.browser
            .update(cx, |browser, cx| browser.weigh(plan, cx));
        (title, None)
    }

    pub(in crate::editor) fn film_length(&self) -> f64 {
        self.lasting.unwrap_or(USUAL)
    }
}

fn sheet(cel: &str) -> Endpoint {
    Endpoint {
        node: cel.to_owned(),
        port: SHEET.into(),
    }
}

pub(super) fn free(folder: &Path, name: &str, suffix: &str) -> String {
    let name = if name.is_empty() { "Untitled" } else { name };
    let names = (2..).map(|n| format!("{name} {n}"));
    let mut names = std::iter::once(name.to_owned()).chain(names);
    let free = |name: &String| !folder.join(format!("{name}{suffix}")).exists();
    names.find(free).expect("endless names")
}
