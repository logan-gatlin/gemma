use super::super::{Pos, motion, pos};
use std::{
    f32::consts::TAU,
    ops::Range,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const SETTLES: f32 = 0.2;
const HARDER: f32 = 0.145;
const LEAST: f32 = 8.;
const EASY: f32 = 44.;
const FASTEST: f32 = 1700.;
const LAP: f32 = 0.07;
const SCATTER: (f32, f32) = (0.05, 36.);
const BOW: (f32, f32) = (0.045, 34.);
const ELBOW: (f32, f32) = (0.32, 0.95);
const THERE: f32 = 3.;
const LONGEST: f32 = 4.;
const HURRIED: usize = 60;
const SLIPS: f32 = 1. / 40.;
const WORD: usize = 4;
const SWIFTEST: f32 = 0.38;
const GLIDES: f32 = 0.19;
const WARMS: f32 = 6.;
const CALMS: f32 = 5.;
const FELT: f32 = 0.6;

#[derive(Clone)]
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn within(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }

    fn pick(&mut self, among: Range<usize>) -> usize {
        among.start + (self.next() * among.len() as f32) as usize
    }

    fn bell(&mut self) -> f32 {
        let sum: f32 = (0..4).map(|_| self.next()).sum();
        (sum - 2.) * 3f32.sqrt()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum How {
    Press,
    Drag,
    Show,
    Sweep,
    Pull,
}

#[derive(Clone, Copy)]
pub enum Beat {
    Next,
    Seen,
    Glance,
    Aim,
    Press,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke {
    Letter(char),
    Back,
}

struct Part {
    from: f32,
    long: f32,
    way: (f32, f32),
}

struct Wave {
    pace: f32,
    turns: (f32, f32),
    strong: f32,
}

impl Wave {
    fn new(dice: &mut Dice, slow: f32, fast: f32, weak: f32) -> Self {
        Self {
            pace: dice.within(slow, fast),
            turns: (dice.within(0., TAU), dice.within(0., TAU)),
            strong: dice.within(weak, 1.),
        }
    }

    fn at(&self, time: f32) -> (f32, f32) {
        let turn = TAU * self.pace * time;
        let sway = |start: f32| self.strong * (turn + start).sin();
        (sway(self.turns.0), sway(self.turns.1))
    }
}

pub struct Reach {
    from: Pos,
    along: (f32, f32),
    parts: Vec<Part>,
    slow: f32,
    long: f32,
    ends: f32,
    bow: f32,
    loose: f32,
    sways: [Wave; 3],
    shakes: [Wave; 2],
}

fn eased(part: f32) -> f32 {
    let part = part.clamp(0., 1.);
    let part = part + 0.33 * part * (1. - part);
    part.powi(3) * (10. - 15. * part + 6. * part * part)
}

pub fn slow(before: f32, played: usize, left: usize) -> f32 {
    let warm = played as f32 / WARMS;
    let calm = left.saturating_sub(2) as f32 / CALMS;
    let haste = warm.min(calm).min(1.);
    let goal = 1. - (1. - SWIFTEST) * haste * haste * (3. - 2. * haste);
    goal.clamp(before - GLIDES, before + GLIDES)
}

fn sum(waves: &[Wave], time: f32) -> (f32, f32) {
    let all = waves.iter().map(|wave| wave.at(time));
    all.fold((0., 0.), |(x, y), (a, b)| (x + a, y + b))
}

impl Reach {
    fn smooth(&self, time: f32) -> (f32, f32) {
        let mut at = (0., 0.);
        for Part { from, long, way } in &self.parts {
            let share = eased((time - from) / long);
            at = (at.0 + way.0 * share, at.1 + way.1 * share);
        }
        let surge = eased(time / self.parts[0].long);
        (at.0, at.1 + self.bow * 4. * surge * (1. - surge))
    }

    pub fn share(&self, time: Duration) -> f32 {
        eased(time.as_secs_f32() / self.ends.max(0.001))
    }

    pub fn done(&self, time: Duration) -> bool {
        time.as_secs_f32() >= self.ends
    }

    pub fn at(&self, time: Duration) -> Pos {
        self.seen(time.as_secs_f32().min(self.ends))
    }

    fn seen(&self, time: f32) -> Pos {
        const STEP: f32 = 0.004;
        let (mut far, mut off) = self.smooth(time);
        let before = self.smooth(time - STEP);
        let pace = (far - before.0).hypot(off - before.1) / STEP;
        let edge = eased((time / 0.1).min((self.long - time) / 0.14) / self.slow);
        let loose = self.loose * edge;
        let (sway, _) = sum(&self.sways, time);
        let (x, y) = sum(&self.shakes, time);
        let shake = loose * (0.3 + 0.4 * (pace / 1500.).min(1.));
        far += shake * x;
        off += shake * y + loose * sway * (pace * 0.0016).min(2.6);
        let (x, y) = self.along;
        self.from + pos(x * far - y * off, y * far + x * off)
    }
}

pub struct Wrist {
    hand: Dice,
    keys: Dice,
}

impl Wrist {
    pub fn new(seed: u64) -> Self {
        Self {
            hand: Dice(seed),
            keys: Dice(!seed),
        }
    }

    pub fn of(guest: usize) -> Self {
        let told = std::env::var("GEMMA_HAND_SEED").ok();
        let seed = told.and_then(|told| told.parse().ok()).unwrap_or_else(|| {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            now.map_or(0, |now| now.as_nanos() as u64)
        });
        Self::new(seed.wrapping_add((guest as u64) << 32))
    }

    pub fn reach(&mut self, from: Pos, to: Pos, size: f32, how: How, slow: f32) -> Reach {
        let dice = &mut self.hand;
        let (slower, loose) = match how {
            How::Press => (1., 1.),
            How::Drag => (1.2, 0.45),
            How::Show => (1.25, 0.5),
            How::Sweep | How::Pull => (1., 0.6),
        };
        let loose = if motion::enabled() { loose } else { 0. };
        let size = size.max(LEAST);
        let land = |dice: &mut Dice| match how {
            How::Drag | How::Show | How::Sweep | How::Pull => 0.,
            How::Press => 0.1 * size * loose * dice.within(-1., 1.),
        };
        let to = to + pos(land(dice), land(dice));
        let way = to - from;
        let far = way.magnitude() as f32;
        let along = match far > 0. {
            true => (f32::from(way.x) / far, f32::from(way.y) / far),
            false => (1., 0.),
        };
        let hard = (far / size + 1.).log2();
        let eye = (far / size.min(EASY) + 1.).log2();
        let lap = LAP * slow;
        let long = (SETTLES + HARDER * eye) * slower * slow * (1. + 0.07 * dice.bell());
        let twice = hard > 3.6 && dice.next() < (hard - 3.) / 4.5;
        let swift = matches!(how, How::Sweep | How::Pull);
        let count = match !swift && loose > 0. && hard > 1.6 && far > 40. {
            true => 1 + usize::from(twice),
            false => 0,
        };
        let shorts: Vec<_> = (0..count).map(|_| slow * dice.within(0.17, 0.24)).collect();
        let spent = shorts.iter().sum::<f32>() - lap * count as f32;
        let surge = match how {
            How::Sweep => 0.04 + (far / 11000.).min(0.06),
            How::Pull => 0.12 + (far / 10000.).min(0.07),
            _ => (long - spent)
                .max(0.6 * long)
                .max(2.3 * slow * far / FASTEST),
        };
        let mut left = (far, 0.);
        let mut step = left;
        if count > 0 {
            let scatter = (SCATTER.0 * far).min(SCATTER.1);
            let miss = scatter * dice.within(0.25, 1.);
            let beyond = how == How::Press && dice.next() < 0.45;
            let miss = if beyond { miss } else { -1.15 * miss };
            step = (far + miss, 0.4 * scatter * loose * dice.bell());
        }
        let mut parts = vec![Part {
            from: 0.,
            long: surge,
            way: step,
        }];
        let mut end = surge;
        for (at, long) in shorts.into_iter().enumerate() {
            left = (left.0 - step.0, left.1 - step.1);
            let share = match at + 1 == count {
                true => 1.,
                false => dice.within(0.72, 0.9),
            };
            step = (left.0 * share, left.1 * share);
            let from = end - lap;
            parts.push(Part {
                from,
                long,
                way: step,
            });
            end = from + long;
        }
        let turn = along.0 * ELBOW.1 - along.1 * ELBOW.0;
        let bow = (BOW.0 * far).min(BOW.1) * turn * (1. + 0.35 * dice.bell());
        let mut reach = Reach {
            from,
            along,
            parts,
            slow,
            long: end,
            ends: end,
            bow: -bow * loose.sqrt(),
            loose,
            sways: std::array::from_fn(|_| Wave::new(dice, 2.2, 5.5, 0.5)),
            shakes: std::array::from_fn(|_| Wave::new(dice, 8., 12., 0.8)),
        };
        let goal = reach.seen(end);
        let near = (0.06 * size).min(THERE);
        while how == How::Press
            && reach.ends > 0.
            && (reach.seen(reach.ends) - goal).magnitude() < near as f64
        {
            reach.ends = (reach.ends - 0.005).max(0.);
        }
        reach
    }

    pub fn beat(&mut self, beat: Beat, slow: f32) -> Duration {
        let (least, most) = match beat {
            Beat::Next => (0.16, 0.3),
            Beat::Seen => (0.22, 0.36),
            Beat::Glance => (0.09, 0.16),
            Beat::Aim => (0.05, 0.09),
            Beat::Press => (0.07, 0.11),
        };
        let slow = match beat {
            Beat::Press => slow.max(FELT),
            _ => slow * slow,
        };
        Duration::from_secs_f32(slow * self.hand.within(least, most))
    }

    pub fn types(&mut self, text: &str, slow: f32) -> Vec<(Stroke, Duration)> {
        let letters: Vec<char> = text.chars().collect();
        let slips = motion::enabled() && letters.len() < HURRIED && prose(text);
        let mut strokes = vec![];
        let mut slip = None;
        let mut heavy = 1.;
        let mut at = 0;
        while let Some(&letter) = letters.get(at) {
            let last = at.checked_sub(1).map(|at| letters[at]);
            if last.is_none_or(char::is_whitespace) {
                let word = letters[at..].iter().take_while(|own| own.is_alphabetic());
                let word = word.count();
                heavy = 1.;
                slip = (slips && word >= WORD && self.keys.next() < SLIPS)
                    .then(|| at + self.keys.pick(1..word));
            }
            if slip.take_if(|slip| *slip == at).is_some() {
                let wrong = self.slip(&letters[at..]);
                let right = wrong.iter().zip(&letters[at..]);
                let right = right.take_while(|(one, other)| one == other).count();
                let first = strokes.len();
                for (letter, last) in wrong.iter().zip(last.iter().chain(&wrong)) {
                    strokes.push((Stroke::Letter(*letter), self.pace(*letter, Some(*last))));
                }
                strokes[first + wrong.len() - 1].1 += self.keys.within(0.18, 0.36);
                for _ in right..wrong.len() {
                    strokes.push((Stroke::Back, self.keys.within(0.08, 0.12)));
                }
                if let Some((_, pace)) = strokes.last_mut() {
                    *pace += self.keys.within(0.05, 0.14);
                }
                at += right;
                heavy = 1.3;
                continue;
            }
            strokes.push((Stroke::Letter(letter), heavy * self.pace(letter, last)));
            at += 1;
        }
        let spent: f32 = strokes.iter().map(|(_, pace)| pace).sum();
        let slow = match letters.len() < HURRIED {
            true => slow,
            false => slow * (LONGEST / spent).min(1.),
        };
        let strokes = strokes.into_iter();
        strokes
            .map(|(stroke, pace)| (stroke, Duration::from_secs_f32(pace * slow)))
            .collect()
    }

    fn pace(&mut self, letter: char, last: Option<char>) -> f32 {
        match last {
            Some(last) if last == letter => self.keys.within(0.06, 0.08),
            Some(last) if last.is_alphanumeric() => self.keys.within(0.07, 0.12),
            _ => self.keys.within(0.09, 0.14),
        }
    }

    fn slip(&mut self, rest: &[char]) -> Vec<char> {
        let word = rest.iter().take_while(|own| own.is_alphabetic()).count();
        let (letter, next) = (rest[0], rest.get(1).filter(|_| word > 1));
        let beside = self.beside(letter);
        let (mut wrong, on) = match (self.keys.pick(0..5), next) {
            (0, Some(next)) if *next != letter => (vec![*next, letter], 2),
            (1, Some(next)) if *next != letter => (vec![*next], 2),
            (2, next) if next != Some(&letter) => (vec![letter, letter], 1),
            _ => (vec![beside], 1),
        };
        let late = self.keys.pick(0..3).min(word - on);
        wrong.extend(&rest[on..on + late]);
        wrong
    }

    fn beside(&mut self, letter: char) -> char {
        const ROWS: [&[u8]; 3] = [b"qwertyuiop", b"asdfghjkl", b"zxcvbnm"];
        let small = letter.to_ascii_lowercase() as u32;
        let find = |row: &&[u8]| row.iter().position(|key| *key as u32 == small);
        let seat = ROWS.iter().find_map(|row| Some((row, find(row)?)));
        let Some((row, at)) = seat else {
            return if letter == 'e' { 'r' } else { 'e' };
        };
        let near = match at {
            0 => 1,
            at if at + 1 == row.len() => at - 1,
            at => at + 2 * self.keys.pick(0..2) - 1,
        };
        let near = row[near] as char;
        match letter.is_uppercase() {
            true => near.to_ascii_uppercase(),
            false => near,
        }
    }
}

fn prose(text: &str) -> bool {
    text.split_whitespace().all(|word| {
        let word = word.trim_end_matches(['.', ',', '!', '?', ':', ';']);
        let mut rest = word.chars().skip(1);
        word.starts_with(char::is_alphabetic)
            && rest.all(|own| own.is_lowercase() || matches!(own, '-' | '\'' | '’'))
    })
}

pub fn drift(time: Duration) -> Pos {
    if !motion::enabled() {
        return Pos::default();
    }
    let time = time.as_secs_f32();
    let sway = |pace: f32, start: f32| (TAU * pace * time + start).sin() - start.sin();
    let x = 0.9 * sway(0.31, 0.4) + 0.5 * sway(0.73, 2.1);
    let y = 0.8 * sway(0.27, 1.7) + 0.5 * sway(0.61, 0.2);
    pos(x, y) * eased(time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_always_arrives_and_moves_the_same_way_for_the_same_seed() {
        let (from, to) = (pos(900., 520.), pos(245., 265.));
        for (size, slow) in [(10., 1.), (60., 1.), (10., SWIFTEST)] {
            let mut wrists = [Wrist::new(7), Wrist::new(7)];
            for _ in 0..50 {
                let [one, two] = wrists
                    .each_mut()
                    .map(|wrist| wrist.reach(from, to, size, How::Press, slow));
                let end = Duration::from_secs(3);
                assert!(one.done(end));
                assert!(((one.at(end) - to).magnitude() as f32) < 0.25 * size);
                assert_eq!(one.at(Duration::ZERO), from);
                let half = Duration::from_millis(100);
                assert_eq!(one.at(half), two.at(half));
            }
        }
        let text = "Counter shows the points of both players";
        let (mut wrist, mut slips) = (Wrist::new(5), 0);
        for _ in 0..400 {
            let mut typed = String::new();
            for (stroke, _) in wrist.types(text, 1.) {
                match stroke {
                    Stroke::Letter(letter) => typed.push(letter),
                    Stroke::Back => drop(typed.pop()),
                }
            }
            assert_eq!(typed, text);
            slips += wrist
                .types(text, 1.)
                .iter()
                .any(|(own, _)| *own == Stroke::Back) as usize;
            for plain in ["libraries/data", "x1 = sinus(time)", "1200", "soundLevel"] {
                assert_eq!(wrist.types(plain, 1.).len(), plain.chars().count());
            }
        }
        assert!((20..120).contains(&slips), "{slips}");
        let drag = Wrist::new(3).reach(from, to, 10., How::Drag, 1.);
        assert!(((drag.at(Duration::from_secs(3)) - to).magnitude() as f32) < 0.01);
    }

    #[test]
    fn a_hand_hurries_only_within_a_long_batch_and_never_jumps() {
        let paces = |left: &mut dyn Iterator<Item = usize>| {
            let mut pace = 1.;
            let steps = left.enumerate();
            let paces = steps.map(|(played, left)| {
                pace = slow(pace, played, left);
                pace
            });
            paces.collect::<Vec<_>>()
        };
        let calm = |paces: &[f32]| {
            let mut pairs = paces.windows(2);
            pairs.all(|two| (two[0] - two[1]).abs() <= GLIDES + 0.001)
        };
        assert!(paces(&mut (1..=3).rev()).iter().all(|pace| *pace == 1.));
        let long = paces(&mut (1..=40).rev());
        assert_eq!((long[0], long[20], long[39]), (1., SWIFTEST, 1.));
        let more = paces(&mut (2..=8).rev().chain((1..=9).rev()));
        let fewer = paces(&mut (30..=40).rev().chain([1]));
        assert!(calm(&long) && calm(&more) && calm(&fewer));
    }
}
