use super::{Edit, Editor, layout, playback::Command, pos};
use crate::shot::{Scene, Take};
use gpui::{Bounds, Context, Pixels, Window, point, px, size};
use screen::Screen;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[cfg_attr(not(target_os = "linux"), path = "film/screen_none.rs")]
mod screen;

const PATIENCE: Duration = Duration::from_secs(30);
const MARGIN: f32 = 14.;
const PLUG: f32 = 58.;
const BITS: u16 = 16;
pub const MARK: f32 = 8.;

enum Phase {
    Loading,
    Settling,
    Exposing,
}

pub struct Film {
    scenes: VecDeque<Scene>,
    phase: Phase,
    since: Instant,
    frame: u16,
    screen: Option<Screen>,
}

impl Film {
    pub fn new(scenes: Vec<Scene>) -> Self {
        Self {
            scenes: scenes.into(),
            phase: Phase::Loading,
            since: Instant::now(),
            frame: 0,
            screen: None,
        }
    }

    pub fn first(&self) -> String {
        let scene = self.scenes.front();
        scene.map_or_else(String::new, |scene| scene.workspace.clone())
    }

    fn subject(&self) -> &str {
        &self.scenes.front().expect("a scene").subject
    }

    pub fn mark(&self) -> impl Iterator<Item = bool> + use<> {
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
        let Some(scene) = film.scenes.front().cloned() else {
            return false;
        };
        if film.screen.is_none() {
            match Screen::open() {
                Ok(screen) => film.screen = Some(screen),
                Err(error) => return self.wrap(None, vec![format!("No window: {error}")], cx),
            }
        }
        if self.worker.stopped() || film.since.elapsed() > PATIENCE {
            let phase = match film.phase {
                Phase::Loading => "loading",
                Phase::Settling => "waiting for the last sample",
                Phase::Exposing => "drawing",
            };
            let mut problems = self.problems();
            if problems.is_empty() {
                problems.push(format!("Gave up while {phase}"));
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
                let subject = &scene.subject;
                self.go_to(subject, window.viewport_size());
                self.settle_view();
                self.selected.clear();
                self.worker.picks = vec![scene.item.saturating_sub(1)];
                self.worker.set(subject, scene.config);
                let at = Duration::from_secs_f64(scene.at);
                self.worker.queue(Edit::Transport(Command::Seek(at)));
                cx.notify();
            }
            Phase::Settling if self.worker.settled() && self.canvas.still() => {
                let opened = scene.open && self.open_case(&scene.subject);
                if !opened && self.frame_subject(scene.zoom, window) {
                    self.film.as_mut().unwrap().frame += 1;
                    self.film.as_mut().unwrap().phase = Phase::Exposing;
                }
                cx.notify();
            }
            Phase::Exposing => {
                let shown = film.screen.as_ref().unwrap().shows(film.mark());
                if shown {
                    let (origin, extent) = self.crop();
                    let screen = self.film.as_ref().unwrap().screen.as_ref().unwrap();
                    let result = screen.read(origin, extent).and_then(|image| {
                        image.save(&scene.file)?;
                        Ok(image.dimensions())
                    });
                    let mut problems = self.problems();
                    let size = result
                        .map_err(|error| problems.push(format!("No picture: {error}")))
                        .ok();
                    return self.wrap(size, problems, cx);
                }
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
        let scene = film.scenes.pop_front().unwrap();
        let take = Take {
            name: scene.name,
            size,
            problems,
        };
        println!("{}", serde_json::to_string(&take).unwrap());
        film.phase = Phase::Loading;
        film.since = Instant::now();
        self.remark = None;
        if take.size.is_none() && self.worker.workspace_error.is_none() {
            return false;
        }
        let Some(next) = film.scenes.front() else {
            return false;
        };
        self.worker.load_scene(next.workspace.clone());
        cx.notify();
        true
    }

    fn open_case(&mut self, id: &str) -> bool {
        let widgets = self.worker.previews.displays.get(id).map(|d| &d.widgets);
        let mut opened = false;
        for widget in widgets.into_iter().flatten() {
            if let super::display::Widget::Details { id: key, label, .. } = widget {
                let target = layout::details_target(id, key, label);
                opened |= self.controls.expanded.insert(target);
            }
        }
        if opened {
            self.relayout();
        }
        opened
    }

    fn picture(&self) -> Bounds<Pixels> {
        let subject = self.film.as_ref().expect("a film").subject();
        let card = &self.layouts[subject].bounds;
        let wires = &self.worker.snapshot.graph.connections;
        let side = |end: fn(&gemma::Connection) -> &gemma::Endpoint| {
            let wired = wires.iter().any(|wire| end(wire).node == subject);
            if wired { PLUG } else { MARGIN }
        };
        let (left, right) = (side(|wire| &wire.to), side(|wire| &wire.from));
        let corner = self.positions[subject] - pos(left, MARGIN);
        let extent = card.size + size(px(left + right), px(2. * MARGIN));
        Bounds::new(corner, extent)
    }

    fn frame_subject(&mut self, zoom: f32, window: &Window) -> bool {
        let picture = self.picture();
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

    fn crop(&self) -> ([i16; 2], [u16; 2]) {
        let picture = self.picture();
        let corner = self.camera.project(picture.origin);
        let extent = self.camera.project_size(picture.size);
        let whole = |v: Pixels| f32::from(v).round();
        (
            [whole(corner.x) as i16, whole(corner.y) as i16],
            [whole(extent.width) as u16, whole(extent.height) as u16],
        )
    }

    fn problems(&self) -> Vec<String> {
        let worker = &self.worker;
        let mut problems: Vec<_> = [
            ("Project", &worker.reload_error),
            ("Scene", &worker.workspace_error),
            ("Simulation", &worker.status.fault),
        ]
        .into_iter()
        .filter_map(|(what, error)| Some(format!("{what}: {}", explain(error.as_ref()?))))
        .collect();
        problems.extend(self.remark.iter().map(|remark| explain(&remark.note.text)));
        let subject = self.film.as_ref().expect("a film").subject();
        for node in &worker.snapshot.graph.nodes {
            let Some(definition) = worker.library.get(&node.kind) else {
                continue;
            };
            for (phase, trace) in self.traces(&node.id, definition) {
                let whose = if node.id == subject {
                    String::new()
                } else {
                    format!(" of {}", node.kind)
                };
                problems.push(format!("{phase}{whose}: {}", explain(&trace)));
            }
        }
        problems
    }
}

fn explain(error: &str) -> String {
    let missing = error
        .strip_prefix("Disconnect subject.")
        .and_then(|rest| rest.strip_suffix(" before removing it."));
    if let Some(port) = missing {
        return format!("the node has no input {port:?}");
    }
    if error.starts_with("unknown output source") {
        return format!("{error}. Name the output of that source with \"port\".");
    }
    let error = match error.split_once("\n\n") {
        Some((head, rest)) => match head.find("nodes.js:") {
            Some(start) => format!("{}{rest}", &head[..start]),
            None => error.to_owned(),
        },
        None => error.to_owned(),
    };
    const INTERNAL: [&str; 11] = [
        "(nodes.js:",
        "(simulation.js:",
        "(background.js:",
        "(items.js:",
        "(lists.js:",
        "(pictures.js:",
        "(clock.js:",
        "(blob:",
        "[eval]",
        "(unknown)",
        "at file:///:",
    ];
    let internal = |line: &&str| {
        let line = line.trim_start();
        line.starts_with("at ") && INTERNAL.iter().any(|place| line.contains(place))
    };
    let lines: Vec<_> = error.lines().filter(|line| !internal(line)).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::explain;

    #[test]
    fn errors_keep_only_what_concerns_the_node() {
        let raw = "node \"b\": nodes.js:227\n    throw x;\n    ^\n\nTypeError: config.nope: unknown option\n    \
            at fail (nodes.js:227:24)\n    at construct (clock.js:73:57)\n    \
            at display (/p/nodes/clock.js:4:2)\n    at run (/p/[eval]:70:23)";
        assert_eq!(
            explain(raw),
            "node \"b\": TypeError: config.nope: unknown option\n    at display (/p/nodes/clock.js:4:2)"
        );
        let missing = explain("Disconnect subject.nope before removing it.");
        assert_eq!(missing, "the node has no input \"nope\"");
    }
}
