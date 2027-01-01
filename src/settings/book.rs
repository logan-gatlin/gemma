use super::{USUAL, Values, find, keys::Keys};
use crate::editor::{blank, plain};
use gemma_shared::{Real as _, Stamp, system};
use serde_json::{Map, Value};
use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::atomic::Ordering::Relaxed,
    time::{Duration, Instant},
};

pub type Words = Map<String, Value>;

pub struct Book {
    place: Option<PathBuf>,
    stamp: Option<Stamp>,
    file: Words,
    due: Words,
    writes: bool,
    pub values: Values,
    pub keys: Keys,
    unreadable: Option<String>,
    unsaved: Option<(String, Instant)>,
}

const AGAIN: Duration = Duration::from_secs(4);

pub fn place() -> Option<PathBuf> {
    let folder = dirs::config_dir().filter(|_| !cfg!(test) && !USUAL.load(Relaxed))?;
    Some(folder.join("gemma").join("settings.json"))
}

pub fn read(place: &Path) -> Result<Words, String> {
    let bytes = match fs::read(place) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Words::new()),
        bytes => bytes.map_err(|error| format!("The settings can't be read. {error}"))?,
    };
    if bytes.trim_ascii().is_empty() {
        return Ok(Words::new());
    }
    serde_json::from_slice(&bytes).map_err(|error| {
        let (line, column) = (error.line(), error.column());
        format!("The file with the settings has a mistake in line {line} at letter {column}.")
    })
}

fn put(words: &mut Words, change: &Words) {
    for (key, value) in change {
        let usual = find(key)
            .is_some_and(|setting| setting.reads(value).as_ref() == Some(&setting.factory()));
        if value.is_null() || usual {
            words.shift_remove(key);
        } else {
            words.insert(key.clone(), value.clone());
        }
    }
}

pub fn write(place: &Path, due: &Words) -> Result<(Option<Stamp>, Words), String> {
    let failure = |error| format!("The settings can't be saved. {}", plain(error));
    let folder = place.parent().unwrap_or(place);
    fs::create_dir_all(folder).map_err(failure)?;
    let alone = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(".settings.lock"))
        .map_err(failure)?;
    alone.lock().map_err(failure)?;
    let old = read(place)?;
    let mut new = old.clone();
    put(&mut new, due);
    if new != old {
        let real = place.real().unwrap_or_else(|_| place.to_owned());
        let mut file = blank(real.parent().unwrap_or(&real)).map_err(failure)?;
        let text = serde_json::to_vec_pretty(&new).map_err(|error| failure(error.into()))?;
        file.write_all(&text).map_err(failure)?;
        file.write_all(b"\n").map_err(failure)?;
        system::persist(file, &real).map_err(|lost| failure(lost.error))?;
    }
    Ok((Stamp::of(place), new))
}

impl Book {
    pub fn open(place: Option<PathBuf>) -> Self {
        let mut book = Self {
            values: Values::of(&Words::new()),
            keys: Keys::of(&Words::new()),
            place,
            stamp: None,
            file: Words::new(),
            due: Words::new(),
            writes: false,
            unreadable: None,
            unsaved: None,
        };
        if let Some(place) = book.place.clone() {
            let stamp = Stamp::of(&place);
            book.learn(stamp, read(&place));
        }
        book
    }

    pub fn now(&self) -> Words {
        let mut now = self.file.clone();
        put(&mut now, &self.due);
        now
    }

    fn settle(&mut self) {
        let now = self.now();
        (self.values, self.keys) = (Values::of(&now), Keys::of(&now));
    }

    pub fn strange(&self) -> Vec<String> {
        let now = self.now().into_iter();
        let strange =
            now.filter(|(key, value)| find(key).is_none_or(|own| own.reads(value).is_none()));
        strange.map(|(key, _)| key).collect()
    }

    pub fn knows(&self, stamp: Option<&Stamp>) -> bool {
        self.stamp.as_ref() == stamp
    }

    pub fn learn(&mut self, stamp: Option<Stamp>, file: Result<Words, String>) -> bool {
        self.stamp = stamp;
        let before = (self.now(), self.unreadable.take());
        match file {
            Ok(file) => self.file = file,
            Err(trouble) => self.unreadable = Some(trouble),
        }
        self.settle();
        before != (self.now(), self.unreadable.clone())
    }

    pub fn trouble(&self) -> Option<&String> {
        let unsaved = self.unsaved.as_ref().map(|(trouble, _)| trouble);
        self.unreadable.as_ref().or(unsaved)
    }

    pub fn waits(&self) -> bool {
        let lately = |(_, since): &(String, Instant)| since.elapsed() < AGAIN;
        self.unsaved.as_ref().is_some_and(lately)
    }

