use serde_json::{Value, json};

#[derive(Default)]
pub struct Load {
    was: Option<[f64; 3]>,
    pub last: Value,
}

#[cfg(target_os = "linux")]
fn numbers(file: &str) -> Vec<f64> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let text = text.rsplit_once(')').map_or(&*text, |(_, rest)| rest);
    let line = text.lines().next().unwrap_or_default();
    let words = line.split_whitespace();
    words.map(|word| word.parse().unwrap_or(0.)).collect()
}

#[cfg(target_os = "linux")]
fn used(pid: &str) -> f64 {
    let own: f64 = numbers(&format!("/proc/{pid}/stat"))
        .iter()
        .skip(11)
        .take(2)
        .sum();
    let threads = std::fs::read_dir(format!("/proc/{pid}/task"));
    let threads = threads.into_iter().flatten().flatten();
    let children = threads.map(|thread| {
        let children = std::fs::read_to_string(thread.path().join("children"));
        let children = children.unwrap_or_default();
        children.split_whitespace().map(used).sum::<f64>()
    });
    own + children.sum::<f64>()
}

#[cfg(target_os = "linux")]
fn card() -> Option<f64> {
    let cards = std::fs::read_dir("/sys/class/drm").ok()?.flatten();
    let busy = cards.filter_map(|card| {
        let text = std::fs::read_to_string(card.path().join("device/gpu_busy_percent"));
        text.ok()?.trim().parse::<f64>().ok()
    });
    busy.reduce(f64::max)
}

impl Load {
    pub fn begin() -> Self {
        let mut load = Self::default();
        load.measure();
        load
    }

    #[cfg(target_os = "linux")]
    pub fn measure(&mut self) {
        let all = numbers("/proc/stat");
        let whole: f64 = all.iter().skip(1).take(8).sum();
        let idle: f64 = all.iter().skip(4).take(2).sum();
        let now = [whole, whole - idle, used(&std::process::id().to_string())];
        if let Some(was) = self.was.replace(now) {
            let [whole, busy, own] = std::array::from_fn(|i| (now[i] - was[i]).max(0.));
            let share = |part: f64| (1000. * part / whole.max(1.)).round() / 10.;
            self.last = json!({
                "gemma": share(own),
                "other programs": share((busy - own).max(0.)),
                "graphics card": card(),
            });
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn measure(&mut self) {
        self.was = None;
    }
}
