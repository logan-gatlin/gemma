pub fn of(prefix: &str, name: &str) -> String {
    if prefix.is_empty() || name.is_empty() && prefix != "sound:" {
        return name.to_owned();
    }
    format!("{prefix}{}", escape(name))
}

fn escape(name: &str) -> String {
    name.replace('%', "%25").replace('?', "%3F")
}

pub fn file(path: &str, folder: bool) -> String {
    let mut text = escape(path);
    if let Some((prefix, _)) = path.trim_start().split_once(':')
        && prefix.len() > 1
        && prefix.bytes().all(|c| c.is_ascii_alphabetic())
    {
        text.insert_str(0, "./");
    }
    if folder && !text.is_empty() && !text.ends_with('/') {
        text.push('/');
    }
    text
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
