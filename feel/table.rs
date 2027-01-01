use super::{
    cases::{CASES, STEADY},
    editor::Times,
    screen::{Does, no_card, why},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Write as _,
    path::Path,
    thread,
};

const HAND: f64 = 33.;
const GAP: f64 = 33.4;
const STUCK: f64 = 100.;
const CARD: &str = "waiting for the graphics card";
const WIDE: [usize; 10] = [22, 12, 15, 4, 12, 12, 6, 6, 5, 30];

type Column = fn(&Row) -> &Vec<f64>;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Row {
    pub head: String,
    pub before: bool,
    pub bare: bool,
    pub name: String,
    pub times: Times,
    pub gaps: Vec<f64>,
    pub held: Option<f64>,
    pub outside: Vec<f64>,
    pub raw: Vec<[f64; 2]>,
    pub settles: Option<f64>,
    pub soon: f64,
    pub took: f64,
    pub right: Option<bool>,
    pub wrong: Vec<String>,
}

pub struct Book(File);

impl Book {
    pub fn open(path: &Path) -> Does<Self> {
        File::create(path).map(Self).map_err(why)
    }

    pub fn write(&mut self, row: &Row) {
        let line = serde_json::to_string(row).unwrap_or_default();
        if let Err(error) = writeln!(self.0, "{line}") {
            eprintln!("A row is not kept: {error}");
        }
    }
}

pub fn card() -> String {
    if no_card() {
        return "No graphics card, the processor draws".into();
    }
    let all = fs::read_dir("/proc/driver/nvidia/gpus")
        .into_iter()
        .flatten();
    let name = all.flatten().find_map(|own| {
        let told = fs::read_to_string(own.path().join("information")).ok()?;
        let line = told.lines().find_map(|line| line.strip_prefix("Model:"))?;
        Some(line.trim().to_owned())
    });
    let driver = fs::read_to_string("/sys/module/nvidia/version");
    match (name, driver) {
        (Some(name), Ok(driver)) => format!("{name}, driver {}", driver.trim()),
        (Some(name), _) => name,
        _ => "A graphics card that is not from NVIDIA".into(),
    }
}

pub fn cores() -> f64 {
    let all = thread::available_parallelism().map_or(1., |all| all.get() as f64);
    let own = fs::read_to_string("/proc/self/cgroup").unwrap_or_default();
    let own = own.lines().find_map(|line| line.strip_prefix("0::/"));
    let own = Path::new("/sys/fs/cgroup").join(own.unwrap_or_default());
    let limits = own.ancestors().filter_map(|own| {
        let told = fs::read_to_string(own.join("cpu.max")).ok()?;
        let (most, each) = told.trim().split_once(' ')?;
        Some(most.parse::<f64>().ok()? / each.parse::<f64>().ok()?)
    });
    limits.fold(all, f64::min)
}

fn at(times: &[f64], share: f64) -> f64 {
    let mut times = times.to_vec();
    times.sort_by(f64::total_cmp);
    let rank = (times.len() as f64 * share).ceil() as usize;
    times.get(rank.saturating_sub(1)).copied().unwrap_or(0.)
}

fn three(times: &[f64]) -> String {
    match times {
        [] => "-".into(),
        times => format!(
            "{:.0} {:.0} {:.0}",
            at(times, 0.5),
            at(times, 0.95),
            at(times, 1.)
        ),
    }
}

impl Row {
    fn graphics(&self) -> f64 {
        let chain = self.times.worst.iter().flat_map(|worst| &worst.chain);
        chain
            .filter(|part| part.part == CARD)
            .map(|part| part.ms)
            .sum()
    }

    fn over(&self) -> Vec<String> {
        let hand = if self.soon > STEADY { self.soon } else { HAND };
        let checks = [
            ("hand", &self.times.hand, hand),
            (
                "picture",
                &self.times.picture,
                self.soon.max(self.graphics()),
            ),
            ("gap", &self.gaps, GAP),
            ("stuck", &self.times.stuck, STUCK),
        ];
        let over = checks.into_iter().filter_map(|(name, times, limit)| {
            let count = times.iter().filter(|ms| **ms > limit).count();
            (count > 0).then(|| format!("{name} {count} of {}", times.len()))
        });
        let never = self.times.waits + self.times.lost;
        let never = (never > 0).then(|| format!("{never} never shown"));
        over.chain(never).collect()
    }

