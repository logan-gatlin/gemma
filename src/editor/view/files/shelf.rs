use super::{front::Front, *};
use crate::editor::view::lettering::Name;

const LEAST: [f32; 2] = [216., 300.];

pub(super) struct Entry {
    pub title: Name,
    pub origin: Name,
}

pub(super) struct Spot {
    pub row: usize,
    pub folder: Bounds<Pixels>,
    pub front: Rc<Front>,
}

#[derive(Default)]
pub(super) struct Shelf {
    pub spots: Vec<Spot>,
    pub columns: usize,
    pub high: f32,
}

struct Plan {
    edge: f32,
    top: f32,
    gap: f32,
    below: f32,
    columns: usize,
    folder: gpui::Size<Pixels>,
}

pub(in crate::editor) fn margin(wide: f32) -> f32 {
    (wide * 0.025).clamp(24., 56.).round()
}

impl Plan {
    fn new(wide: f32) -> Self {
        let edge = margin(wide);
        let (full, gap) = (wide - 2. * edge, (edge * 0.8).round());
        let least = (wide * 0.19).clamp(LEAST[0], LEAST[1]);
        let columns = (((full + gap) / (least + gap)) as usize).max(1);
        let own = ((full + gap) / columns as f32 - gap).floor();
        let high = (own * 0.72).round();
        let tab = gallery::above(high);
        Self {
            edge,
            top: tab + (edge * 0.5).round(),
            gap,
            below: tab + (gap * 0.7).round(),
            columns,
            folder: size(px(own), px(high)),
        }
    }

    fn high(&self, count: usize) -> f32 {
        let rows = count.div_ceil(self.columns) as f32;
        self.top + rows * (f32::from(self.folder.height) + self.below)
    }

    fn folder(&self, at: usize) -> Bounds<Pixels> {
        let [row, column] = [at / self.columns, at % self.columns].map(|v| v as f32);
        let [wide, high] = [self.folder.width, self.folder.height].map(f32::from);
        let corner = pos(
            self.edge + column * (wide + self.gap),
            self.top + row * (high + self.below),
        );
        Bounds::new(corner, self.folder)
    }
}

impl Shelf {
    pub fn new(count: usize, shown: &[Entry], wide: f32, window: &Window) -> (Self, f32) {
        let plan = Plan::new(wide);
        let mounts = Front::mounts(plan.folder, window);
        let spots = shown.iter().enumerate().map(|(at, entry)| Spot {
            row: at / plan.columns,
            folder: plan.folder(at),
            front: Rc::new(Front::new(plan.folder, entry, mounts.clone(), window)),
        });
        let shelf = Self {
            spots: spots.collect(),
            columns: plan.columns,
            high: plan.high(shown.len()),
        };
        (shelf, plan.high(count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_has_one_size_and_keeps_its_two_lines_and_its_picture_inside() {
        for wide in (320..3200).step_by(7) {
            let plan = Plan::new(wide as f32);
            let folders: Vec<_> = (0..40).map(|at| plan.folder(at)).collect();
            let (pad, letter, frame) = Front::places(plan.folder);
            let own = Bounds::new(Pos::default(), plan.folder);
            for (at, folder) in folders.iter().enumerate() {
                assert_eq!(folder.size, folders[0].size);
                assert!(folder.left() > px(0.) && folder.right() < px(wide as f32));
                assert!(f32::from(folder.bottom()) < plan.high(at + 1));
                let tab = px(gallery::above(folder.size.height.into()));
                let above = at.checked_sub(plan.columns).map(|at| folders[at].bottom());
                assert!(folder.top() - tab > above.unwrap_or_default());
            }
            assert!(own.contains(&frame.origin) && own.contains(&frame.bottom_right()));
            assert!(px(pad + 2. * letter) < frame.top());
        }
    }
}
