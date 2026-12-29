mod desk;
mod reader;
mod strip;

fn main() {
    let mut words = std::env::args_os().skip(1);
    match words.next() {
        Some(word) if word == "video" => {
            reader::video::play(words);
        }
        Some(word) if word == "strip" => strip::play(words, strip::roll),
        Some(word) if word == "still" => strip::play(words, strip::still),
        Some(ring) => desk::serve(ring.as_ref()),
        None => {}
    }
}
