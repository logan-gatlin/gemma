use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

pub fn typed(text: &str, folder: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let path = match (text.strip_prefix('~'), home) {
        (Some(""), Some(home)) => home.to_owned(),
        (Some(rest), Some(home)) if rest.starts_with(std::path::is_separator) => {
            home.join(rest.trim_start_matches(std::path::is_separator))
        }
        _ => folder.join(text),
    };
    Some(path)
}

pub fn full(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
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

fn lossy(part: Option<&OsStr>) -> String {
    part.unwrap_or_default().to_string_lossy().into_owned()
}

pub fn name(path: &Path) -> String {
    lossy(path.file_name())
}

pub fn known(path: &Path) -> String {
    match name(path).as_str() {
        "workspace.json" => crate::editor::projects::title(path),
        other => other.to_owned(),
    }
}

pub fn folder(path: &Path) -> String {
    lossy(path.parent().and_then(Path::file_name))
}

pub fn reason(text: &str) -> String {
    let plain = |line| match str::rsplit_once(line, " at path \"") {
        Some((reason, path)) if temporary(path) => reason,
        _ => line,
    };
    text.lines().map(plain).collect::<Vec<_>>().join("\n")
}

fn temporary(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    path.ends_with('"') && [".tmp", ".gemma-"].iter().any(|own| name.starts_with(own))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_reason_keeps_everything_but_the_name_of_a_temporary_file() {
        let gone = Path::new("target/no such folder/deeper");
        let error = tempfile::NamedTempFile::new_in(gone).unwrap_err();
        let real = std::fs::read(gone).unwrap_err().to_string();
        assert!(error.to_string().contains(".tmp"), "{error}");
        assert_eq!(reason(&error.to_string()), real);
        let more = format!("{error}\nThe code is not applied.");
        assert_eq!(reason(&more), format!("{real}\nThe code is not applied."));
        for other in [
            "Permission denied (os error 13)",
            r#"Bad link at path "/w/beat.json""#,
            r#"Bad link at path "/w/.tmp/beat.json""#,
            r#"Expected a node at path "nodes" at line 3"#,
            "",
        ] {
            assert_eq!(reason(other), other);
        }
        let windows = r#"Access is denied. (os error 5) at path "C:\\songs\\.gemma-a1B2c3""#;
        assert_eq!(reason(windows), "Access is denied. (os error 5)");
    }

    #[cfg(unix)]
    #[test]
    fn typed_paths_start_at_home_or_in_the_folder_of_the_file() {
        let (folder, home) = (Path::new("/p/songs"), Some(Path::new("/home/ada")));
        let typed = |text| typed(text, folder, home);
        assert_eq!(typed("  "), None);
        assert_eq!(typed("beat.json"), Some("/p/songs/beat.json".into()));
        assert_eq!(typed(" /x/beat.json\n"), Some("/x/beat.json".into()));
        assert_eq!(typed("~/beat.json"), Some("/home/ada/beat.json".into()));
        assert_eq!(typed("~"), Some("/home/ada".into()));
        assert_eq!(typed("~beat.json"), Some("/p/songs/~beat.json".into()));
        assert_eq!(
            super::typed("~/a", folder, None),
            Some("/p/songs/~/a".into())
        );
    }

    #[cfg(unix)]
    #[test]
    fn paths_read_from_home_and_names_carry_their_folder() {
        let home = Some(Path::new("/home/ada"));
        let path = Path::new("/home/ada/feedback/workspace.json");
        assert_eq!(full(path, home), "~/feedback/workspace.json");
        assert_eq!(full(path, None), "/home/ada/feedback/workspace.json");
        assert_eq!(full(Path::new("/home/adam/x"), home), "/home/adam/x");
        assert_eq!(
            (folder(path), name(path)),
            ("feedback".into(), "workspace.json".into())
        );
        assert_eq!(folder(Path::new("/x.json")), "");
    }
}
