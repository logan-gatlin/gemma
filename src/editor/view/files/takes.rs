use super::{browser::PRINT, *};
use crate::editor::{
    disk::PATIENCE,
    history::Way,
    layout::PORT_STEP,
    plugs::seats,
    projects,
    shoot::{Film, Inserted, Photo, SOUND, Shot},
    view::menu::{Choice, Item},
};
use gemma::{Endpoint, Shape};
use std::sync::{Arc, LazyLock};

const USUAL: f64 = 10.;
pub(in crate::editor) const SAVE: &str = "@gemma/data#save";
const CEL: &str = "@gemma/graphics#cel";
const SHEET: &str = "image";
const LAYER: &str = "drawing";

#[derive(Clone, Copy, PartialEq)]
pub(in crate::editor) enum Laid {
    Picture(Errand),
    Sound,
}

impl Laid {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Picture(_) => CEL,
            Self::Sound => SAVE,
        }
    }
}

impl Editor {
    fn aimed_output(
        &self,
        card: &str,
        at: Pos,
        hit: Option<&str>,
        fits: impl Fn(&Shape) -> bool,
    ) -> Option<(Endpoint, Option<String>)> {
        let layout = self.layouts.get(card)?;
        let spec = self.worker.snapshot.interfaces.get(card)?;
        let outputs = spec.outputs.iter().enumerate();
        let fitting = outputs.filter(|(_, (_, shape))| fits(shape));
        let local = self.camera.unproject(at) - *self.positions.get(card)?;
        let fitting: Vec<_> = fitting.map(|(row, (port, _))| (row, port)).collect();
        let aimed = fitting.iter().find(|(_, port)| hit == Some(port.as_str()));
        let near = || {
            let distance = |row| (local - layout.ports.offset(false, row)).magnitude();
            fitting
                .iter()
                .filter(|(row, _)| distance(*row) < f64::from(0.5 * PORT_STEP))
                .min_by(|a, b| distance(a.0).total_cmp(&distance(b.0)))
        };
        let (_, port) = aimed.or_else(near).or(fitting.first())?;
        let name = (fitting.len() > 1).then(|| spec.label(false, port).to_owned());
        let from = Endpoint {
            node: card.to_owned(),
            port: (*port).clone(),
        };
        Some((from, name))
    }

    pub(in crate::editor::view) fn picture_given(
        &self,
        card: &str,
        at: Pos,
        hit: Option<&str>,
    ) -> Option<(Endpoint, Option<String>)> {
        let (from, name) = self.aimed_output(card, at, hit, Shape::is_picture)?;
        let from = self.worker.snapshot.routes.source(&from)?;
        Some((from.clone(), name))
    }

    pub(in crate::editor::view) fn sound_choice(
        &self,
        card: &str,
        at: Pos,
        hit: Option<&str>,
    ) -> Option<Choice> {
        self.worker.library.get(SAVE).filter(|save| save.listed)?;
        let (from, name) =
            self.aimed_output(card, at, hit, |shape| matches!(shape, Shape::Sound))?;
        let snapshot = &self.worker.snapshot;
        let source = snapshot.routes.source(&from)?;
        let mut wires = snapshot.graph.connections.iter();
        let kept = wires.find_map(|wire| {
            let here = self.node_kind(&wire.to.node) == Some(SAVE) && wire.to.port == "sound";
            let same = here && snapshot.routes.source(&wire.from) == Some(source);
            let (title, _) = same.then(|| self.take_for(&wire.to.node))??;
            (title == SOUND).then(|| Choice::new(Item::Record(wire.to.node.clone(), SOUND), SOUND))
        });
        Some(match kept {
            Some(kept) => kept.side(name),
            None => {
                let side = name.unwrap_or_else(|| "Adds a Save".into());
                Choice::new(Item::Lay(Laid::Sound, from), SOUND).side(Some(side))
            }
        })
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

    pub(in crate::editor::view) fn lay(
        &mut self,
        laid: Laid,
        from: Endpoint,
        view: gpui::Size<Pixels>,
    ) {
        let (Some(at), Some(layout)) = (
            self.positions.get(&from.node).copied(),
            self.layouts.get(&from.node),
        ) else {
            return;
        };
        let kind = laid.kind();
        let bounds = layout.footprint() + at;
        let (_, room) = self.shape_of(kind, None);
        let aim = point(
            bounds.right() + room.size.width * 0.5 + px(2. * PORT_STEP),
            bounds.center().y,
        );
        let at = self.initial_position(kind, aim, view);
        self.reveal_new(kind, None, at, view);
        self.unshot = Some((laid, None));
        let canvas = self.open_group().map(str::to_owned);
        let edit = Edit::adding(canvas, kind.into(), at);
        let wire = WireSource::Output(from);
        self.worker.queue(Edit::Plug(Box::new(edit), vec![wire]));
    }

    pub(in crate::editor::view) fn use_new_card(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((laid, Some(card))) = self.unshot.take_if(|(_, card)| card.is_some()) else {
            return;
        };
        let begun = match laid {
            Laid::Picture(errand) => {
                self.begin_order(errand, sheet(&card), window, cx);
                self.file_bar.read(cx).flow.errand() == Some(errand)
            }
            Laid::Sound => {
                let at = self.place.unwrap_or(self.pointer);
                self.name_length(card, at, window, cx);
                self.names_length()
            }
        };
        if begun {
            self.wanted = Some(Inserted {
                laid: self.history.last(),
            });
        }
    }

    pub(in crate::editor::view) fn take_back_card(&mut self, cx: &mut Context<Self>) {
        if self.file_bar.read(cx).flow.errand().is_some() || self.names_length() {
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
        let wish = Wish::new(errand);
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
        let plan = |leash: &_| woven(leash).map(|web| Ware::Page(Arc::new(web)));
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
