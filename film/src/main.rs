#[cfg(unix)]
mod desk;
#[cfg(unix)]
mod reader;
#[cfg(unix)]
mod strip;

#[cfg(unix)]
fn main() {
    let mut words = std::env::args_os().skip(1);
    match words.next() {
        Some(word) if word == "strip" => strip::play(words, strip::roll),
        Some(word) if word == "still" => strip::play(words, strip::still),
        _ => desk::serve(),
    }
}

#[cfg(not(unix))]
fn main() {}
