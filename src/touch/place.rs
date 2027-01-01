use std::{
    path::Path,
    time::{Duration, Instant},
};

const JUMP: Duration = Duration::from_millis(500);
#[cfg(not(target_os = "linux"))]
const STILL: Duration = Duration::from_secs(10);

pub struct Place {
    asleep: Option<Duration>,
    last: Instant,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            asleep: asleep(),
            last: Instant::now(),
        }
    }
}

#[cfg(target_os = "linux")]
fn asleep() -> Option<Duration> {
    let read = |clock| {
        let mut time = std::mem::MaybeUninit::<libc::timespec>::uninit();
        if unsafe { libc::clock_gettime(clock, time.as_mut_ptr()) } != 0 {
            return None;
        }
        let time = unsafe { time.assume_init() };
        Some(Duration::new(time.tv_sec as u64, time.tv_nsec as u32))
    };
    let awake = read(libc::CLOCK_MONOTONIC)?;
    Some(read(libc::CLOCK_BOOTTIME)?.saturating_sub(awake))
}

#[cfg(not(target_os = "linux"))]
fn asleep() -> Option<Duration> {
    None
}

impl Place {
    pub fn slept(&mut self) -> bool {
        let passed = std::mem::replace(&mut self.last, Instant::now()).elapsed();
        let now = asleep();
        let was = std::mem::replace(&mut self.asleep, now);
        match was.zip(now) {
            Some((was, now)) => now.saturating_sub(was) > JUMP,
            #[cfg(not(target_os = "linux"))]
            None => passed > STILL,
            #[cfg(target_os = "linux")]
            None => passed > JUMP * 20,
        }
    }

    pub fn lit(&self) -> bool {
        lit(Path::new("/sys/class/drm"))
    }
}

fn lit(cards: &Path) -> bool {
    let screens = std::fs::read_dir(cards).into_iter().flatten().flatten();
    let screens = screens.filter_map(|screen| {
        let read = |name: &str| std::fs::read_to_string(screen.path().join(name)).ok();
        let plugged = read("status")?.trim() == "connected";
        plugged.then_some(read("dpms")?.trim() == "On")
    });
    screens.reduce(|any, on| any || on).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_screens_that_are_all_off_hide_the_window() {
        let cards = tempfile::tempdir().unwrap();
        assert!(lit(cards.path()));
        for (name, state) in [("a", "Off\n"), ("b", "Off\n"), ("b", "On\n")] {
            let screen = cards.path().join(name);
            std::fs::create_dir_all(&screen).unwrap();
            std::fs::write(screen.join("status"), "connected\n").unwrap();
            std::fs::write(screen.join("dpms"), state).unwrap();
            assert_eq!(lit(cards.path()), state == "On\n");
        }
    }
}