    pub fn titles() -> String {
        let titles = [
            "ms: middle, 95 %, most",
            "hand",
            "picture",
            "gap",
            "stuck",
            "outside",
            "rest",
            "right",
            "took",
            "longest part, and what is over the limit",
        ];
        cells(titles.map(String::from))
    }

    pub fn line(&self) -> String {
        let gap = self.gaps.iter().copied().reduce(f64::max);
        let over = self.over();
        let over = match over.as_slice() {
            [] => String::new(),
            over => format!("; over: {}", over.join(", ")),
        };
        cells([
            self.name.clone(),
            three(&self.times.hand),
            three(&self.times.picture),
            gap.map_or("-".into(), |ms| format!("{ms:.0}")),
            three(&self.times.stuck),
            three(&self.outside),
            self.settles.map_or("moves".into(), |ms| format!("{ms:.0}")),
            self.judged().into(),
            format!("{:.0} s", self.took),
            self.longest() + &self.drift().unwrap_or_default() + &over,
        ])
    }

    fn judged(&self) -> &'static str {
        match self.right {
            Some(true) => "yes",
            Some(false) => "NO",
            None if self.before => "-",
            None => "?",
        }
    }

    pub fn tell(&self) {
        println!("{}: right {}", self.name, self.judged());
        for wrong in &self.wrong {
            println!("{}: {wrong}", self.name);
        }
    }

    fn good(&self) -> bool {
        self.right == Some(true) && (self.bare || self.over().is_empty())
    }

    fn drift(&self) -> Option<String> {
        let mut all = self.times.touches.clone();
        let held = self
            .held
            .filter(|_| self.soon <= STEADY && all.len() > 20)?;
        all.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let late: Vec<_> = all.iter().map(|[from, to]| to - from).collect();
        let some = all.len() / 10;
        let [first, last] = [&late[..some], &late[all.len() - some..]].map(|own| at(own, 0.5));
        let shown = all.iter().filter(|[_, to]| *to <= held).count();
        Some(format!(
            "; {shown} of {} moves shown before the hand let go, {first:.0} late at first, {last:.0} at last",
            all.len()
        ))
    }

    fn longest(&self) -> String {
        let Some(worst) = &self.times.worst else {
            return String::new();
        };
        let part = worst.chain.iter().max_by(|a, b| a.ms.total_cmp(&b.ms));
        let ran = worst.ran.iter().max_by(|a, b| a.ms.total_cmp(&b.ms));
        let part = part.map(|part| format!("{} {:.0}", part.part, part.ms));
        let ran = ran
            .filter(|ran| ran.ms >= 5.)
            .map(|ran| format!("{} {:.0}", ran.node, ran.ms));
        part.into_iter().chain(ran).collect::<Vec<_>>().join(", ")
    }
}

fn cells(cells: [String; 10]) -> String {
    let cells = cells.iter().zip(WIDE);
    let cells = cells.map(|(cell, wide)| format!("{cell:wide$}"));
    cells.collect::<Vec<_>>().join(" ").trim_end().to_owned()
}

fn slower(own: &[&Row], other: &[&Row]) -> Option<String> {
    let each = |all: &[&Row], part: Column| -> Vec<f64> {
        let times = all
            .iter()
            .map(|own| part(own))
            .filter(|own| !own.is_empty());
        times.map(|own| at(own, 0.95)).collect()
    };
    let parts: [(&str, Column); 3] = [
        ("hand", |own| &own.times.hand),
        ("picture", |own| &own.times.picture),
        ("gap", |own| &own.gaps),
    ];
    let told = parts.into_iter().filter_map(|(name, part)| {
        let now = each(own, part).into_iter().reduce(f64::min)?;
        let before = each(other, part).into_iter().reduce(f64::max)?;
        (now > before * 1.15 && now > before + 8.)
            .then(|| format!("{name} {before:.0} -> {now:.0}"))
    });
    let told: Vec<_> = told.collect();
    (!told.is_empty()).then(|| told.join(", "))
}

