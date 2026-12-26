use gpui::{Keystroke, Modifiers};
use std::time::{Duration, Instant};

const SOONEST_REPEAT: Duration = Duration::from_millis(150);
const LATEST_REPEAT: Duration = Duration::from_secs(3);
const FALSE_RELEASE: Duration = Duration::from_millis(20);

#[derive(Default)]
pub struct HeldKey {
    down: Option<Down>,
    pub repeats: bool,
}

struct Down {
    key: Keystroke,
    since: Instant,
    last: Instant,
    up: Option<Instant>,
}

impl Down {
    fn repeats(&self, now: Instant) -> bool {
        match self.up {
            None => now - self.last < LATEST_REPEAT,
            Some(up) => now - up < FALSE_RELEASE && up - self.since > SOONEST_REPEAT,
        }
    }
}

impl HeldKey {
    pub fn press(&mut self, key: &Keystroke, is_held: bool, now: Instant) {
        let down = self.down.take().filter(|_| cfg!(target_os = "linux"));
        let down = down.filter(|down| down.key.key == key.key && down.repeats(now));
        self.repeats = is_held || down.is_some();
        self.down = Some(Down {
            key: key.clone(),
            since: down.map_or(now, |down| down.since),
            last: now,
            up: None,
        });
    }

    pub fn release(&mut self, key: &Keystroke, now: Instant) {
        let down = self.down.as_mut();
        if let Some(down) = down.filter(|down| down.key.key == key.key) {
            down.up = Some(now);
        }
    }

    pub fn modify(&mut self, modifiers: Modifiers) {
        let command = |held: Modifiers| held.control || held.platform;
        self.down
            .take_if(|down| command(down.key.modifiers) && !command(modifiers));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    struct Keyboard {
        held: HeldKey,
        now: Instant,
    }

    impl Keyboard {
        fn new() -> Self {
            Self {
                held: HeldKey::default(),
                now: Instant::now(),
            }
        }

        fn wait(&mut self, milliseconds: u64) -> &mut Self {
            self.now += Duration::from_millis(milliseconds);
            self
        }

        fn press(&mut self, key: &'static str) -> bool {
            let key = Keystroke::parse(key).unwrap();
            self.held.press(&key, false, self.now);
            !self.held.repeats
        }

        fn release(&mut self, key: &'static str) -> &mut Self {
            let key = Keystroke::parse(key).unwrap();
            self.held.release(&key, self.now);
            self
        }
    }

    #[test]
    fn a_key_that_stays_down_counts_once() {
        let mut keys = Keyboard::new();
        assert!(keys.press("escape"));
        assert!(!keys.wait(1400).press("escape"));
        assert!(!keys.wait(30).press("escape"));
        assert!(!keys.wait(30).release("escape").wait(2).press("escape"));
        assert!(!keys.wait(30).press("escape"));
        assert!(keys.wait(30).release("escape").wait(60).press("escape"));
        assert!(keys.press("enter") && keys.press("escape"));

        let key = Keystroke::parse("escape").unwrap();
        keys.release("escape").wait(60);
        keys.held.press(&key, true, keys.now);
        assert!(keys.held.repeats, "some systems tell");
    }

    #[test]
    fn quick_presses_all_count_even_if_a_slow_frame_hands_them_over_at_once() {
        let mut keys = Keyboard::new();
        for wait in [0, 0, 60, 0] {
            assert!(keys.wait(wait).press("escape"));
            keys.release("escape");
        }
    }

    #[test]
    fn a_lost_release_does_not_swallow_the_next_press() {
        let mut keys = Keyboard::new();
        assert!(keys.press("ctrl-shift-g"));
        keys.held.modify(Modifiers::control());
        assert!(!keys.wait(660).press("ctrl-g"));
        keys.held.modify(Modifiers::none());
        assert!(keys.wait(60).press("ctrl-g"));

        assert!(keys.press("escape"));
        assert!(keys.wait(5000).press("escape"));
    }
}
