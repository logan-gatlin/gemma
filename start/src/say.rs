use std::{
    env,
    io::{IsTerminal as _, stderr, stdout},
    process::Command,
};

pub fn shows() -> bool {
    let named = |name| env::var_os(name).is_some_and(|name| !name.is_empty());
    let read = stdout().is_terminal() || stderr().is_terminal();
    !read && (named("WAYLAND_DISPLAY") || named("DISPLAY"))
}

fn ask(ways: &[(&str, &[&str])], text: &str) -> Option<bool> {
    ways.iter().find_map(|(program, words)| {
        let done = Command::new(program).args(*words).arg(text).status();
        done.ok().map(|done| done.success())
    })
}

pub fn say(title: &str, text: &str) {
    println!("{text}");
    if shows() {
        let heading = format!("--title={title}");
        ask(
            &[
                ("zenity", &["--info", &heading, "--no-markup", "--text"]),
                ("kdialog", &["--title", title, "--msgbox"]),
                ("notify-send", &[title]),
            ],
            text,
        );
    }
}

pub fn agreed(title: &str, text: &str) -> bool {
    let heading = format!("--title={title}");
    let ways: [(&str, &[&str]); 2] = [
        ("zenity", &["--question", &heading, "--no-markup", "--text"]),
        ("kdialog", &["--title", title, "--yesno"]),
    ];
    !shows() || ask(&ways, text).unwrap_or(true)
}
