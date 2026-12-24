use std::borrow::Cow;

pub(crate) fn current_kind(kind: &str) -> Cow<'_, str> {
    let name = kind.strip_prefix("@gemma/");
    let Some((package, id)) = name.and_then(|name| name.split_once('#')) else {
        return kind.into();
    };
    let home = match (package, id) {
        ("math", "repeat") | ("signals", "boolean" | "button") => "basics",
        ("signals", "compare" | "equals" | "logic") => "math",
        ("math", "keyframes") | ("signals", "alarm" | "clock" | "progress" | "pulse") => "motion",
        ("signals", "pulse-window") => "motion",
        ("basics", "color" | "mix") | ("images", "composite" | "mask") => "graphics",
        ("geometry", "mesh")
        | ("space", "apply-transform" | "parent" | "transform" | "transform-3d") => "scene",
        _ => return kind.into(),
    };
    format!("@gemma/{home}#{id}").into()
}
