pub const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

pub fn flaw(name: &str) -> Option<String> {
    if let Some(sign) = name.chars().find(|sign| FORBIDDEN.contains(sign)) {
        return Some(format!("A name cannot have {sign} in it."));
    }
    if name.chars().any(char::is_control) {
        return Some("A name cannot have hidden signs in it.".into());
    }
    if name.ends_with(['.', ' ']) {
        return Some("A name cannot end with a dot or a space.".into());
    }
    let word = name.split('.').next()?.trim_end().to_uppercase();
    let port = ["COM", "LPT"]
        .iter()
        .find_map(|port| word.strip_prefix(port));
    let port =
        port.is_some_and(|rest| rest.chars().count() == 1 && rest.contains(char::is_numeric));
    let kept = port || ["CON", "PRN", "AUX", "NUL"].contains(&&*word);
    kept.then(|| format!("Windows keeps the name {word} for itself."))
}