pub fn whole(rows: &[Row]) -> bool {
    let sides = [false, true].map(|before| {
        let own = rows.iter().filter(|row| row.before == before);
        own.collect::<Vec<_>>()
    });
    for side in sides.iter().filter(|side| !side.is_empty()) {
        println!("\n{}", side[0].head);
        if side[0].bare {
            println!("Without a card the limits only tell where to look.");
        }
        println!("{}", Row::titles());
        for row in side {
            println!("{}", row.line());
        }
        for (row, wrong) in side
            .iter()
            .flat_map(|row| row.wrong.iter().map(move |wrong| (row, wrong)))
        {
            println!("{}: {wrong}", row.name);
        }
    }
    let [now, before] = &sides;
    let mut good = now.iter().all(|row| row.good());
    let mut names: Vec<_> = now.iter().map(|row| &row.name).collect();
    names.dedup();
    for name in names {
        let of = |all: &[&Row]| -> Vec<Row> {
            let own = all.iter().filter(|row| row.name == *name);
            own.map(|row| (*row).clone()).collect()
        };
        let [now, before] = [of(now), of(before)];
        let slower = slower(
            &now.iter().collect::<Vec<_>>(),
            &before.iter().collect::<Vec<_>>(),
        );
        if let Some(slower) = slower {
            println!("{name}: slower than before, {slower}");
            good = false;
        }
    }
    good
}

pub fn join(from: &Path) -> Does<bool> {
    let all = fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let mut books: Vec<_> = all
        .flatten()
        .map(|own| own.path())
        .filter(|own| own.extension().is_some_and(|kind| kind == "rows"))
        .filter_map(|own| Some((own.metadata().ok()?.modified().ok()?, own)))
        .collect();
    books.sort();
    let mut rows: Vec<Row> = vec![];
    for (_, book) in books {
        let text = fs::read_to_string(&book).map_err(why)?;
        let told = text
            .lines()
            .filter_map(|line| serde_json::from_str::<Row>(line).ok());
        let mut own: Vec<Row> = vec![];
        for row in told {
            let same = own.iter().position(|old| {
                (&old.name, old.before, old.took) == (&row.name, row.before, row.took)
            });
            match same {
                Some(at) => own[at] = row,
                None => own.push(row),
            }
        }
        rows.retain(|old| {
            let again = |new: &Row| new.name == old.name && new.before == old.before;
            !own.iter().any(again)
        });
        rows.extend(own);
    }
    let newest = |before: bool| {
        let own = rows.iter().rfind(|row| row.before == before);
        own.map(|row| row.head.clone())
    };
    let place = |head: &String| head.split_once(". ").map(|(_, place)| place.to_owned());
    let (now, before) = (newest(false), newest(true));
    let before = before.filter(|head| now.as_ref().is_none_or(|now| place(now) == place(head)));
    let heads = [now, before];
    let count = rows.len();
    rows.retain(|row| heads[usize::from(row.before)].as_ref() == Some(&row.head));
    if rows.len() < count {
        println!(
            "{} rows of another build, card or screen are left out.",
            count - rows.len()
        );
    }
    let place = |row: &Row| CASES.iter().position(|case| case.name == row.name);
    rows.sort_by_key(place);
    let good = whole(&rows);
    let missing = CASES.iter().filter(|case| {
        let done = |row: &Row| !row.before && row.name == case.name && row.right.is_some();
        !rows.iter().any(done)
    });
    let missing: Vec<_> = missing.map(|case| case.name).collect();
    if !missing.is_empty() {
        println!("Not finished, run them by name: {}", missing.join(" "));
    }
    Ok(good && missing.is_empty())
}
