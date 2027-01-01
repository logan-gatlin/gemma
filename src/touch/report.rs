use super::{
    record::{MISSED, file, open, seconds},
    story::{Kind, Slow},
    table::{Fault, Table},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, SystemTime},
};

const USAGE: &str = "\
List what was slow in Gemma on this computer, the worst first.

  gemma slow [OPTIONS]      every kind of slowness
  gemma slow N [OPTIONS]    everything about one of them

  --since TIME  only what happened in this time: 30m, 5h or 2d
  --to FOLDER   copy the project as it was at number N into this folder
  --wait        end when something is slow that --wait has not told yet, or got much worse
  --json        print JSON";

const WORSE: f64 = 1.5;
const LOOK: Duration = Duration::from_secs(1);
const STILL: Duration = Duration::from_secs(40);
const ENOUGH: usize = 3;
const LATEST: usize = 5;

#[derive(Default)]
struct Options {
    number: Option<i64>,
    since: Option<i64>,
    to: Option<PathBuf>,
    wait: bool,
    json: bool,
    help: bool,
}

fn ago(text: &str) -> Option<i64> {
    let (number, unit) = text.split_at_checked(text.len().checked_sub(1)?)?;
    let unit = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 24 * 3600,
        _ => return None,
    };
    number.parse::<i64>().ok()?.checked_mul(unit)
}

impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--json" => options.json = true,
                "--wait" => options.wait = true,
                "--help" | "-h" => options.help = true,
                "--to" => options.to = Some(args.next().ok_or("--to needs a folder.")?.into()),
                "--since" => {
                    let time = args.next().and_then(|text| ago(&text));
                    let time = time.ok_or("--since needs a time like 30m, 5h or 2d.")?;
                    options.since = Some(seconds(SystemTime::now()) - time);
                }
                word => {
                    let number = word
                        .parse()
                        .map_err(|_| format!("Unknown option {word}."))?;
                    options.number = Some(number);
                }
            }
        }
        Ok(options)
    }
}

#[derive(Clone, Serialize)]
pub struct Group {
    number: i64,
    kind: Kind,
    said: String,
    node: String,
    longest_part: String,
    pub times: i64,
    touches: i64,
    pub worst_ms: f64,
    pub usual_ms: f64,
    until_the_screen: Option<bool>,
    since_version: String,
    last_version: String,
    last: i64,
}

fn middle(sorted: &[f64]) -> f64 {
    sorted.get(sorted.len() / 2).copied().unwrap_or_default()
}

pub fn groups(db: &Table, since: i64) -> Result<Vec<Group>, Fault> {
    let mut times: HashMap<i64, Vec<f64>> = HashMap::new();
    let all = "SELECT whose, ms FROM entries WHERE at >= ?1 ORDER BY whose, ms";
    for row in db.run(all, &[since.into()])? {
        times.entry(row[0].whole()).or_default().push(row[1].real());
    }
    let rows = db.run(
        "SELECT g.id, g.action, g.node, g.part, g.kind, sum(e.times), min(e.lit),
            (SELECT version FROM entries WHERE whose = g.id ORDER BY id LIMIT 1),
            (SELECT version FROM entries WHERE whose = g.id ORDER BY id DESC LIMIT 1),
            (SELECT at FROM entries WHERE whose = g.id ORDER BY id DESC LIMIT 1),
            (SELECT body FROM entries WHERE whose = g.id AND body IS NOT NULL
                ORDER BY ms DESC, id LIMIT 1)
        FROM groups g JOIN entries e ON e.whose = g.id WHERE e.at >= ?1
        GROUP BY g.id ORDER BY max(e.ms) DESC, g.id DESC",
        &[since.into()],
    )?;
    let groups = rows.iter().map(|row| {
        let text = |at: usize| row[at].text().unwrap_or_default().to_owned();
        let body = row[10]
            .text()
            .and_then(|body| serde_json::from_str(body).ok());
        let body: Value = body.unwrap_or_default();
        let number = row[0].whole();
        let times = times.get(&number).map_or(&[][..], Vec::as_slice);
        Group {
            number,
            kind: serde_json::from_value(json!(text(4))).unwrap_or_default(),
            said: body["said"].as_str().map_or_else(|| text(1), str::to_owned),
            node: text(2),
            longest_part: text(3),
            times: times.len() as i64,
            touches: row[5].whole(),
            worst_ms: times.last().copied().unwrap_or_default(),
            usual_ms: middle(times),
            until_the_screen: (row[6].whole() < 2).then(|| row[6].whole() == 1),
            since_version: text(7),
            last_version: text(8),
            last: row[9].whole(),
        }
    });
    Ok(groups.collect())
}

