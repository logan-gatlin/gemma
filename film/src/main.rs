mod ase;
mod desk;
mod reader;
mod strip;

fn main() {
    let mut words = std::env::args_os().skip(1);
    match words.next() {
        Some(word) if word == "identify" => {
            let path = words.next().unwrap_or_default();
            if let Some(kind) = reader::identify(path.as_ref()) {
                println!("{kind}");
            }
        }
        Some(word) if word == "image" => reader::still::play(words),
        Some(word) if word == "video" => {
            reader::video::play(words);
        }
        Some(word) if word == "strip" => strip::play(words, strip::roll),
        Some(word) if word == "still" => strip::play(words, strip::still),
        Some(ring) => desk::serve(ring.as_ref()),
        None => {}
    }
}
