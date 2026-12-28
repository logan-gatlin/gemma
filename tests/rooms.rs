use gpui::{CutPath, PathBuilder, PlacedStack, Pose, Scene, Stack, StackPart, Stencil, point, px};
use gpui_renderer_wgpu::{CURVES, Rooms, TILES};
use std::rc::Rc;

const LARGEST: u64 = 1 << 24;
const TILE: usize = size_of::<gpui::PathTile>();
const CURVE: usize = size_of::<gpui::PathCurve>();

fn star(points: usize, size: f32) -> CutPath {
    let corner = |n: usize| {
        let angle = n as f32 * std::f32::consts::PI / points as f32;
        let out = size * (1. + (n % 2) as f32);
        point(px(out * angle.cos()), px(out * angle.sin()))
    };
    let corners: Vec<_> = (0..2 * points).map(corner).collect();
    let mut path = PathBuilder::fill();
    path.add_polygon(&corners, true);
    path.build().unwrap().cut(1.)
}

fn card(shape: &CutPath) -> Rc<Stencil> {
    let mut stencil = Stencil::default();
    let path = stencil.path(Default::default(), Default::default(), gpui::red().into());
    stencil.cut(path, Some(shape.clone()), 1.);
    stencil.end_layer();
    Rc::new(stencil)
}

struct Window {
    rooms: Rooms,
    card: [Vec<u8>; 10],
}

impl Window {
    fn new(largest: u64) -> Self {
        Self {
            rooms: Rooms::new(largest),
            card: Default::default(),
        }
    }

    fn place(&mut self, stencils: &[&Rc<Stencil>]) -> bool {
        let parts = stencils.iter().map(|stencil| StackPart {
            stencil: (*stencil).clone(),
            reach: Default::default(),
            depth: 1,
        });
        let stack = Rc::new(Stack::new(parts));
        let placed = [PlacedStack {
            bounds: Default::default(),
            cut: stack.cut(1.),
            stack,
            letters: None,
            pose: Pose::default(),
            lowest: 0,
        }];
        self.rooms.make_room(&Scene::default(), &placed).is_ok()
    }

    fn draw(&mut self, stencils: &[&Rc<Stencil>]) -> bool {
        if !self.place(stencils) {
            return false;
        }
        for (list, start, bytes) in self.rooms.sent() {
            let list = &mut self.card[list];
            list.resize(list.len().max(start + bytes.len()), 0);
            list[start..start + bytes.len()].copy_from_slice(bytes);
        }
        self.rooms.wrote();
        stencils.iter().for_each(|stencil| self.check(stencil));
        true
    }

    fn check(&self, stencil: &Stencil) {
        let word = |list: usize, at: usize| {
            u32::from_ne_bytes(self.card[list][at..at + 4].try_into().unwrap())
        };
        let paths = stencil.paths.borrow();
        for (name, ends) in stencil.names[2]
            .iter()
            .zip(stencil.tiles.borrow().windows(2))
        {
            let shape = &paths[Stencil::record(*name)].cut.as_ref().unwrap().tiles;
            let [[before, first], [after, _]] = [ends[0], ends[1]];
            assert_eq!((after - before) as usize, shape.tiles().len());
            for (at, tile) in (first..).zip(shape.tiles()) {
                let at = at as usize * TILE;
                assert_eq!(word(TILES, at + 8), tile.curve_count);
                assert_eq!(word(TILES, at + 16), tile.top_left.x.to_bits());
                assert_eq!(word(TILES, at + 20), tile.top_left.y.to_bits());
                let first = word(TILES, at + 4) as usize;
                let curves = &shape.curves()[tile.curve_start as usize..];
                for (n, curve) in curves[..tile.curve_count as usize].iter().enumerate() {
                    let at = (first + n) * CURVE;
                    assert_eq!(word(CURVES, at), curve.p0.x.to_bits());
                    assert_eq!(word(CURVES, at + 4), curve.p0.y.to_bits());
                }
            }
        }
    }
}

#[test]
fn a_frame_that_failed_leaves_no_trace() {
    let mut window = Window::new(LARGEST);
    let [old, new] = [30., 40.].map(|size| card(&star(50, size)));
    assert!(window.draw(&[&old]));
    assert!(window.place(&[&old, &new]));
    assert!(window.rooms.sent().next().is_some());
    window.rooms.clear();
    assert!(window.rooms.sent().next().is_none());
    assert!(window.draw(&[&new]));
    assert!(window.draw(&[&old, &new]));
}

#[test]
fn a_shape_keeps_its_room_when_another_window_draws_it_too() {
    let mut windows = [Window::new(LARGEST), Window::new(LARGEST)];
    let shape = star(8, 30.);
    let [first, second] = [card(&shape), card(&shape)];
    assert!(windows[0].draw(&[&first]));
    assert!(windows[1].draw(&[&second]));
    assert!(windows[0].draw(&[&second]));
    for size in 0..200 {
        let other = card(&star(5, 1. + size as f32 / 8.));
        assert!(windows[0].draw(&[&first, &other]));
    }
}

#[test]
fn what_fits_is_drawn_even_if_the_room_is_in_pieces() {
    let stars = [30., 40., 50., 60., 70.].map(|size| star(400, size));
    let wide = star(600, 60.);
    let curves = |shape: &CutPath| shape.tiles.counts()[1];
    assert!(stars.iter().all(|star| curves(star) < curves(&wide)));
    let [a, b, c, d, e] = stars.each_ref().map(curves);
    let mut window = Window::new(((a + b + c + d.max(e)) * CURVE) as u64);
    let cards = stars.each_ref().map(card);
    let [a, b, c, d, e] = cards.each_ref();
    assert!(window.draw(&[a, b, c, d]));
    assert!(window.draw(&[a, b, c, e]));
    assert!(window.draw(&[b, e, &card(&wide)]));
    assert!(!window.draw(&[a, b, c, d, e]));
    window.rooms.clear();
    assert!(window.draw(&[a, b, c, d]));
}
