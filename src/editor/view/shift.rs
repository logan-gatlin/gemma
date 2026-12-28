use super::{
    cables::Connections,
    cards::{self, Deck, Guest, Holds, Wire},
    glimpse::Glimpse,
    marks::{Pose, Sheet},
    print::Print,
    *,
};
use crate::editor::{
    carry::Flight,
    gather::{End, Gather},
};
use gpui::App;
use std::cell::OnceCell;

pub(in crate::editor) struct Plates {
    glimpse: Glimpse,
    view: Camera,
    print: OnceCell<Rc<Print>>,
}

impl Plates {
    pub(super) fn new(glimpse: Glimpse, view: Camera) -> Self {
        Self {
            glimpse,
            view,
            print: OnceCell::new(),
        }
    }

    fn print(&self, window: &mut Window) -> Rc<Print> {
        let draw = || {
            Rc::new(Print::of(Sheet::drawn(window, |pen| {
                let least = glimpse::LEAST_BADGE;
                self.glimpse.paint(Pos::default(), 1., least, pen);
            })))
        };
        self.print.get_or_init(draw).clone()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Sway {
    pub view: Camera,
    pub fade: f32,
}

impl Sway {
    pub const STILL: Self = Self {
        view: Camera {
            pan: point(px(0.), px(0.)),
            log_zoom: 0.,
        },
        fade: 1.,
    };

    pub fn faded(fade: f32) -> Option<Self> {
        (fade < 1.).then_some(Self {
            fade,
            ..Self::STILL
        })
    }
}

#[derive(Clone)]
pub(super) struct Seat {
    pub corner: Pos,
    pub scale: f32,
    pub fade: f32,
}

pub(super) fn faded(fade: f32, window: &mut Window, paint: impl FnOnce(&mut Window)) {
    if fade > 0. {
        window.with_element_opacity((fade < 1.).then_some(fade), paint);
    }
}

pub(super) struct Loose<'a> {
    end: &'a Endpoint,
    input: bool,
    role: gemma::Role,
    seat: End,
    fade: f32,
}

pub(super) struct Plugs<'a> {
    mounts: Connections<'a>,
    loose: Vec<Loose<'a>>,
    known: HashSet<(&'a Endpoint, bool)>,
}

impl<'a> Plugs<'a> {
    pub fn new(cables: &'a crate::editor::cable::Cables) -> Self {
        Self {
            mounts: Connections::new(cables),
            loose: vec![],
            known: HashSet::new(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Spun<'a> {
    pub wire: &'a Connection,
    pub look: Look,
    pub flow: Flow,
    pub role: gemma::Role,
    pub ends: Option<[End; 2]>,
    pub loose: [Option<f32>; 2],
    pub sway: Option<Sway>,
    pub gathers: bool,
}

impl Editor {
    pub(in crate::editor) fn look_of(&self, wire: &Connection) -> Look {
        let snapshot = &self.worker.snapshot;
        Look {
            live: self.flows(wire),
            misfit: snapshot.misfit(&wire.to).is_some(),
            selected: self.selected_wire.as_ref() == Some(wire),
            hovered: self.hovered_wire.as_ref() == Some(wire),
            strands: snapshot.lists.carried(&wire.to),
        }
    }

    pub(super) fn spin<'a>(
        &self,
        spun: Spun<'a>,
        viewport: Bounds<Pixels>,
        cards: &mut Connections<'a>,
        plugs: &mut Plugs<'a>,
    ) -> Wire {
        let Spun {
            wire,
            look,
            flow,
            role,
            ends,
            loose,
            sway,
            gathers,
        } = spun;
        let course = match ends {
            Some(ends) => self.course(wire, ends),
            None => self.course(wire, self.wire_ends(wire)),
        };
        let view = sway.unwrap_or(Sway::STILL).view;
        let shown = Bounds::new(
            view.unproject(viewport.origin - self.camera.pan),
            viewport.size.map(|side| side * (1. / view.scale())),
        );
        let seen = course.visible_in(shown);
        let near = seen || course.visible_in(shown.dilate(Plan::MARGIN));
        for (input, end) in [(false, &wire.from), (true, &wire.to)] {
            let side = usize::from(input);
            let mounts = match loose[side] {
                None => &mut *cards,
                Some(_) if !near => continue,
                Some(fade) => {
                    if plugs.known.insert((end, input))
                        && let Some(seat) = ends
                            .map(|ends| ends[side])
                            .or_else(|| self.port_on_card(end, input))
                    {
                        plugs.loose.push(Loose {
                            end,
                            input,
                            role,
                            seat,
                            fade,
                        });
                    }
                    &mut plugs.mounts
                }
            };
            if input {
                mounts.join(end, self.cables.joint(end), course.first.plug);
            } else {
                mounts.outlet(end, course.first.outlet);
            }
            mounts.lay(end, input, course.legs[side].as_ref(), look);
        }
        Wire {
            seen: Cell::new(seen),
            flow,
            gathers,
            sway,
            ..self.wire(wire, course, look)
        }
    }

    pub(super) fn wire(&self, wire: &Connection, course: wires::Course, look: Look) -> Wire {
        let source = self.worker.snapshot.routes.source(&wire.from);
        Wire {
            seen: Cell::new(false),
            course,
            look,
            flow: Flow::new(source.unwrap_or(&wire.from)),
            afloat: self.floats(&wire.from.node) || self.floats(&wire.to.node),
            gathers: false,
            sway: None,
            ends: Rc::new([wire.from.clone(), wire.to.clone()]),
        }
    }

    pub(super) fn loose_plugs(&self, plugs: Plugs) -> Vec<Div> {
        let Plugs {
            mut mounts, loose, ..
        } = plugs;
        let scale = self.camera.scale();
        let jacks = loose.into_iter().filter_map(|plug| {
            let (berth, room) = plug.seat;
            let ring = if plug.input {
                Ring::input(plug.role, false)
            } else {
                Ring::output(false)
            };
            let jack = Jack {
                mount: mounts.mount(plug.end, plug.input)?,
                seat: berth.moved(-room.origin),
                ring,
                face: Face::Port,
            };
            let plugs = cards::plugs(&[jack], room.size, scale);
            Some(
                cards::place(div(), self.seat(room))
                    .opacity(plug.fade)
                    .child(plugs),
            )
        });
        jacks.collect()
    }

    pub(super) fn gathered_seat(&self, gather: &Gather, id: &str) -> Option<Seat> {
        let layout = self.layouts.get(id)?;
        let [outer, base] = self.stance(gather, id)?;
        let rest = layout.bounds + outer;
        let view = gather.view();
        let goal = view.project(layout.bounds.origin + base);
        let scale = self.camera.scale();
        Some(Seat {
            corner: self.seat(rest).origin + (goal - rest.origin) * scale,
            scale: scale * view.scale(),
            fade: gather.shows_cards(),
        })
    }

    pub(super) fn moved_seat(&self, id: &str) -> Option<(Deck, Seat)> {
        for gather in &self.shifts.gathers {
            if !gather.inward && gather.holds(id) {
                return Some((Deck::Above, self.gathered_seat(gather, id)?));
            }
            if gather.inward && gather.group == id {
                let seat = self.still_seat(self.card_extent(id)?, gather.shows_group());
                return Some((Deck::Under, seat));
            }
        }
        let fade = self.shifts.fades.get(id)?;
        Some((
            Deck::Resting,
            self.still_seat(self.card_extent(id)?, fade.at),
        ))
    }

    fn still_seat(&self, extent: Bounds<Pixels>, fade: f32) -> Seat {
        Seat {
            corner: self.seat(extent).origin,
            scale: self.camera.scale(),
            fade,
        }
    }

    pub(super) fn guests(&self, viewport: Bounds<Pixels>) -> Vec<Guest> {
        let mut guests = vec![];
        for gather in &self.shifts.gathers {
            if !gather.inward {
                guests.push(Guest {
                    id: gather.group.clone(),
                    room: gather.seat.size,
                    seat: self.still_seat(gather.seat, gather.shows_group()),
                    deck: Deck::Under,
                    holds: Holds::Nothing,
                });
                continue;
            }
            guests.extend(gather.cards().filter_map(|id| {
                Some(Guest {
                    id: id.clone(),
                    room: self.shown(id)?.bounds.size,
                    seat: self.gathered_seat(gather, id)?,
                    deck: Deck::Above,
                    holds: Holds::Cards,
                })
            }));
        }
        let fades = self.shifts.fades.iter();
        guests.extend(fades.filter_map(|(id, fade)| {
            let seat = fade.leaves?;
            Some(Guest {
                id: id.clone(),
                room: seat.size,
                seat: self.still_seat(seat, fade.at),
                deck: Deck::Resting,
                holds: Holds::Nothing,
            })
        }));
        guests.retain(|guest| {
            let size = guest.room.map(|side| side * guest.seat.scale);
            Bounds::new(guest.seat.corner, size).intersects(&viewport)
        });
        guests.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        guests
    }

    pub(super) fn press_on(&mut self, e: &MouseDownEvent) {
        if self.shifts.idle() {
            return;
        }
        let (at, takes) = (e.position, e.button != MouseButton::Middle);
        let caught = self.caught(at).filter(|_| takes);
        let shows = caught.is_none() && takes && self.shows_card(at);
        self.give_way();
        self.shifts.missed = !shows;
        if let Some((id, flights)) = caught {
            self.afloat.extend(flights);
            self.shifts.missed = self.node_at(at).is_none_or(|(hit, _)| hit != id);
        }
    }

    fn caught(&self, at: Pos) -> Option<(String, Vec<(String, Flight)>)> {
        let reach = px(targets::REACH + PORT_RADIUS);
        let mut cards = self.order.iter().rev().filter_map(|id| {
            let mut gathers = self.shifts.gathers.iter();
            let gather = gathers.find(|gather| !gather.inward && gather.holds(id))?;
            let seat = self.gathered_seat(gather, id)?;
            let face = self.shown(id)?.bounds;
            let local = (at - seat.corner) / seat.scale;
            let room = Bounds::new(Pos::default(), face.size).dilate(reach);
            if seat.fade < 0.5 || !room.contains(&local) {
                return None;
            }
            let way = self.camera.unproject(at) - local - face.origin - self.seen_at(id)?;
            let flight = |id: &String| Some((id.clone(), Flight::from(self.seen_at(id)? + way)));
            Some((id.clone(), gather.cards().filter_map(flight).collect()))
        });
        cards.next()
    }

    fn shows_card(&self, at: Pos) -> bool {
        let Some((id, _)) = self.node_at(at) else {
            return false;
        };
        if let Some((deck, seat)) = self.moved_seat(id) {
            return deck != Deck::Above && seat.fade >= 0.5;
        }
        let near = Bounds::centered_at(at, size(px(1.), px(1.)));
        let mut guests = self.guests(near).into_iter();
        !guests.any(|guest| guest.seat.fade >= 0.5)
    }

    pub(super) fn gather_sway(&self, gather: &Gather) -> Sway {
        let view = gather.view();
        Sway {
            view: Camera {
                pan: view.pan * self.camera.scale(),
                ..view
            },
            fade: gather.shows_cards(),
        }
    }

    pub(super) fn stand_ins(&self, window: &mut Window) -> impl IntoElement + use<> {
        let pan = cards::whole(self.camera.pan, window);
        let zoom = self.camera.scale();
        let plates = self.shifts.gathers.iter().filter_map(|gather| {
            let plates = gather.plates.as_ref()?;
            let fade = if self.shifts.waits {
                1.
            } else {
                gather.shows_plates()
            };
            let (view, from) = (gather.view(), plates.view);
            let corner = view.project(gather.way() - from.pan * (1. / from.scale()));
            let pose = Pose {
                scale: zoom * view.scale() / from.scale(),
                ..Pose::STILL
            };
            (fade > 0.).then(|| (plates.print(window), pan + corner * zoom, pose, fade))
        });
        let plates: Vec<_> = plates.collect();
        let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
            for (print, corner, pose, fade) in &plates {
                faded(*fade, window, |window| {
                    print.paint(bounds.origin + *corner, *pose, window, cx);
                });
            }
        };
        canvas(|_, _, _| (), paint).absolute().size_full()
    }
}