fn time(at: i64) -> String {
    let passed = (seconds(SystemTime::now()) - at).max(0);
    match passed {
        0..60 => format!("{passed} s ago"),
        60..3600 => format!("{} min ago", passed / 60),
        3600..86400 => format!("{} h ago", passed / 3600),
        _ => format!("{} days ago", passed / 86400),
    }
}

fn print(groups: &[Group], missed: i64, json: bool) {
    if missed > 0 {
        let line = format!("{missed} more could not be written down.");
        if json {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(groups).unwrap());
        return;
    }
    if groups.is_empty() {
        println!("Nothing was slow.");
        return;
    }
    let of = |kind| groups.iter().filter(move |group| group.kind == kind);
    let lit: Vec<_> = groups.iter().filter_map(|g| g.until_the_screen).collect();
    if lit.contains(&true) {
        println!("The times run until the screen showed the picture.");
    }
    if lit.contains(&false) {
        println!(
            "{} run until Gemma handed the picture over. The screen shows it one or two
pictures later, which is 15 to 35 ms more at 60 pictures a second.",
            if lit.contains(&true) {
                "Some"
            } else {
                "The times"
            }
        );
    }
    for (kind, head) in [(Kind::Use, "In use"), (Kind::Start, "Starting and opening")] {
        if of(kind).next().is_none() {
            continue;
        }
        println!(
            "\n{head}\n{:>5}{:>10}{:>10}{:>7}  since    last         what",
            "", "worst", "usual", "times"
        );
        for group in of(kind) {
            println!(
                "{:>5}{:>7.0} ms{:>7.0} ms{:>7}  {:<7}  {:<11}  {}, most of it {}",
                group.number,
                group.worst_ms,
                group.usual_ms,
                group.times,
                group.since_version,
                time(group.last),
                group.said,
                group.longest_part
            );
        }
    }
    if of(Kind::Lost).next().is_some() {
        println!(
            "\nNo picture came\n{:>5}{:>7}  since    last         what",
            "", "times"
        );
    }
    for group in of(Kind::Lost) {
        println!(
            "{:>5}{:>7}  {:<7}  {:<11}  {}, last seen in {}",
            group.number,
            group.times,
            group.since_version,
            time(group.last),
            group.said,
            group.longest_part
        );
    }
}

fn missed(db: &Table) -> Result<i64, Fault> {
    let found = db.run("SELECT number FROM notes WHERE name = ?1", &[MISSED.into()])?;
    Ok(found.first().map_or(0, |row| row[0].whole()))
}

struct Entry {
    id: i64,
    told: bool,
    open: bool,
    version: String,
    ms: f64,
}

fn usual<'a>(entries: impl Iterator<Item = &'a Entry>) -> Option<f64> {
    let mut times: Vec<_> = entries.map(|entry| entry.ms).collect();
    times.sort_by(f64::total_cmp);
    (times.len() >= ENOUGH).then(|| middle(&times))
}

fn levels(entries: &[Entry]) -> Option<(f64, f64)> {
    let version = &entries.first()?.version;
    let own = || entries.iter().filter(|entry| entry.version == *version);
    let other = entries.iter().find(|entry| entry.version != *version);
    let old = other.and_then(|other| {
        usual(
            entries
                .iter()
                .filter(|entry| entry.version == other.version),
        )
    });
    Some((
        usual(own().take(LATEST))?,
        old.or_else(|| usual(own().skip(LATEST)))?,
    ))
}

