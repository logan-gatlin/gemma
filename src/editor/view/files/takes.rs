use super::*;
use crate::editor::{
    disk::{PATIENCE, is_folder},
    history::Way,
    layout::PORT_STEP,
    plugs::seats,
    projects,
    shoot::Order,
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
        let pictures = outputs.filter(|(_, (_, shape))| matches!(shape, Shape::Texture { .. }));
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
        let layer = &cel.interface.variadic.get(LAYER)?.shape;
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
            if let Some(order) = &mut self.wanted {
                order.laid = self.history.last();
            }
        }
    }

    pub(in crate::editor::view) fn take_back_cel(&mut self, cx: &mut Context<Self>) {
        if self.file_bar.read(cx).flow.errand().is_some() {
            return;
        }
        let laid = self.wanted.as_mut().and_then(|order| order.laid.take());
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
        self.drop_all();
        self.file_bar
            .update(cx, |bar, cx| bar.choose(errand, window, cx));
        let project = self.file().map(Path::to_owned).unwrap_or_default();
        let (kind, usual) = match errand {
            Errand::Film => ("Films", dirs::video_dir()),
            _ => ("Pictures", dirs::picture_dir()),
        };
        let wish = Wish {
            errand,
            kind: kind.into(),
            endings: vec![errand.ending().into()],
        };
        let node = from.node.clone();
        let feeds =
            (errand == Errand::Film).then(|| self.worker.ask(move |live| live.feeds(&node)));
        let photo = (errand == Errand::Picture).then(|| {
            let from = from.clone();
            let photo = self
                .worker
                .ask(move |live| live.photo(&from).ok().flatten());
            let photo = Box::new(move || photo.recv().ok().flatten());
            Arc::new(LazyLock::new(photo as _))
        });
        self.wanted = Some(Order {
            from,
            photo,
            laid: None,
        });
        let last = self.film_length();
        let start = move || {
            let known = projects::folders(kind).into_iter();
            let mut known = known.chain(usual).chain(dirs::home_dir());
            let folder = known.find(|dir| is_folder(dir)).unwrap_or("/".into());
            let name = free(&folder, &projects::title(&project), &errand.suffix());
            let start = Start::at(folder, name);
            let Some(feeds) = feeds else { return start };
            let feeds = feeds.recv_timeout(PATIENCE).ok().and_then(Result::ok);
            let seconds = feeds.as_ref().and_then(|feeds| feeds.seconds);
            let sound = feeds.is_some_and(|feeds| feeds.sound);
            start.lasting(seconds.unwrap_or(last), sound)
        };
        self.browse_files(wish, start, window, cx);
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