    pub fn change(&mut self, words: Words) {
        self.due.extend(words);
        self.settle();
    }

    pub fn begins(&mut self) -> bool {
        let begins = self.place.is_some()
            && self.unreadable.is_none()
            && !self.due.is_empty()
            && !self.writes;
        self.writes |= begins;
        begins
    }

    pub fn due(&mut self) -> Option<(PathBuf, Words)> {
        let place = self.place.clone().filter(|_| !self.due.is_empty());
        self.writes = place.is_some();
        Some((place?, self.due.clone()))
    }

    pub fn busy(&self) -> bool {
        self.writes
    }

    pub fn wrote(&mut self, due: &Words, done: Result<(Option<Stamp>, Words), String>) -> bool {
        self.writes = done.is_ok();
        match done {
            Ok((stamp, file)) => {
                self.due.retain(|key, value| due.get(key) != Some(value));
                self.learn(stamp, Ok(file));
                self.unsaved = None;
            }
            Err(trouble) => self.unsaved = Some((trouble, Instant::now())),
        }
        self.writes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn book(place: &Path) -> Book {
        Book::open(Some(place.to_owned()))
    }

    fn words(value: Value) -> Words {
        serde_json::from_value(value).unwrap()
    }

    fn save(book: &mut Book) -> bool {
        assert!(book.begins());
        let (place, due) = book.due().unwrap();
        let done = write(&place, &due);
        book.wrote(&due, done) && book.due().is_none()
    }

    fn text(place: &Path) -> Value {
        serde_json::from_slice(&fs::read(place).unwrap()).unwrap()
    }

    #[test]
    fn a_broken_value_falls_back_alone_and_stays_in_the_file() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let place = folder.path().join("settings.json");
        fs::write(
            &place,
            r#"{"font_size": 99, "wrap_lines": true, "scroll_wheel": "Spins", "mine": [1]}"#,
        )
        .unwrap();
        let mut book = book(&place);
        assert!(book.values.wrap_lines);
        assert_eq!(book.values.font_size, 15.);
        assert_eq!(book.values.scroll_wheel, crate::settings::Scroll::Zoom);
        assert_eq!(book.strange(), ["font_size", "scroll_wheel", "mine"]);
        book.change(words(json!({"play_on_open": false})));
        assert!(save(&mut book));
        assert_eq!(
            text(&place),
            json!({"font_size": 99, "wrap_lines": true, "scroll_wheel": "Spins", "mine": [1], "play_on_open": false})
        );
    }

    #[test]
    fn two_windows_lose_nothing_and_only_what_differs_is_kept() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let place = folder.path().join("own").join("settings.json");
        let (mut one, mut two) = (book(&place), book(&place));
        one.change(words(json!({"font_size": 18})));
        assert!(save(&mut one));
        two.change(words(json!({"wrap_lines": true})));
        assert!(save(&mut two));
        assert_eq!(text(&place), json!({"font_size": 18, "wrap_lines": true}));
        assert_eq!(two.values.font_size, 18.);
        two.change(words(json!({"font_size": 15})));
        assert!(save(&mut two));
        assert_eq!(text(&place), json!({"wrap_lines": true}));
    }

    #[test]
    fn a_change_that_could_not_be_saved_is_saved_with_the_next() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let place = folder.path().join("own").join("settings.json");
        let hurdle = folder.path().join("own").join(".settings.lock");
        fs::create_dir_all(&hurdle).unwrap();
        let mut book = book(&place);
        book.change(words(json!({"font_size": 18})));
        assert!(!save(&mut book));
        assert!(book.trouble().is_some() && book.waits() && !book.busy());
        fs::remove_dir(&hurdle).unwrap();
        book.change(words(json!({"wrap_lines": true})));
        assert!(save(&mut book));
        assert!(book.trouble().is_none());
        assert_eq!(text(&place), json!({"font_size": 18, "wrap_lines": true}));
    }

    #[test]
    fn an_unreadable_file_is_left_alone_until_it_is_repaired() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let place = folder.path().join("settings.json");
        fs::write(&place, r#"{"wrap_lines": true"#).unwrap();
        let mut book = book(&place);
        assert!(book.trouble().is_some());
        book.change(words(json!({"font_size": 20})));
        assert!(!book.begins());
        assert_eq!(book.values.font_size, 20.);
        fs::write(&place, r#"{"wrap_lines": true}"#).unwrap();
        assert!(book.learn(Stamp::of(&place), read(&place)));
        assert!(save(&mut book));
        assert_eq!(text(&place), json!({"wrap_lines": true, "font_size": 20}));
    }
}
