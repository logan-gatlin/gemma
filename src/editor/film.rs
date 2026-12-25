use super::{Edit, Editor, controls::Target, playback::Command, pos};
use crate::shot::{Scene, Scenes, Take};
use gpui::{
    AnyElement, Bounds, Context, IntoElement, ParentElement as _, Pixels, Size, Styled as _,
    Window, div, point, px, rgb, size,
};
use image::ExtendedColorType::Rgb8;
use screen::Screen;
use std::time::{Duration, Instant};

#[cfg_attr(not(target_os = "linux"), path = "film/screen_none.rs")]
mod screen;

const PATIENCE: Duration = Duration::from_secs(60);
const GLANCE: Duration = Duration::from_millis(500);
const LIT: Duration = Duration::from_hours(1);
const MARGIN: f32 = 14.;
const PLUG: f32 = 58.;
const BITS: u16 = 16;
const MARK: f32 = 8.;

enum Phase {
    Loading,
    Settling,
    Exposing(Vec<String>),
}

pub struct Film {
    scene: Option<Scene>,
    later: Scenes,
    phase: Phase,
    since: Instant,
    looked: Instant,
    starved: gemma::Starved,
    walked: u64,
    frame: u16,
    screen: Option<Screen>,
}

impl Film {
    pub fn new(mut scenes: Scenes) -> Self {
        Self {
            scene: scenes.next(),
            later: scenes,
            phase: Phase::Loading,
            since: Instant::now(),
            looked: Instant::now(),
            starved: gemma::Starved::default(),
            walked: 0,
            frame: 0,
            screen: None,
        }
    }

    pub fn first(&self) -> String {
        let scene = self.scene.as_ref();
        scene.map_or_else(String::new, |scene| scene.workspace.clone())
    }

    fn mark(&self) -> impl Iterator<Item = bool> + use<> {
        let frame = self.frame;
        std::iter::once(true).chain((0..BITS).map(move |bit| frame >> bit & 1 == 1))
    }
}

