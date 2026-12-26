use std::sync::{Mutex, PoisonError};

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

enum Eye {
    Shut,
    Open,
    Seen(Picture),
}

static EYE: Mutex<Eye> = Mutex::new(Eye::Shut);

fn turn(eye: Eye) -> Eye {
    let mut own = EYE.lock().unwrap_or_else(PoisonError::into_inner);
    std::mem::replace(&mut own, eye)
}

pub fn look() {
    turn(Eye::Open);
}

pub fn seen() -> Option<Picture> {
    match turn(Eye::Shut) {
        Eye::Seen(picture) => Some(picture),
        other => {
            turn(other);
            None
        }
    }
}

pub(crate) fn looks() -> bool {
    matches!(
        *EYE.lock().unwrap_or_else(PoisonError::into_inner),
        Eye::Open
    )
}

pub(crate) fn see(picture: Picture) {
    turn(Eye::Seen(picture));
}
