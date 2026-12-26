use std::{
    io,
    path::{Path, PathBuf},
};

pub trait Real {
    fn real(&self) -> io::Result<PathBuf>;
}

impl Real for Path {
    fn real(&self) -> io::Result<PathBuf> {
        dunce::canonicalize(self)
    }
}
