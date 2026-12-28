use super::key::{Key, random};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

pub type Secret = [u8; 32];

const FIRST: Duration = Duration::from_secs(5);
const DEAF: Duration = Duration::from_secs(600);
const PATIENCE: u32 = 5;

#[derive(Clone, Copy)]
pub enum Side {
    Editor,
    Lender,
}

fn mark(tag: &str, parts: &[&[u8]]) -> [u8; 32] {
    let mut hash = Sha256::new_with_prefix(tag);
    parts.iter().for_each(|part| hash.update(part));
    hash.finalize().into()
}

pub struct Meeting {
    side: Side,
    editor: Key,
    lender: Key,
    pub secret: Secret,
}

impl Meeting {
    pub fn new(side: Side, editor: Key, lender: Key) -> Self {
        let secret = random();
        Self {
            side,
            editor,
            lender,
            secret,
        }
    }

    fn sealed(&self, side: Side, secret: &Secret) -> [u8; 32] {
        let tag = match side {
            Side::Editor => "gemma editor",
            Side::Lender => "gemma lender",
        };
        mark(tag, &[&self.editor.0, &self.lender.0, secret])
    }

    pub fn seal(&self) -> [u8; 32] {
        self.sealed(self.side, &self.secret)
    }

    pub fn digits(&self, seal: &[u8; 32], theirs: &Secret) -> Option<u32> {
        let (other, first, second) = match self.side {
            Side::Editor => (Side::Lender, &self.secret, theirs),
            Side::Lender => (Side::Editor, theirs, &self.secret),
        };
        if self.sealed(other, theirs) != *seal {
            return None;
        }
        let parts = [&self.editor.0[..], &self.lender.0, first, second];
        let [a, b, c, d, ..] = mark("gemma digits", &parts);
        Some(u32::from_be_bytes([a, b, c, d]) % 1_000_000)
    }
}

pub fn spoken(digits: u32) -> String {
    format!("{:03} {:03}", digits / 1000, digits % 1000)
}

#[derive(Default)]
pub struct Guard {
    meets: bool,
    failed: u32,
    until: Option<Instant>,
}

impl Guard {
    pub fn admit(&mut self, now: Instant) -> Result<(), Option<Duration>> {
        if let Some(left) = self
            .until
            .and_then(|until| until.checked_duration_since(now))
        {
            return Err(Some(left));
        }
        if self.meets {
            return Err(None);
        }
        self.meets = true;
        Ok(())
    }

    pub fn deaf(&self, now: Instant) -> bool {
        self.failed >= PATIENCE && self.until.is_some_and(|until| until > now)
    }

    pub fn over(&mut self, met: Option<bool>, now: Instant) {
        self.meets = false;
        match met {
            Some(true) => self.failed = 0,
            Some(false) => {
                self.failed += 1;
                let wait = match self.failed {
                    PATIENCE.. => DEAF,
                    failed => FIRST * 2u32.pow(failed - 1),
                };
                self.until = Some(now + wait);
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_show_the_same_digits_and_a_changed_number_none() {
        let keys = (Key([1; 32]), Key([2; 32]));
        let editor = Meeting::new(Side::Editor, keys.0, keys.1);
        let lender = Meeting::new(Side::Lender, keys.0, keys.1);
        let shown = editor.digits(&lender.seal(), &lender.secret);
        assert!(shown.is_some());
        assert_eq!(shown, lender.digits(&editor.seal(), &editor.secret));
        assert_eq!(editor.digits(&lender.seal(), &random()), None);
        let between = Meeting::new(Side::Lender, keys.0, Key([3; 32]));
        assert_eq!(editor.digits(&between.seal(), &between.secret), None);
    }

    #[test]
    fn every_failed_meeting_costs_more_time_until_nobody_answers() {
        let mut guard = Guard::default();
        let mut now = Instant::now();
        let mut last = Duration::ZERO;
        for _ in 0..PATIENCE {
            assert!(!guard.deaf(now));
            assert_eq!(guard.admit(now), Ok(()));
            assert_eq!(guard.admit(now), Err(None));
            guard.over(Some(false), now);
            let wait = guard.admit(now).unwrap_err().unwrap();
            assert!(wait >= 2 * last && wait > last);
            assert!(guard.admit(now + wait / 2).is_err());
            if guard.deaf(now) {
                assert_eq!(wait, DEAF);
            }
            (now, last) = (now + wait + Duration::from_millis(1), wait);
        }
        assert_eq!(last, DEAF);
        guard.admit(now).unwrap();
        guard.over(Some(true), now);
        assert_eq!(guard.admit(now), Ok(()));
    }
}