pub fn news(
    db: &Table,
    since: i64,
    open: &mut HashMap<i64, (f64, i64, Instant)>,
) -> Result<Vec<Group>, Fault> {
    db.together(|| {
        let fresh = "SELECT DISTINCT whose FROM entries WHERE told = 0 AND at >= ?1";
        let mut tell = HashSet::new();
        for row in db.run(fresh, &[since.into()])? {
            let whose = row[0].whole();
            let all = "SELECT id, told, open, version, ms, times FROM entries
                WHERE whose = ?1 ORDER BY id DESC";
            let rows = db.run(all, &[whose.into()])?;
            let mut entries: Vec<_> = rows
                .iter()
                .map(|row| {
                    let (id, ms, times) = (row[0].whole(), row[4].real(), row[5].whole());
                    let mut goes_on = row[2].whole() == 1;
                    if goes_on {
                        let seen = open.entry(id).or_insert((ms, times, Instant::now()));
                        if (seen.0, seen.1) != (ms, times) {
                            *seen = (ms, times, Instant::now());
                        }
                        goes_on = seen.2.elapsed() < STILL;
                    }
                    Entry {
                        id,
                        told: row[1].whole() == 1,
                        open: goes_on,
                        version: row[3].text().unwrap_or_default().to_owned(),
                        ms,
                    }
                })
                .collect();
            if entries.iter().any(|entry| entry.told) {
                entries.retain(|entry| !entry.open);
                if let Some((now, before)) = levels(&entries) {
                    let version = &*entries[0].version;
                    let old = "SELECT ms FROM worse WHERE whose = ?1 AND version = ?2";
                    let old = db.run(old, &[whose.into(), version.into()])?;
                    let old = old.first().map_or(0., |row| row[0].real());
                    if now > WORSE * before.max(old) {
                        let keep = "INSERT OR REPLACE INTO worse VALUES (?1, ?2, ?3)";
                        db.run(keep, &[whose.into(), version.into(), now.into()])?;
                        tell.insert(whose);
                    }
                }
            } else {
                tell.insert(whose);
            }
            for entry in entries.iter().filter(|entry| !entry.told) {
                let mark = "UPDATE entries SET told = 1 WHERE id = ?1 AND at >= ?2";
                db.run(mark, &[entry.id.into(), since.into()])?;
            }
        }
        let mut groups = groups(db, since)?;
        groups.retain(|group| tell.contains(&group.number));
        Ok(groups)
    })
}

fn wait(file: &Path, options: &Options) -> Result<(), String> {
    let mut open_ones = HashMap::new();
    let mut said = false;
    loop {
        let found = open(file).and_then(|db| {
            let found = news(&db, options.since.unwrap_or(0), &mut open_ones)?;
            Ok((found, missed(&db)?))
        });
        match found {
            Ok((found, missed)) if !found.is_empty() => {
                print(&found, missed, options.json);
                return Ok(());
            }
            Err(fault) if !said => {
                said = true;
                eprintln!("gemma slow: {fault}. It tries again.");
            }
            _ => {}
        }
        thread::sleep(LOOK);
    }
}

