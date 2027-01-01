mod jaws;
use super::*;
use document::Insertion;
use gemma::Binding;
pub(super) use jaws::{Clip, Jaw, Pose};
use layout::Bay;
use motion::Glide;
use std::cell::RefCell;
use surface::MountMode;

pub(super) fn ease(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

#[derive(Default)]
struct Matches {
    revision: [u64; 2],
    plugs: Vec<Socket>,
    ports: HashMap<Clip, Vec<(String, Binding)>>,
}

#[derive(Default)]
pub(super) struct Clamps {
    choices: RefCell<Matches>,
    pub hot: Option<Clip>,
    pub landing: Option<Dock>,
    pub closing: HashMap<String, Glide>,
    pub returning: Option<(Clip, Pos, Glide)>,
}

impl Editor {
    pub(super) fn move_clips(&mut self) -> bool {
        let time = self.pace.time;
        let moving = !self.clamps.closing.is_empty() || self.clamps.returning.is_some();
        self.clamps.closing.retain(|_, glide| glide.moving(time));
        if self.clamps.landing.as_ref().is_some_and(|dock| {
            dock.place
                .bindings
                .iter()
                .all(|binding| !self.afloat.contains_key(&binding.node))
        }) {
            self.clamps.landing = None;
        }
        if self
            .clamps
            .returning
            .as_ref()
            .is_some_and(|(_, _, glide)| !glide.moving(time))
        {
            self.clamps.returning = None;
        }
        moving || matches!(&self.drag, Some(Drag::Clip(slide)) if slide.opening.moving(time))
    }
}

impl Editor {
    pub(super) fn pose(&self, id: &str) -> Option<Pose> {
        if let Some(flight) = self.afloat.get(id) {
            return Some(Pose {
                at: flight.at,
                scale: flight.scale,
                visible: true,
            });
        }
        self.stowed_pose(id)
    }

    pub(super) fn card_scale(&self, id: &str) -> f32 {
        self.pose(id).map_or(1., |pose| pose.scale)
    }
}

#[derive(Clone)]
pub(super) struct Dock {
    pub place: Insertion,
    pub gap: usize,
    pub original: Bounds<Pixels>,
    pub error: Option<String>,
    pub opening: Option<gpui::Size<Pixels>>,
}

impl Insertion {
    pub(super) fn order(&mut self, positions: &HashMap<String, Pos>) {
        let key = |id: &String| positions.get(id).map(|at| (at.x, at.y));
        self.bindings.sort_by(|a, b| {
            key(&a.node)
                .cmp(&key(&b.node))
                .then_with(|| a.node.cmp(&b.node))
        });
    }
}

impl Editor {
    pub(super) fn screen_pose(&self, id: &str) -> Option<Pose> {
        let pose = self.pose(id)?;
        Some(Pose {
            at: self.seat(Bounds::new(pose.at, Default::default())).origin,
            scale: self.camera.scale() * pose.scale,
            visible: pose.visible,
        })
    }

    fn fit_binding(&self, host: &str, field: &str, binding: &Binding) -> Result<Binding, String> {
        let snapshot = &self.worker.snapshot;
        let mut specs = snapshot.interfaces.clone();
        self.offer_ports(&mut specs, &binding.node);
        snapshot.graph.fit_slot(&specs, host, field, binding)
    }

    pub(super) fn offer_node(
        &self,
        graph: &mut gemma::Graph,
        specs: &mut gemma::Interfaces,
        child: &str,
        kind: &str,
        saved: Option<&Saved>,
    ) -> Option<()> {
        let spec = match saved {
            Some(saved) => self.cast(saved)?.interface(false),
            None => &self.worker.library.get(kind)?.interface,
        };
        graph.nodes.push(gemma::Node::new(child, kind));
        if let Some(group) = self.open_group() {
            graph
                .groups
                .iter_mut()
                .find(|g| g.id == group)?
                .members
                .push(child.into());
        }
        specs.insert(child.into(), Arc::new(spec.clone()));
        Some(())
    }

    pub(super) fn offer_ports(&self, specs: &mut gemma::Interfaces, id: &str) {
        if let Some(spec) = specs.get_mut(id) {
            let ports = self
                .worker
                .previews
                .displays
                .get(id)
                .and_then(|d| d.card.as_ref());
            if let Some(card) = ports {
                card.ports.offer(Arc::make_mut(spec));
            }
            for plug in self.controls.plugs.iter().filter(|p| p.endpoint.node == id) {
                let spec = Arc::make_mut(spec);
                if plug.input {
                    spec.unused.insert(plug.endpoint.port.clone());
                } else {
                    spec.gone.insert(plug.endpoint.port.clone());
                }
            }
        }
    }

    fn pocket(
        &self,
        p: Pos,
        held: impl Fn(&str) -> bool,
    ) -> Option<(&str, &Bay, Bounds<Pixels>, usize)> {
        let snapshot = &self.worker.snapshot;
        let plan = self.plan();
        for card in plan.cards.iter().rev() {
            let host = &self.order[card.card];
            if held(host) || snapshot.ancestors(host).any(&held) {
                continue;
            }
            let layout = self.shown(host)?;
            if layout.bays.is_empty() {
                continue;
            }
            let pose = self.pose(host)?;
            for bay in &layout.bays {
                let room = pose.bounds(bay.room);
                let kept = self.dock.as_ref().filter(|d| {
                    d.place.host == *host && d.place.field == bay.mount.field && !bay.rack
                });
                if !room.contains(&p) && !kept.is_some_and(|d| d.original.contains(&p)) {
                    continue;
                }
                let after =
                    bay.rack && bay.mount.child.is_some() && p.x > pose.bounds(bay.seat).center().x;
                return Some((
                    host,
                    bay,
                    kept.map_or(room, |d| d.original),
                    bay.index + usize::from(after),
                ));
            }
        }
        None
    }

    pub(super) fn paste_at(&self, p: Pos, edit: Edit) -> Edit {
        let Some((host, bay, _, index)) = self.pocket(p, |_| false) else {
            return edit;
        };
        if bay.mount.child.is_some() {
            return edit;
        }
        let place = Insertion {
            host: host.into(),
            field: bay.mount.field.clone(),
            index,
            bindings: vec![],
        };
        Edit::Insert(Box::new((edit, place)))
    }

    fn dock_at(&self, children: &[&str], new: Option<(&str, Option<&Saved>)>) -> Option<Dock> {
        let snapshot = &self.worker.snapshot;
        let p = self.camera.unproject(self.pointer);
        let (host, bay, original, gap) = self.pocket(p, |id| children.contains(&id))?;
        let field = &bay.mount.field;
        let items = &snapshot.interfaces.get(host)?.slots.get(field)?.items;
        let index = gap
            - items
                .iter()
                .take(gap)
                .filter(|item| children.contains(&item.node.as_str()))
                .count();
        let bindings = children
            .iter()
            .map(|child| {
                items
                    .iter()
                    .find(|item| item.node == *child)
                    .cloned()
                    .unwrap_or_else(|| Binding {
                        node: (*child).to_owned(),
                        ..Default::default()
                    })
            })
            .collect();
        let mut place = Insertion {
            host: host.into(),
            field: field.clone(),
            index,
            bindings,
        };
        let mut specs = snapshot.interfaces.clone();
        let supplied;
        let graph = if let Some((kind, saved)) = new {
            supplied = {
                let mut graph = snapshot.graph.clone();
                self.offer_node(&mut graph, &mut specs, children[0], kind, saved)?;
                graph
            };
            &supplied
        } else {
            for child in children {
                self.offer_ports(&mut specs, child);
            }
            &snapshot.graph
        };
        let error = match &mut place.bindings[..] {
            [binding] => graph
                .fit_slot(&specs, host, field, binding)
                .map(|fit| *binding = fit)
                .err(),
            _ => {
                place.order(&self.positions);
                place.apply(graph, &specs).err()
            }
        };
        let opening = if error.is_none()
            && bay.mount.child.is_none()
            && !bay.rack
            && bay.mount.mode == MountMode::Slot
        {
            let layout = match new {
                Some((kind, saved)) => self.held_layout(kind, saved, false)?,
                None => self.layouts.get(children[0])?,
            };
            Some(layout.bounds.size)
        } else {
            None
        };
        Some(Dock {
            place,
            gap,
            original,
            error,
            opening,
        })
    }

    pub(super) fn dock(&mut self, next: Option<Dock>) {
        let opened = |d: &Dock| Some((d.place.host.clone(), d.place.field.clone(), d.opening?));
        let before = self.dock.as_ref().and_then(opened);
        let after = next.as_ref().and_then(opened);
        self.dock = next;
        if before != after {
            let mut changed = before
                .into_iter()
                .chain(after)
                .map(|(host, ..)| host)
                .collect();
            self.remeasure(&mut changed, true);
        }
    }

    pub(super) fn next_dock(&self) -> Option<Dock> {
        match &self.drag {
            Some(Drag::Move(carry)) if carry.moved && !carry.cards().any(|id| self.is_end(id)) => {
                let cards: Vec<_> = carry.cards().map(String::as_str).collect();
                self.dock_at(&cards, None)
            }
            Some(Drag::Create { kind, saved, .. }) if self.wire_source.is_none() => {
                let id = document::fresh_id(&self.worker.snapshot.graph, kind, &mut 0);
                self.dock_at(&[&id], Some((kind, saved.as_deref())))
            }
            _ => None,
        }
    }

    pub(super) fn seek_slot(&mut self) {
        self.dock(self.next_dock());
    }

    pub(super) fn add_in_slot(&mut self, kind: &str, saved: Option<&Arc<Saved>>) -> bool {
        let Some(dock) = self.dock.take() else {
            return false;
        };
        let place = dock.place;
        if dock.error.is_some() {
            return true;
        }
        let at = self
            .shown(&place.host)
            .and_then(|layout| {
                let bay = layout
                    .bays
                    .iter()
                    .find(|bay| bay.mount.field == place.field && bay.index == place.index)?;
                Some(self.pose(&place.host)?.bounds(bay.seat).origin)
            })
            .unwrap_or_else(|| self.camera.unproject(self.pointer));
        self.settle_on(at);
        let edit = self.adding(kind.into(), saved.cloned(), at);
        self.worker.queue(Edit::Insert(Box::new((edit, place))));
        true
    }

    pub(super) fn land_in_slot(&mut self) -> bool {
        let Some(dock) = self.dock.take() else {
            return false;
        };
        if dock.error.is_none() {
            let place = &dock.place;
            let same = self
                .worker
                .snapshot
                .interfaces
                .get(&place.host)
                .and_then(|spec| spec.slots.get(&place.field))
                .and_then(|slot| slot.items.get(place.index..))
                .is_some_and(|tail| tail.starts_with(&place.bindings));
            if !same {
                self.worker.queue(Edit::Mount(place.clone()));
            }
            self.clamps.landing = Some(dock);
        }
        true
    }

    pub(super) fn lift_to_desk(&mut self, child: &str, at: Pos) -> bool {
        if !self.worker.snapshot.parents.contains_key(child) {
            return false;
        }
        let spot = placement::Spot::of(&self.layouts[child], Pos::default());
        let others = self.others(self.open_group(), |_| false);
        let fixed: Vec<_> = others
            .iter()
            .map(|other| other.room_beside(&[spot]))
            .collect();
        let at = placement::free_position(&[spot.footprint], &fixed, snap_to_grid(at));
        self.worker.queue(Edit::Unmount {
            child: child.into(),
            at,
        });
        true
    }

    pub(super) fn stowed_pose(&self, id: &str) -> Option<Pose> {
        let Some(host) = self.worker.snapshot.parents.get(id) else {
            return Some(Pose {
                at: *self.positions.get(id)?,
                scale: 1.,
                visible: true,
            });
        };
        let pose = self.pose(host)?;
        let bay = self
            .shown(host)?
            .bays
            .iter()
            .find(|b| b.mount.child.as_deref() == Some(id));
        let Some(bay) = bay else {
            return Some(Pose {
                visible: false,
                ..pose
            });
        };
        Some(Pose {
            at: pose.at + bay.seat.origin * pose.scale,
            scale: pose.scale * bay.scale,
            visible: pose.visible && bay.mount.mode != MountMode::Grip,
        })
    }
}

pub(super) struct Choice {
    pub at: Pos,
    pub binding: Binding,
}

pub(super) struct Slide {
    pub clip: Clip,
    pub press: Pos,
    pub head: bool,
    pub armed: bool,
    pub opening: Glide,
}

fn within(at: Pos, center: Pos, scale: f32, shape: [f32; 4]) -> bool {
    let [w, h, x, y] = shape;
    let area = size(px((w * scale).max(x)), px((h * scale).max(y)));
    Bounds::centered_at(center, area).contains(&at)
}

impl Bay {
    fn grip(&self, pose: Pose) -> Pos {
        pose.bounds(self.seat).top_right() + pos(-35.5, 20.5) * (pose.scale * self.scale)
    }
}

impl Jaw {
    fn hit(&self, p: Pos) -> Option<(bool, f64)> {
        let s = self.scale;
        if within(
            p,
            self.tab,
            s,
            [f32::from(self.width) / s + 6., 32., 28., 22.],
        ) {
            return Some((false, (self.tab - p).magnitude()));
        }
        let head = self.head?;
        (!self.shared && within(p, head.at, s, [34., 34., 22., 22.]))
            .then(|| (true, (head.at - p).magnitude()))
    }
}

impl Editor {
    pub(super) fn screen_port(&self, child: &str, input: bool, name: &str) -> Option<Berth> {
        let spec = self.worker.snapshot.interfaces.get(child)?;
        let index = row_of(spec, name, input)?;
        let layout = self.shown(child)?;
        Some(
            self.screen_pose(child)?
                .port(layout.ports.seat(input, index)?),
        )
    }

    pub(super) fn jaws(&self, host: &str, bay: &Bay, pose: Pose) -> Vec<Jaw> {
        let Some(child) = &bay.mount.child else {
            return vec![];
        };
        if let Some(flight) = self.afloat.get(child)
            && !flight.lift.is_some_and(|g| g.moving(self.pace.time))
        {
            return vec![];
        }
        let snapshot = &self.worker.snapshot;
        jaws::placed(
            host,
            bay,
            pose,
            &snapshot.graph,
            &snapshot.interfaces,
            self.shown(child),
        )
    }

    fn fitted_clip(&self, clip: &Clip, target: Option<&str>) -> Option<Binding> {
        let snapshot = &self.worker.snapshot;
        clip.fitted(
            &snapshot.graph,
            &snapshot.interfaces,
            target,
            |host, field, item| self.fit_binding(host, field, item),
        )
    }

    pub(super) fn alternatives(&self, jaw: &Jaw) -> Vec<Choice> {
        let clip = &jaw.clip;
        let Some(spec) = self.worker.snapshot.interfaces.get(&clip.child) else {
            return vec![];
        };
        let ports = if clip.input {
            &spec.inputs
        } else {
            &spec.outputs
        };
        let revision = [self.worker.snapshot.edits(), self.layouts.edits()];
        let mut matches = self.clamps.choices.borrow_mut();
        if matches.revision != revision || matches.plugs != self.controls.plugs {
            matches.ports.clear();
            matches.revision = revision;
            matches.plugs.clone_from(&self.controls.plugs);
        }
        let choices = matches.ports.entry(clip.clone()).or_insert_with(|| {
            ports
                .keys()
                .filter_map(|port| Some((port.clone(), self.fitted_clip(clip, Some(port))?)))
                .collect()
        });
        choices
            .iter()
            .filter_map(|(port, binding)| {
                let at = self.screen_port(&clip.child, clip.input, port)?.at;
                if jaw.head.is_some_and(|head| (head.at - at).magnitude() < 1.) {
                    return None;
                }
                Some(Choice {
                    at,
                    binding: binding.clone(),
                })
            })
            .collect()
    }

    pub(super) fn slide_goal<'a>(&self, jaw: &Jaw, choices: &'a [Choice]) -> Option<&'a Choice> {
        let Some(Drag::Clip(slide)) = &self.drag else {
            return None;
        };
        if slide.clip != jaw.clip
            || !slide.armed && (slide.press - self.pointer).magnitude() < carry::FIRM
        {
            return None;
        }
        let scale = jaw.scale;
        let distance = |choice: &Choice| {
            let direct = (choice.at - self.pointer).magnitude();
            let y = if (jaw.tab.y - choice.at.y).abs() < px(15. * scale) {
                jaw.tab.y - px(17.5 * scale)
            } else {
                choice.at.y
            };
            let tab = point(jaw.tab.x, y);
            if within(self.pointer, choice.at, scale, [34., 34., 22., 22.]) {
                Some(direct)
            } else if (!slide.head || slide.armed)
                && within(self.pointer, tab, scale, [58., 42., 30., 22.])
            {
                Some((tab - self.pointer).magnitude())
            } else {
                None
            }
        };
        choices
            .iter()
            .filter_map(|choice| Some((choice, distance(choice)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(choice, _)| choice)
    }

    fn slide_at(&self, p: Pos) -> Option<Slide> {
        let mut best = f64::INFINITY;
        let mut hit = None;
        for card in self.plan().cards.iter().rev() {
            let host = &self.order[card.card];
            if !self.seat(card.extent).contains(&p) {
                continue;
            }
            let pose = self.screen_pose(host)?;
            for bay in &self.shown(host)?.bays {
                if bay.rack || !pose.bounds(bay.room).contains(&p) {
                    continue;
                }
                for jaw in self.jaws(host, bay, pose) {
                    if let Some((head, d)) = jaw.hit(p)
                        && d < best
                    {
                        best = d;
                        hit = Some(Slide {
                            clip: jaw.clip,
                            press: p,
                            head,
                            armed: false,
                            opening: Glide::coast(0., 1., motion::span(60), self.pace.time),
                        });
                    }
                }
            }
        }
        hit
    }

    pub(super) fn slot_grip(&self, child: &str) -> Option<Pos> {
        let host = self.worker.snapshot.parents.get(child)?;
        let pose = self.screen_pose(host)?;
        let bay = self
            .shown(host)?
            .bays
            .iter()
            .find(|bay| bay.mount.child.as_deref() == Some(child))?;
        let at = if bay.mount.mode == MountMode::Grip {
            pose.bounds(bay.seat).center()
        } else {
            bay.grip(pose)
        };
        (self.lift_at(at).as_deref() == Some(child) && self.slide_at(at).is_none()).then_some(at)
    }

    fn lift_at(&self, p: Pos) -> Option<String> {
        for card in self.plan().cards.iter().rev() {
            let host = &self.order[card.card];
            if !self.seat(card.extent).contains(&p) {
                continue;
            }
            let pose = self.screen_pose(host)?;
            for bay in &self.shown(host)?.bays {
                let Some(child) = &bay.mount.child else {
                    continue;
                };
                let seat = pose.bounds(bay.seat);
                let s = pose.scale * bay.scale;
                let grip = bay.grip(pose);
                if bay.mount.mode == MountMode::Grip && seat.contains(&p)
                    || within(p, grip, s, [52., 32., 32., 22.])
                    || self
                        .shown(child)
                        .is_some_and(|l| l.own && l.header == l.bounds)
                        && within(p, seat.top_right(), s, [52., 32., 32., 22.])
                {
                    return Some(child.clone());
                }
            }
        }
        None
    }

    pub(super) fn press_slot(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) -> bool {
        if self.wire_source.is_some()
            || self.visit.is_some()
            || self.worker.snapshot.parents.is_empty()
        {
            return false;
        }
        if let Some(Drag::Clip(slide)) = &self.drag {
            if e.button == MouseButton::Right {
                self.clamps.returning = Some((
                    slide.clip.clone(),
                    self.pointer,
                    Glide::coast(0., 1., motion::span(180), self.pace.time),
                ));
                self.drag = None;
            } else if slide.armed && e.button == MouseButton::Left {
                self.pointer = e.position;
                self.release_clip();
            } else {
                return false;
            }
        } else if e.button == MouseButton::Left && self.drag.is_none() {
            let at = e.position;
            if let Some(slide) = self.slide_at(at) {
                self.drag = Some(Drag::Clip(Box::new(slide)));
            } else if let Some(child) = self.lift_at(at) {
                self.selected = HashSet::from([child.clone()]);
                self.selected_wire = None;
                self.take_hold(child, self.camera.unproject(at));
            } else {
                return false;
            }
        } else {
            return false;
        }
        cx.stop_propagation();
        cx.notify();
        true
    }

    pub(super) fn pull_clip(&mut self) {
        let Some(Drag::Clip(slide)) = &self.drag else {
            return;
        };
        if !slide.head || slide.armed || slide.clip.input {
            return;
        }
        let delta = self.pointer - slide.press;
        if delta.magnitude() < carry::FIRM {
            return;
        }
        let Some(jaw) = self.held_jaw(&slide.clip) else {
            return;
        };
        let Some(head) = jaw.head else { return };
        let toward = head.way.ahead(delta);
        if toward.x >= toward.y.abs() {
            let snapshot = &self.worker.snapshot;
            let Some((host, field, _)) = snapshot.graph.mounted(&slide.clip.child) else {
                return;
            };
            let slot = &snapshot.interfaces[host].slots[field];
            if let Some(item) = slot.items.iter().find(|b| b.node == slide.clip.child)
                && let Some(port) = item.outputs.get(&slide.clip.name)
            {
                self.pick_up(WireSource::Output(Endpoint {
                    node: item.node.clone(),
                    port: port.clone(),
                }));
            }
        }
    }

    fn held_jaw(&self, clip: &Clip) -> Option<Jaw> {
        let host = self.worker.snapshot.parents.get(&clip.child)?;
        let bay = self
            .shown(host)?
            .bays
            .iter()
            .find(|b| b.mount.child.as_ref() == Some(&clip.child))?;
        self.jaws(host, bay, self.screen_pose(host)?)
            .into_iter()
            .find(|jaw| jaw.clip == *clip)
    }

    pub(super) fn release_clip(&mut self) {
        let Some(Drag::Clip(slide)) = &mut self.drag else {
            return;
        };
        if !slide.armed && (self.pointer - slide.press).magnitude() < carry::FIRM {
            slide.armed = true;
            return;
        }
        let clip = slide.clip.clone();
        let press = slide.press;
        let out = !slide.head
            && !slide.armed
            && f32::from(self.pointer.x - slide.press.x) * (if clip.input { -1. } else { 1. })
                >= 24.;
        let target = if out {
            self.fitted_clip(&clip, None)
        } else {
            self.held_jaw(&clip).and_then(|jaw| {
                self.slide_goal(&jaw, &self.alternatives(&jaw))
                    .map(|c| c.binding.clone())
            })
        };
        let duration = if target.is_some() { 90 } else { 180 };
        let from = if out { press } else { self.pointer };
        self.clamps.returning = Some((
            clip,
            from,
            Glide::coast(0., 1., motion::span(duration), self.pace.time),
        ));
        self.drag = None;
        if let Some(Binding {
            node: child,
            inputs,
            outputs,
        }) = target
        {
            self.worker.queue(Edit::Reclip {
                child,
                inputs,
                outputs,
            });
        }
    }

    pub(super) fn hot_clip(&self) -> Option<Clip> {
        match &self.drag {
            Some(Drag::Clip(slide)) => Some(slide.clip.clone()),
            None if !self.away
                && self.wire_source.is_none()
                && !self.worker.snapshot.parents.is_empty() =>
            {
                self.slide_at(self.pointer).map(|s| s.clip)
            }
            _ => None,
        }
    }
}
