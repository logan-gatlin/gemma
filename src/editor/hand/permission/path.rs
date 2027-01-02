use super::label;
use crate::editor::{hand::step::expand, workspace};
use gemma_shared::Real as _;
use serde_json::Value;
use std::path::{Component, Path, PathBuf};

fn real(path: &Path) -> Option<PathBuf> {
    for ancestor in path.ancestors() {
        match ancestor.real() {
            Ok(real) => return Some(real.join(path.strip_prefix(ancestor).ok()?)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if ancestor.file_name().is_none() || ancestor.symlink_metadata().is_ok() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    None
}

pub(super) fn inside(root: &Path, path: &Path) -> bool {
    let Some(path) = real(path) else { return false };
    root.real().is_ok_and(|root| path.starts_with(root))
}

pub(super) fn file(root: &Path, path: &Path, writing: bool) -> Option<String> {
    let path = root.join(path);
    let name = || label(&path.file_name().unwrap_or_default().to_string_lossy());
    if !inside(root, &path) {
        let verb = if writing { "save" } else { "open" };
        return Some(format!("{verb} “{}” outside this project", name()));
    }
    if writing && let Some(real) = real(&path) {
        let ext = real
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if gemma::project::SCRIPTS.contains(&ext.as_str()) || real.ends_with("package.json") {
            return Some(format!("write code to “{}”", name()));
        }
    }
    None
}

fn resolved(root: &Path, path: &Path) -> PathBuf {
    let mut full = PathBuf::new();
    for part in root.join(path).components() {
        match part {
            Component::ParentDir => {
                full.pop();
            }
            Component::CurDir => {}
            _ => full.push(part),
        }
    }
    full
}

pub(super) fn address(root: &Path, to: &Value, writing: bool) -> Option<String> {
    let unsure = || Some("use a file path Gemma can’t verify".into());
    let text = match to {
        Value::String(text) => text,
        Value::Null => return None,
        Value::Array(items) => return items.iter().find_map(|v| address(root, v, writing)),
        _ => return unsure(),
    };
    if text.is_empty() {
        return None;
    }
    if text.contains(['\r', '\n', '\0']) {
        return unsure();
    }
    let scheme = text.trim_start().split_once(':').map(|(prefix, _)| prefix);
    let scheme = scheme.filter(|s| {
        s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"+-.".contains(&c))
    });
    let path = match scheme.map(str::to_ascii_lowercase).as_deref() {
        Some("file") => {
            if !text
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case("file://"))
            {
                return unsure();
            }
            let Some(path) = workspace::local(text) else {
                return unsure();
            };
            if !path.is_absolute() || path.to_str().is_none_or(|p| p.contains(['\0', '\n', '\r'])) {
                return unsure();
            }
            path
        }
        Some("screen" | "camera" | "window") => {
            return (!writing).then(|| "capture a camera, screen, or window".into());
        }
        Some("sound") => return (!writing).then(|| "turn on a microphone".into()),
        Some("midi" | "serial" | "pad" | "key" | "mouse" | "channel") => return None,
        #[cfg(windows)]
        Some(drive) if drive.len() == 1 && Path::new(text).is_absolute() => PathBuf::from(text),
        Some(_) => return Some("use a network address".into()),
        None => {
            if text.contains('?') {
                return unsure();
            }
            PathBuf::from(gemma::address::unescape(text).as_ref())
        }
    };
    let Ok(expanded) = expand(&path) else {
        return unsure();
    };
    let engine = resolved(root, &path);
    file(root, &engine, writing).or_else(|| {
        let selected = root.join(expanded);
        if engine == selected {
            None
        } else {
            file(root, &selected, writing)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_follow_both_the_engine_and_the_file_window() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir_all(root.join("inner/deeper")).unwrap();
        std::fs::write(root.join("text"), "test").unwrap();
        let url = url::Url::from_file_path(root.join("text")).unwrap();
        for (path, asks) in [
            ("text", false),
            ("inner/../text", false),
            (url.as_str(), false),
            ("../outside", true),
            ("text\nmore", true),
            ("file:/etc/x", true),
            ("a://../../../../etc/x", true),
            ("file:///etc/x", true),
            ("~/outside", true),
            ("custom+mail:send", true),
            ("https://example.com", true),
            ("camera:test", true),
            ("sound:", true),
            ("window:test", true),
        ] {
            assert_eq!(
                address(&root, &path.into(), false).is_some(),
                asks,
                "{path}"
            );
        }
        assert!(address(&root, &"sound:".into(), true).is_none());
        assert!(address(&root, &"screen:one".into(), true).is_none());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("inner/deeper", root.join("deep")).unwrap();
            std::os::unix::fs::symlink("..", root.join("out")).unwrap();
            for path in ["deep/../../text", "out/new"] {
                assert!(address(&root, &path.into(), true).is_some(), "{path}");
            }
        }
    }
}