fn copy(db: &Table, hash: &str, folder: &Path) -> Result<(), String> {
    let found = db.run("SELECT files FROM states WHERE hash = ?1", &[hash.into()])?;
    let packed = found.first().map_or(&[][..], |row| row[0].bytes());
    let text = zstd::decode_all(packed).map_err(|e| e.to_string())?;
    let files: BTreeMap<PathBuf, String> =
        serde_json::from_slice(&text).map_err(|e| e.to_string())?;
    if fs::read_dir(folder).is_ok_and(|mut files| files.next().is_some()) {
        return Err(format!("{} is not empty.", folder.display()));
    }
    for (path, text) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap_or(folder)).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn show(db: &Table, number: i64, options: &Options) -> Result<(), String> {
    let found = db.run(
        "SELECT at, version, times, body, state FROM entries
        WHERE whose = ?1 AND body IS NOT NULL ORDER BY ms DESC, id LIMIT 1",
        &[number.into()],
    )?;
    let Some([at, version, times, body, state]) = found.first().map(Vec::as_slice) else {
        return Err("There is no such number. Try gemma slow.".into());
    };
    let (at, times) = (at.whole(), times.whole());
    let version = version.text().unwrap_or_default();
    let body = body.text().unwrap_or_default();
    let mut body: Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let wish = state.text().zip(options.to.as_deref());
    let copied = wish
        .map(|(hash, folder)| copy(db, hash, folder).map(|()| folder))
        .transpose();
    if options.json {
        body["at"] = json!(at);
        body["version"] = json!(version);
        body["touches"] = json!(times);
        body["project"] = json!(copied.as_ref().ok().copied().flatten());
        println!("{}", serde_json::to_string_pretty(&body).unwrap());
        return copied.map(drop);
    }
    let slow: Slow = serde_json::from_value(body["slow"].clone()).map_err(|e| e.to_string())?;
    let said = body["said"].as_str().unwrap_or_default();
    println!(
        "{said}\n{}, version {version}, {times} slow in a row",
        time(at)
    );
    let number = |name: &str, ms: Option<f64>| {
        if let Some(ms) = ms {
            println!("{ms:>9.1} ms  {name}");
        }
    };
    if slow.kind == Kind::Lost {
        println!("No picture came.");
    }
    number("from hand to the thing under it", slow.hand);
    let until = if slow.lit {
        "from hand to the picture on the screen"
    } else {
        "from hand to the picture handed over"
    };
    number(until, slow.picture);
    number("from its beginning to its end", slow.whole);
    if !slow.finished && slow.kind != Kind::Lost {
        println!("It had not ended when this was written.");
    }
    println!("\nWhere the time went");
    let mut chain = slow.chain;
    chain.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    for part in &chain {
        println!("{:>9.1} ms  {}, {} times", part.ms, part.part, part.times);
    }
    if !slow.ran.is_empty() {
        println!("\nNodes that ran");
    }
    for (ran, more) in slow
        .ran
        .iter()
        .zip(body["slow"]["ran"].as_array().into_iter().flatten())
    {
        let title = more["title"].as_str().unwrap_or(&ran.node);
        println!(
            "{:>9.1} ms  {} {title}, {} times",
            ran.ms, ran.stage, ran.times
        );
    }
    println!("\nJust before, the latest first");
    for did in body["before"].as_array().into_iter().flatten() {
        let text = |key: &str| did[key].as_str().unwrap_or_default().to_owned();
        let ms = did["ms"].as_f64().unwrap_or_default();
        println!("{ms:>9.1} ms  {} {}", text("did"), text("node"));
    }
    println!("\nWhat else went on, and the project");
    println!("  percent of the whole processor: {}", body["load"]);
    for (name, fact) in body["scene"].as_object().into_iter().flatten() {
        match fact.as_array() {
            Some(list) if list.iter().any(Value::is_object) => {
                println!("  {name}:");
                list.iter().for_each(|one| println!("    {one}"));
            }
            _ => println!("  {name}: {fact}"),
        }
    }
    match copied? {
        Some(folder) => println!("The project as it was: {}", folder.display()),
        None if options.to.is_some() => {
            return Err("Its project is no longer in the record.".into());
        }
        None => {}
    }
    Ok(())
}

pub fn command(args: impl Iterator<Item = String>) -> i32 {
    let run = || -> Result<(), String> {
        let options = Options::parse(args)?;
        if options.help {
            println!("{USAGE}");
            return Ok(());
        }
        let file = file().ok_or("There is no folder for the record.")?;
        if !file.exists() && !options.wait {
            print(&[], 0, options.json);
            return Ok(());
        }
        if options.wait {
            return wait(&file, &options);
        }
        let db = open(&file)?;
        if let Some(number) = options.number {
            return show(&db, number, &options);
        }
        let groups = groups(&db, options.since.unwrap_or(0))?;
        print(&groups, missed(&db)?, options.json);
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("gemma slow: {error}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_tells_once_and_goes_by_the_usual_time() {
        let folder = tempfile::tempdir().unwrap();
        let db = open(&folder.path().join("slow.db")).unwrap();
        db.run(
            "INSERT INTO groups VALUES (1, 'use', 'turned', 'a', 'x')",
            &[],
        )
        .unwrap();
        let add = |version: &str, at: i64, ms: f64| {
            db.run(
                "INSERT INTO entries (whose, at, version, ms, times, lit, open)
                VALUES (1, ?1, ?2, ?3, 1, 0, 0)",
                &[at.into(), version.into(), ms.into()],
            )
            .unwrap();
        };
        let told = |since| news(&db, since, &mut HashMap::new()).unwrap().len();
        add("1", 50, 200.);
        assert_eq!([told(60), told(0), told(0)], [0, 1, 0]);
        add("1", 40, 210.);
        add("1", 30, 190.);
        add("2", 20, 5000.);
        assert_eq!(told(0), 0);
        add("2", 10, 200.);
        add("2", 10, 210.);
        assert_eq!(told(0), 0);
        for _ in 0..5 {
            add("3", 10, 400.);
        }
        assert_eq!([told(0), told(0)], [1, 0]);
        add("3", 10, 420.);
        assert_eq!(told(0), 0);
    }
}
