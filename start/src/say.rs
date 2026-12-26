use std::{
    env,
    io::{IsTerminal as _, stderr, stdout},
};

pub fn shows() -> bool {
    let named = |name| env::var_os(name).is_some_and(|name| !name.is_empty());
    let read = stdout().is_terminal() || stderr().is_terminal();
    let desktop = cfg!(any(windows, target_os = "macos"));
    !read && (desktop || named("WAYLAND_DISPLAY") || named("DISPLAY"))
}

#[cfg(windows)]
fn show(title: &str, text: &str, asks: bool) -> Option<bool> {
    use gemma_shared::system::wide;
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDOK, MB_OK, MB_OKCANCEL, MessageBoxW};
    let (title, text) = (wide(title), wide(text));
    let kind = if asks { MB_OKCANCEL } else { MB_OK };
    let owner = std::ptr::null_mut();
    Some(unsafe { MessageBoxW(owner, text.as_ptr(), title.as_ptr(), kind) } == IDOK)
}

#[cfg(not(windows))]
fn show(title: &str, text: &str, asks: bool) -> Option<bool> {
    let heading = format!("--title={title}");
    let (zenity, kdialog, buttons) = if asks {
        let buttons = r#"buttons {"Cancel", "OK"} default button 2 cancel button 1"#;
        ("--question", "--yesno", buttons)
    } else {
        ("--info", "--msgbox", "")
    };
    let alert = format!("display alert (item 1 of said) message (item 2 of said) {buttons}");
    let run = ["-e", "on run said", "-e", &alert, "-e", "end run", title];
    let ways: [(&str, &[&str]); 4] = [
        ("zenity", &[zenity, &heading, "--no-markup", "--text"]),
        ("kdialog", &["--title", title, kdialog]),
        ("osascript", &run),
        ("notify-send", &[title]),
    ];
    let ways = ways.iter().take(if asks { 3 } else { 4 });
    { ways }.find_map(|(program, words)| {
        let mut program = std::process::Command::new(program);
        let done = program.args(*words).arg(text).status();
        done.ok().map(|done| done.success())
    })
}

pub fn say(title: &str, text: &str) {
    println!("{text}");
    if shows() {
        show(title, text, false);
    }
}

pub fn agreed(title: &str, text: &str) -> bool {
    !shows() || show(title, text, true).unwrap_or(true)
}
