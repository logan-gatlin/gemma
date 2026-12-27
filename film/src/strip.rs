use crate::reader::Reader;
use std::{io::Write, path::Path, process::exit, time::Duration};

const PATIENCE: Duration = Duration::from_secs(20);

type Show = fn(&Path, [i32; 2], f64) -> Result<(), String>;

pub fn play(mut words: impl Iterator<Item = std::ffi::OsString>, show: Show) -> ! {
    let path = words.next().unwrap_or_default();
    let mut side = || words.next()?.to_str()?.parse::<i32>().ok();
    let room = [side().unwrap_or(0), side().unwrap_or(0)];
    let from = words.next().and_then(|from| from.to_str()?.parse().ok());
    let shown = show(Path::new(&path), room, from.unwrap_or(0.));
    exit(i32::from(shown.is_err()))
}

fn say(bytes: &[u8]) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    let said = out.write_all(bytes).and_then(|()| out.flush());
    said.map_err(|error| error.to_string())
}

pub fn still(path: &Path, [width, height]: [i32; 2], _: f64) -> Result<(), String> {
    std::thread::spawn(|| {
        std::thread::sleep(PATIENCE);
        exit(1)
    });
    let (mut reader, first) = Reader::open(path)?;
    let picture = first.or_else(|| Some(reader.next()?.2));
    let picture = picture.ok_or("This film has no pictures.")?;
    let facts = &reader.facts;
    let turn = facts.turn;
    let room = match turn % 2 {
        0 => [width, height],
        _ => [height, width],
    };
    let whole = [facts.width as f64 * facts.aspect, facts.height as f64];
    let scale = (f64::from(room[0]) / whole[0]).min(f64::from(room[1]) / whole[1]);
    let size = whole.map(|side| (side * scale.min(1.)).round().max(1.) as i32);
    let mut bytes = vec![];
    reader.shrink(&picture, size, &mut bytes)?;
    for number in [size[0], size[1], turn] {
        say(&number.to_le_bytes())?;
    }
    say(&bytes)
}

pub fn roll(path: &Path, room: [i32; 2], from: f64) -> Result<(), String> {
    let (mut reader, _) = Reader::open(path)?;
    reader.call_card();
    let seconds = reader.facts.seconds;
    let pace = 1. / reader.facts.rate;
    let mut from = if seconds > 0. { from % seconds } else { 0. };
    reader.seek(from)?;
    say(&pace.to_le_bytes())?;
    let mut bytes = vec![];
    loop {
        while let Some((_, to, picture)) = reader.next() {
            if from > 0. && to <= from + pace / 2. {
                continue;
            }
            from = 0.;
            match reader.shrink(&picture, room, &mut bytes) {
                Err(_) if reader.leave_card() => break,
                shrunk => shrunk?,
            }
            say(&bytes)?;
        }
        reader.seek(0.)?;
    }
}
