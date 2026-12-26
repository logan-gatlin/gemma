use super::{browser::PRINT, *};
use crate::editor::{
    disk::{PATIENCE, is_folder},
    history::Way,
    layout::PORT_STEP,
    plugs::seats,
    projects,
    shoot::{Film, Order},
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
            if let Some(order) = &mut self.wanted {
                order.laid = self.history.last();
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
        if self.file_bar.read(cx).busy() {
            return;
        }
        self.drop_all();
        self.file_bar
            .update(cx, |bar, cx| bar.choose(errand, window, cx));
        let project = self.file().map(Path::to_owned).unwrap_or_default();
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
        let shown = from.clone();
        let film: Option<Film> = (errand == Errand::Film).then(|| {
            let feeds = self.worker.ask(move |live| live.feeds(&shown));
            let graph = self.capture(&self.worker.snapshot.graph).graph;
            let prepare = move || {
                let feeds = feeds
                    .recv_timeout(PATIENCE)
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())?;
                Ok((graph.only(&feeds.nodes), feeds))
            };
            Arc::new(LazyLock::new(Box::new(prepare) as _))
        });
        let title = projects::title(&project);
        let card = (errand == Errand::Page && self.pictured().as_ref() != Some(&from)).then(|| {
            let snapshot = &self.worker.snapshot;
            let mut nodes = snapshot.graph.nodes.iter();
            let node = nodes.find(|node| node.id == from.node)?;
            Some(self.worker.title(snapshot, node).to_owned())
        });
        let title = match card.flatten() {
            Some(card) => format!("{title} {card}"),
            None => title,
        };
        let photo = (errand != Errand::Film).then(|| {
            let photo = self.worker.photo(from.clone());
            let photo = Box::new(move || photo.recv().unwrap_or_default());
            Arc::new(LazyLock::new(photo as _))
        });
        let room = (PRINT * window.scale_factor()).round() as u32;
        let woven =
            (errand == Errand::Page).then(|| self.plan_web(from.clone(), photo.clone(), room));
        self.wanted = Some(Order {
            film: film.clone(),
            from,
            photo,
            laid: None,
        });
        let last = self.film_length();
        let start = move || {
            let known = projects::folders(kind).into_iter();
            let own = (errand == Errand::Page).then(|| projects::home::beside(kind));
            let mut known = known.chain(own.flatten()).chain(dirs::home_dir());
            let folder = known.find(|dir| is_folder(dir)).unwrap_or("/".into());
            let name = match errand {
                Errand::Page => title.to_lowercase().replace([' ', '/'], "-"),
                _ => free(&folder, &title, &errand.suffix()),
            };
            let start = Start::at(folder, name);
            let Some(film) = film else {
                return start;
            };
            let feeds = film.as_ref().as_ref().ok().map(|(_, feeds)| feeds);
            let seconds = feeds.as_ref().and_then(|feeds| feeds.seconds);
            let (sound, side) = feeds.map_or((false, 0), |feeds| (feeds.sound, feeds.side));
            start.lasting(seconds.unwrap_or(last), sound, side)
        };
        self.browse_files(wish, start, window, cx);
        if let Some(woven) = woven {
            let going = woven.as_ref().ok().map(|(_, going)| going.try_clone());
            let plan = || {
                let (weave, going) = woven.map_err(|error| error.to_string())?;
                weave.web(going).map(|web| Goods::Page(Arc::new(web)))
            };
            let held = going.and_then(Result::ok);
            self.browser
                .update(cx, |browser, cx| browser.weigh(plan, held, cx));
        }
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
