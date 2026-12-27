pub fn of(prefix: &str, name: &str) -> String {
    if prefix.is_empty() || name.is_empty() && prefix != "sound:" {
        return name.to_owned();
    }
    let escaped = name.replace('%', "%25").replace('?', "%3F");
    format!("{prefix}{escaped}")
}

pub fn unescape(name: &str) -> std::borrow::Cow<'_, str> {
    if name.contains('%') {
        name.replace("%3F", "?")
            .replace("%3f", "?")
            .replace("%25", "%")
            .into()
    } else {
        name.into()
    }
}
