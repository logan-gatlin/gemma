#[cfg(unix)]
mod desk;
#[cfg(unix)]
mod reader;

#[cfg(unix)]
fn main() {
    desk::serve();
}

#[cfg(not(unix))]
fn main() {}
