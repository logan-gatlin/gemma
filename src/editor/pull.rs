use super::controls::Target;
use super::layout::Openings;
use super::*;
use std::time::{Duration, Instant};

const SLIDE: Duration = Duration::from_millis(190);

pub(super) struct Pull {
    pub target: Target,
    open: f32,
    slide: Slide,
}

struct Slide {
    from: f32,
    to: f32,
    start: Instant,
}

fn eased(slide: &Slide, now: Instant) -> Option<f32> {
    let t = now.duration_since(slide.start).as_secs_f32() / SLIDE.as_secs_f32();
    let left = (1. - t).max(0.).powi(3);
    (t < 1.).then_some(slide.to + (slide.from - slide.to) * left)
}

impl Editor {
    pub(super) fn openings(&self, id: &str) -> Openings<'_> {
        Openings {
            expanded: &self.controls.expanded,
            ajar: self
                .controls
                .pull
                .as_ref()
                .filter(|pull| pull.target.node == id)
                .map(|pull| (&pull.target, pull.open)),
        }
    }

    pub(super) fn patched(&self, id: &str, rows: &[display::Widget]) -> bool {
        rows.iter().any(|row| {
            let display::Widget::Ports { input, output, .. } = row else {
                return false;
            };
            self.worker.snapshot.graph.connections.iter().any(|wire| {
                (wire.to.node == *id && input.as_ref() == Some(&wire.to.port))
                    || (wire.from.node == *id && output.as_ref() == Some(&wire.from.port))
            })
        })
    }

    fn part(&mut self, pull: Option<Pull>) {
        let mut changed = HashSet::new();
        changed.extend(pull.as_ref().map(|p| p.target.node.clone()));
        let previous = std::mem::replace(&mut self.controls.pull, pull);
        changed.extend(previous.map(|p| p.target.node));
        self.relayout_cards(Some(&changed));
    }

    pub(super) fn toggle_section(&mut self, target: Target) {
        let expanded = self.controls.expanded.contains(&target);
        let from = self
            .controls
            .pull
            .as_ref()
            .filter(|pull| pull.target == target)
            .map_or(f32::from(expanded), |pull| pull.open);
        self.slide_section(target, from, !expanded);
        self.save_workspace();
    }

    pub(super) fn slide_section(&mut self, target: Target, from: f32, open: bool) {
        if open {
            self.controls.expanded.insert(target.clone());
        } else {
            self.controls.expanded.remove(&target);
        }
        self.part(Some(Pull {
            target,
            open: from,
            slide: Slide {
                from,
                to: f32::from(open),
                start: Instant::now(),
            },
        }));
    }

    pub(super) fn advance_section(&mut self, now: Instant) -> bool {
        let Some(pull) = self.controls.pull.take() else {
            return false;
        };
        let open = eased(&pull.slide, now);
        let node = pull.target.node.clone();
        self.canvas.owe([node.clone()]);
        match open {
            Some(open) => self.part(Some(Pull { open, ..pull })),
            None => self.relayout_cards(Some(&HashSet::from([node]))),
        }
        self.update_hover();
        open.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_starts_at_the_current_position_and_reaches_its_stop() {
        let start = Instant::now();
        let slide = Slide {
            from: 0.4,
            to: 1.,
            start,
        };
        assert!((eased(&slide, start).unwrap() - 0.4).abs() < 1e-6);
        let half = eased(&slide, start + SLIDE / 2).unwrap();
        assert!(half > 0.7 && half < 1.);
        assert_eq!(eased(&slide, start + SLIDE), None);
    }
}
