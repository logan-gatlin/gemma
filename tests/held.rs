use std::{
    fs::{self, File},
    io::{BufRead as _, BufReader, Read as _},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[test]
fn a_held_program_ends_with_all_it_started_when_nobody_speaks_to_it() {
    let place = tempfile::tempdir().unwrap();
    let (name, code) = match cfg!(windows) {
        true => (
            "claude.cmd",
            "@echo off\r\necho started\r\nping -n 60 127.0.0.1 >nul\r\n",
        ),
        false => (
            "claude",
            "#!/bin/sh\necho started\nsleep 60 >/dev/null &\nwait\n",
        ),
    };
    let claude = place.path().join(name);
    fs::write(&claude, code).unwrap();
    gemma_shared::system::let_run(&File::open(&claude).unwrap()).unwrap();
    let mut holds = Command::new(env!("CARGO_BIN_EXE_gemma"))
        .args(["mcp", "hold"])
        .arg(&claude)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut hears = BufReader::new(holds.stdout.take().unwrap()).lines();
    assert_eq!(hears.next().unwrap().unwrap(), "started");
    let start = Instant::now();
    drop(holds.stdin.take());
    let mut open = holds.stderr.take().unwrap();
    open.read_to_end(&mut vec![]).unwrap();
    holds.wait().unwrap();
    assert!(start.elapsed() < Duration::from_secs(20));
}