impl Editor {
    pub(super) fn roll(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(4))
                    .await;
                let more = this.update_in(cx, |editor, window, cx| editor.film(window, cx));
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
            let _ = this.update(cx, |_, cx| cx.quit());
        })
        .detach();
    }

    fn film(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(film) = &mut self.film else {
            return false;
        };
        let Some(scene) = film.scene.clone() else {
            return false;
        };
        if film.screen.is_none() {
            match Screen::open() {
                Ok(screen) => film.screen = Some(screen),
                Err(error) => return self.wrap(None, vec![format!("No window: {error}")], cx),
            }
        }
        let walked = self.worker.walked();
        if std::mem::replace(&mut film.walked, walked) != walked {
            film.since = Instant::now();
        }
        if film.looked.elapsed() > GLANCE {
            film.looked = Instant::now();
            film.since += film.starved.family_since(std::process::id());
        }
        if self.worker.stopped() || film.since.elapsed() > PATIENCE {
            let phase = match film.phase {
                Phase::Loading => "loading",
                Phase::Settling => "working",
                Phase::Exposing(_) => "drawing",
            };
            let mut problems = self.problems();
            if problems.is_empty() {
                let seconds = PATIENCE.as_secs();
                problems.push(format!("Nothing happened in {seconds} s while {phase}"));
            }
            return self.wrap(None, problems, cx);
        }
        match film.phase {
            Phase::Loading if self.worker.loaded() => {
                if self.worker.workspace_error.is_some() {
                    let problems = self.problems();
                    return self.wrap(None, problems, cx);
                }
                film.phase = Phase::Settling;
                film.since = Instant::now();
                let subject = &scene.subject;
                self.go_to(subject, window.viewport_size());
                self.settle_view();
                self.selected.clear();
                self.worker.picks = vec![scene.item];
                self.worker
                    .windows
                    .pose(subject, scene.monitors, scene.open);
                self.worker.set(subject, scene.config);
                self.worker.queue(Edit::Transport(Command::Rehearse {
                    until: Duration::from_secs_f64(scene.at),
                    busy: scene.busy.then(|| subject.clone()),
                }));
                self.worker.look_at_feeders(subject);
                cx.notify();
            }
            Phase::Settling
                if self.worker.settled()
                    && self.canvas.still()
                    && self.worker.busy(&scene.subject) == scene.busy =>
            {
                let lit = scene.lit && self.light(&scene.subject, cx);
                if !lit && self.frame_subject(scene.zoom, window) {
                    let problems = self.problems();
                    let film = self.film.as_mut().unwrap();
                    film.frame += 1;
                    film.phase = Phase::Exposing(problems);
                }
                cx.notify();
            }
            Phase::Exposing(_) if !film.screen.as_ref().unwrap().shows(film.mark()) => (),
            Phase::Exposing(ref mut problems) => {
                let mut problems = std::mem::take(problems);
                let crop = self.crop().expect("a card");
                let screen = self.film.as_ref().unwrap().screen.as_ref().unwrap();
                let result = screen.read(crop).and_then(|image| {
                    let (width, height) = image.dimensions();
                    image::save_buffer(&scene.file, &image, width, height, Rgb8)?;
                    Ok((width, height))
                });
                let size = result
                    .map_err(|error| problems.push(format!("No picture: {error}")))
                    .ok();
                return self.wrap(size, problems, cx);
            }
            _ => (),
        }
        true
    }

    fn wrap(
        &mut self,
        size: Option<(u32, u32)>,
        problems: Vec<String>,
        cx: &mut Context<Self>,
    ) -> bool {
        let film = self.film.as_mut().unwrap();
        let scene = film.scene.take().unwrap();
        let take = Take {
            name: scene.name,
            size,
            problems,
        };
        println!("{}", serde_json::to_string(&take).unwrap());
        film.phase = Phase::Loading;
        film.since = Instant::now();
        self.remark = None;
        self.controls.learning = None;
        self.canvas.sent.clear();
        if take.size.is_none() && self.worker.workspace_error.is_none() {
            return false;
        }
        film.scene = film.later.next();
        let Some(next) = &film.scene else {
            return false;
        };
        self.worker.load_scene(next.workspace.clone());
        cx.notify();
        true
    }

    fn light(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let learning = self.controls.learning.replace(Target::new(id, ""));
        let display = self.worker.previews.displays.get(id);
        let lamps = display.map(|display| display.lamps(id)).unwrap_or_default();
        if self.canvas.hold(lamps, LIT).is_empty() && learning.is_some() {
            return false;
        }
        self.canvas.owe([id.to_owned()]);
        self.redraw(cx);
        true
    }

    pub(super) fn framed(&self, editor: impl IntoElement, view: Size<Pixels>) -> AnyElement {
        let Some(film) = &self.film else {
            return editor.into_any_element();
        };
        let drawn = match film.phase {
            Phase::Loading | Phase::Settling => None,
            Phase::Exposing(_) => self.crop(),
        };
        let Bounds { origin, size } = drawn.unwrap_or_default();
        let marks = film.mark().enumerate().map(|(i, lit)| {
            let color = rgb(if lit { 0xffffff } else { 0 });
            div()
                .absolute()
                .left(px(i as f32 * MARK))
                .size(px(MARK))
                .bg(color)
        });
        let whole = div().absolute().left(-origin.x).top(-origin.y);
        let frame = div().absolute().left(origin.x).top(origin.y);
        div()
            .size_full()
            .child(
                frame
                    .w(size.width)
                    .h(size.height)
                    .overflow_hidden()
                    .child(whole.w(view.width).h(view.height).child(editor)),
            )
            .children(marks)
            .into_any_element()
    }

    fn picture(&self) -> Option<Bounds<Pixels>> {
        let subject = self.film.as_ref()?.scene.as_ref()?.subject.as_str();
        let card = &self.layouts.get(subject)?.bounds;
        let wires = &self.worker.snapshot.graph.connections;
        let side = |end: fn(&gemma::Connection) -> &gemma::Endpoint| {
            let wired = wires.iter().any(|wire| end(wire).node == subject);
            if wired { PLUG } else { MARGIN }
        };
        let (left, right) = (side(|wire| &wire.to), side(|wire| &wire.from));
        let corner = self.positions[subject] - pos(left, MARGIN);
        let extent = card.size + size(px(left + right), px(2. * MARGIN));
        Some(Bounds::new(corner, extent))
    }

    fn frame_subject(&mut self, zoom: f32, window: &Window) -> bool {
        let picture = self.picture().expect("a card");
        let view = window.viewport_size();
        let room = view - size(px(4. * MARK), px(4. * MARK));
        let fit = (room.width / picture.size.width).min(room.height / picture.size.height);
        let log_zoom = zoom.min(fit).log2();
        let scale = log_zoom.exp2();
        let center = point(view.width, view.height) / 2.;
        let corner = center - point(picture.size.width, picture.size.height) * (scale / 2.);
        let pan = corner.map(|v| v.round()) - picture.origin * scale;
        if self.camera.pan == pan && self.camera.log_zoom == log_zoom {
            return true;
        }
        (self.camera.pan, self.camera.log_zoom) = (pan, log_zoom);
        false
    }

    fn crop(&self) -> Option<Bounds<Pixels>> {
        let picture = self.picture()?;
        let corner = self.camera.project(picture.origin);
        let extent = self.camera.project_size(picture.size);
        Some(Bounds::new(
            corner.map(|v| v.round()),
            extent.map(|v| v.round()),
        ))
    }

    fn problems(&self) -> Vec<String> {
        let worker = &self.worker;
        let fell = worker.status.fell.as_ref().map(|(_, why)| why.clone());
        let mut problems: Vec<_> = [
            ("Project", &worker.reload_error),
            ("Scene", &worker.workspace_error),
            ("Simulation", &fell),
        ]
        .into_iter()
        .filter_map(|(what, error)| Some(format!("{what}: {}", error.as_ref()?)))
        .collect();
        problems.extend(self.remark.iter().map(|remark| remark.note.text.clone()));
        for node in &worker.snapshot.graph.nodes {
            let Some(definition) = worker.library.get(&node.kind) else {
                continue;
            };
            let name = &definition.metadata.name;
            for trace in self.traces(&node.id, definition) {
                problems.push(format!("{name}: {trace}"));
            }
        }
        problems
    }
}
