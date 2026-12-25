use std::path::{Component, Path, PathBuf, is_separator};

const LONGEST: f64 = 24. * 3600.;

fn plain(text: &str) -> String {
    let text = text.trim().trim_matches(['"', '\'']);
    let Some(address) = text.strip_prefix("file://") else {
        return text.into();
    };
    let mut parts = address.split('%');
    let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        let code = part.get(..2).and_then(|n| u8::from_str_radix(n, 16).ok());
        bytes.push(code.unwrap_or(b'%'));
        bytes.extend_from_slice(&part.as_bytes()[if code.is_some() { 2 } else { 0 }..]);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn typed(text: &str, base: &Path, home: Option<&Path>) -> Option<(PathBuf, String)> {
    let mut text = plain(text);
    if text == "~" || text.ends_with("/..") {
        text.push('/');
    }
    let (folder, name) = text.split_at(text.rfind(is_separator)? + 1);
    let inner = folder.strip_prefix('~').zip(home);
    let folder = match inner.filter(|(rest, _)| rest.starts_with(is_separator)) {
        Some((rest, home)) => home.join(rest.trim_start_matches(is_separator)),
        None => base.join(folder),
    };
    let mut tidy = PathBuf::new();
    for part in folder.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => _ = tidy.pop(),
            part => tidy.push(part),
        }
    }
    Some((tidy, name.to_owned()))
}

pub fn trail(folder: &Path, home: Option<&Path>) -> Vec<(String, PathBuf)> {
    let home = home.filter(|home| folder.starts_with(home));
    let mut parts: Vec<_> = folder
        .ancestors()
        .take_while(|path| home.is_none_or(|home| path.starts_with(home)))
        .map(|path| {
            let name = match path.file_name() {
                _ if home == Some(path) => "Home".into(),
                Some(name) => name.to_string_lossy().into_owned(),
                None => path.display().to_string(),
            };
            (name, path.to_owned())
        })
        .collect();
    parts.reverse();
    parts
}

pub fn full(path: &Path, home: Option<&Path>) -> String {
    let inner = home.and_then(|home| path.strip_prefix(home).ok());
    match inner.filter(|rest| !rest.as_os_str().is_empty()) {
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

pub fn halves(path: &str) -> (String, String) {
    let ends = path.rmatch_indices(std::path::is_separator);
    let at = ends.map(|(at, _)| at).nth(1).unwrap_or(0);
    let (above, end) = path.split_at(at);
    (above.to_owned(), end.to_owned())
}

pub fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

pub fn known(path: &Path) -> String {
    match name(path).as_str() {
        "workspace.json" => crate::editor::projects::title(path),
        other => other.to_owned(),
    }
}

pub fn seconds(text: &str) -> Option<f64> {
    let text = text.trim().trim_end_matches('s').trim_end();
    let mut parts = text.split(':');
    let mut seconds: f64 = parts.next_back()?.trim().parse().ok()?;
    for (part, unit) in parts.rev().zip([60., 3600.]) {
        seconds += unit * f64::from(part.trim().parse::<u32>().ok()?);
    }
    let fits = text.matches(':').count() < 3 && !text.starts_with('-');
    (fits && seconds > 0. && seconds <= LONGEST).then_some(seconds)
}

pub fn length(seconds: f64) -> String {
    let hundredths = (seconds.clamp(0.01, LONGEST) * 100. - 1e-6).ceil() as u64;
    let (minutes, rest) = (hundredths / 6000, hundredths % 6000);
    let (whole, part) = (rest / 100, rest % 100);
    let part = match part {
        0 => String::new(),
        part => format!(".{part:02}").trim_end_matches('0').to_owned(),
    };
    match (minutes / 60, minutes % 60) {
        (0, 0) => format!("{whole}{part} s"),
        (0, minutes) => format!("{minutes}:{whole:02}{part}"),
        (hours, minutes) => format!("{hours}:{minutes:02}:{whole:02}{part}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_reads_back_as_it_is_written() {
        for (seconds, text) in [
            (10., "10 s"),
            (0.5, "0.5 s"),
            (60., "1:00"),
            (183.2701, "3:03.28"),
            (3725., "1:02:05"),
        ] {
            assert_eq!(length(seconds), text);
            assert!((super::seconds(text).unwrap() - seconds).abs() < 0.01);
        }
        assert_eq!(super::seconds("90"), Some(90.));
        for wrong in ["", "s", "0", "-3", "1:x", "1:2:3:4", "nan", "inf"] {
            assert_eq!(super::seconds(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_long_path_keeps_its_last_two_names() {
        let halves = |text| {
            let text = String::from(text).replace('/', std::path::MAIN_SEPARATOR_STR);
            let (above, end) = halves(&text);
            assert_eq!(above.clone() + &end, text);
            end.replace(std::path::MAIN_SEPARATOR, "/")
        };
        assert_eq!(halves("~/gemma/examples/lens"), "/examples/lens");
        assert_eq!(halves("~/lens"), "~/lens");
        assert_eq!(halves("/lens"), "/lens");
    }

    #[cfg(unix)]
    #[test]
    fn typed_paths_start_at_home_or_in_the_folder_of_the_file() {
        let (folder, home) = (Path::new("/p/songs"), Some(Path::new("/home/ada")));
        let typed = |text, home| {
            let (folder, name) = typed(text, folder, home)?;
            Some((folder.to_str()?.to_owned(), name))
        };
        for (text, folder, name) in [
            (" /x/beat.json\n", "/x", "beat.json"),
            ("/", "/", ""),
            ("~/beat.json", "/home/ada", "beat.json"),
            ("~", "/home/ada", ""),
            ("old/beat", "/p/songs/old", "beat"),
            ("../b//", "/p/b", ""),
            ("./../..", "/", ""),
            ("'/x/a b.png'", "/x", "a b.png"),
            ("file:///x/a%20b%C3%A4.png", "/x", "a b\u{e4}.png"),
            ("/x/100%.png", "/x", "100%.png"),
        ] {
            assert_eq!(typed(text, home), Some((folder.into(), name.into())));
        }
        assert_eq!([typed("  ", home), typed("beat", home)], [None, None]);
        let odd = typed("~/a", None);
        assert_eq!(odd, Some(("/p/songs/~".into(), "a".into())));
    }

    #[cfg(unix)]
    #[test]
    fn paths_read_from_home_and_a_project_has_the_name_of_its_folder() {
        let home = Some(Path::new("/home/ada"));
        let path = Path::new("/home/ada/feedback/workspace.json");
        assert_eq!(full(path, home), "~/feedback/workspace.json");
        assert_eq!(full(path, None), "/home/ada/feedback/workspace.json");
        assert_eq!(full(Path::new("/home/adam/x"), home), "/home/adam/x");
        assert_eq!(known(path), "Feedback");
        assert_eq!(known(Path::new("/x.json")), "x.json");
    }
}
