use std::collections::VecDeque;

const KEPT: usize = 16;
const STEP: f64 = 0.5e6;
const FAR: f64 = 20e6;

pub(super) fn correction(error: f64) -> f64 {
    if error.abs() < FAR {
        error.clamp(-STEP, STEP)
    } else {
        error
    }
}

#[derive(Default)]
pub struct Offset {
    answers: VecDeque<(i64, i64)>,
    now: Option<f64>,
}

impl Offset {
    pub fn hear(&mut self, asked: i64, theirs: i64, now: i64) {
        if !(0..=now).contains(&asked) || theirs < 0 {
            return;
        }
        let way = now - asked;
        if self.answers.len() == KEPT {
            self.answers.pop_front();
        }
        self.answers.push_back((way, theirs - asked - way / 2));
        let best = self.answers.iter().min().map_or(0, |(_, offset)| *offset) as f64;
        let settles = self.answers.len() < KEPT / 2;
        self.now = Some(match self.now {
            Some(last) if !settles => last + correction(best - last),
            _ => best,
        });
    }

    pub fn get(&self) -> Option<i64> {
        self.now.map(|now| now as i64)
    }

    pub fn anew(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quickest_answer_counts_and_the_clock_never_jumps() {
        let mut offset = Offset::default();
        assert_eq!(offset.get(), None);
        let ask = |offset: &mut Offset, at: i64, true_offset: i64, there: i64, back: i64| {
            offset.hear(at, at + there + true_offset, at + there + back);
        };
        for i in 0..20 {
            let late = if i % 4 == 0 { 100_000 } else { 9_000_000 };
            ask(&mut offset, i * 100_000_000, 7_000_000_000, late, 100_000);
        }
        assert_eq!(offset.get(), Some(7_000_000_000));
        for i in 20..60 {
            let before = offset.get().unwrap();
            ask(&mut offset, i * 100_000_000, 7_003_000_000, 50_000, 50_000);
            assert!((offset.get().unwrap() - before).abs() <= STEP as i64);
        }
        assert_eq!(offset.get(), Some(7_003_000_000));
    }
}
