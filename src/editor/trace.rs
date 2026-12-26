use gemma_shared::Real as _;
use std::{
    fmt,
    path::{Path, PathBuf},
};

const FRAME: &str = "\n    at ";

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub file: PathBuf,
    pub line: usize,
    pub column: usize,
}

impl Place {
    fn read(frame: &str) -> Option<Self> {
        let called = frame.strip_suffix(')');
        let called = called.and_then(|frame| frame.split_once(" ("));
        let place = called.map_or(frame, |(_, place)| place);
        let place = place.strip_prefix("async ").unwrap_or(place);
        let (place, column) = place.rsplit_once(':')?;
        let (file, line) = place.rsplit_once(':')?;
        file.contains(['/', '\\']).then_some(Self {
            file: file.into(),
            line: line.parse().ok()?,
            column: column.parse().ok()?,
        })
    }

    pub fn is_in(&self, file: &Path) -> bool {
        let real = |file: &Path| file.real().ok();
        self.file == file || real(file).is_some_and(|file| real(&self.file) == Some(file))
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.file.file_name().unwrap_or_default();
        write!(f, "{}, line {}", name.display(), self.line)
    }
}

pub fn message(trace: &str) -> &str {
    trace.split_once(FRAME).map_or(trace, |(said, _)| said)
}

pub fn places(trace: &str) -> impl Iterator<Item = Place> {
    trace.split(FRAME).skip(1).filter_map(Place::read)
}

pub fn place(trace: &str, home: &Path) -> Option<Place> {
    let own = places(trace).find(|place| place.file.starts_with(home));
    own.or_else(|| places(trace).next())
}

pub fn brief(trace: &str, home: &Path) -> String {
    match place(trace, home) {
        Some(place) => format!("{} ({place})", message(trace)),
        None => message(trace).to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trace_tells_what_went_wrong_and_where() {
        let trace = "a is not defined\nin two lines\n    at helper (/core/index.js:3:9)\n    \
            at async execute (/my files (old)/nodes/a.js:12:5)\n    at C:\\b\\c.js:1:2\n    at x (native)";
        assert_eq!(message(trace), "a is not defined\nin two lines");
        let shown: Vec<_> = places(trace).map(|place| place.to_string()).collect();
        assert_eq!(shown[..2], ["index.js, line 3", "a.js, line 12"]);
        assert_eq!(shown.len(), 3);
        let own = place(trace, Path::new("/my files (old)")).unwrap();
        assert_eq!((own.line, own.column), (12, 5));
        assert!(own.is_in(Path::new("/my files (old)/nodes/a.js")));
        assert_eq!(place(trace, Path::new("/else")).unwrap().line, 3);
        let home = Path::new("/core");
        let told = "a is not defined\nin two lines (index.js, line 3)";
        assert_eq!(brief(trace, home), told);
        assert_eq!(brief("Stopped", home), "Stopped");
        assert_eq!(place("Stopped", Path::new("/")), None);
    }
}
