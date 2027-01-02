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
    if let Some(image) = crate::ase::first(path) {
        let (w, h, pixels) = image?;
        let scale = (f64::from(width) / f64::from(w))
            .min(f64::from(height) / f64::from(h))
            .min(1.);
        let [x, y] = [w, h].map(|side| (f64::from(side) * scale).round().max(1.) as u32);
        for side in [x, y, 0] {
            say(&side.to_le_bytes())?;
        }
        return say(&sample(&pixels, w, h, x, y));
    }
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

fn sample(pixels: &[u8], w: u32, h: u32, width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity((width * height * 4) as usize);
    let source = pixels.as_chunks::<4>().0;
    for y in 0..height {
        for x in 0..width {
            let [r, g, b, a] = source[((y * h / height) * w + x * w / width) as usize];
            bytes.extend([b, g, r, a]);
        }
    }
    bytes
}

pub fn roll(path: &Path, room: [i32; 2], from: f64) -> Result<(), String> {
    if let Some(sprite) = crate::ase::Sprite::open(path) {
        let sprite = sprite?;
        if !room.iter().all(|s| (1..=8192).contains(s)) {
            return Err("Invalid preview size.".into());
        }
        let pace = 1. / sprite.rate();
        say(&pace.to_le_bytes())?;
        let mut at = from % sprite.seconds();
        loop {
            let image = sprite.draw(sprite.at(at).0)?;
            say(&sample(
                &image,
                sprite.width as u32,
                sprite.height as u32,
                room[0] as u32,
                room[1] as u32,
            ))?;
            at = (at + pace) % sprite.seconds();
        }
    }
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
