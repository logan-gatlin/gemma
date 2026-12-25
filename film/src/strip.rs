use crate::reader::Reader;
use std::{io::Write, path::Path, process::exit};

pub fn play(mut words: impl Iterator<Item = std::ffi::OsString>) -> ! {
    let path = words.next().unwrap_or_default();
    let mut side = || words.next()?.to_str()?.parse::<i32>().ok();
    let room = [side().unwrap_or(0), side().unwrap_or(0)];
    let _ = roll(Path::new(&path), room);
    exit(0)
}

fn roll(path: &Path, room: [i32; 2]) -> Result<(), String> {
    let mut reader = Reader::open(path)?;
    let mut out = std::io::stdout().lock();
    let mut say = |bytes: &[u8]| {
        let said = out.write_all(bytes).and_then(|()| out.flush());
        said.map_err(|error| error.to_string())
    };
    say(&(1. / reader.facts.rate).to_le_bytes())?;
    let mut bytes = vec![];
    loop {
        while let Some((.., picture)) = reader.next() {
            reader.shrink(&picture, room, &mut bytes)?;
            say(&bytes)?;
        }
        reader.seek(0.)?;
    }
}
