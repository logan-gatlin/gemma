use crate::release;
use gemma_shared::system;
use socket2::{Domain, SockAddr, Socket, Type};
use std::{
    fs::{self, DirBuilder, File},
    io::{self, BufRead as _, BufReader, ErrorKind, Write as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::{self, sleep},
    time::{Duration, Instant},
};

pub const PLACE: &str = "GEMMA_DOOR";
const START: &str = "start";
const OPENS: Duration = Duration::from_secs(60);
const ANSWERS: Duration = Duration::from_secs(10);
const TRIAL: Duration = Duration::from_secs(3);
const PAUSE: Duration = Duration::from_millis(50);
const AGAIN: Duration = Duration::from_secs(2);

pub fn place() -> io::Result<PathBuf> {
    if let Some(place) = std::env::var_os(PLACE) {
        return Ok(place.into());
    }
    let folder = dirs::state_dir().or_else(dirs::data_local_dir);
    let folder = folder.ok_or(io::ErrorKind::NotFound)?;
    Ok(folder.join("gemma").join("door"))
}

fn made(folder: &Path) -> io::Result<()> {
    let mut maker = DirBuilder::new();
    maker.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
        maker.mode(0o700).create(folder)?;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    maker.create(folder)
}

fn socket(folder: &Path) -> io::Result<(Socket, SockAddr)> {
    let address = SockAddr::unix(folder.join("editor"))?;
    Ok((Socket::new(Domain::UNIX, Type::STREAM, None)?, address))
}

fn bound(folder: &Path) -> io::Result<Socket> {
    let _ = fs::remove_file(folder.join("editor"));
    let (socket, address) = socket(folder)?;
    socket.bind(&address)?;
    socket.listen(16)?;
    Ok(socket)
}

fn sign(folder: &Path, name: &str) -> io::Result<File> {
    let mut opens = File::options();
    opens.create(true).truncate(false).write(true);
    opens.open(folder.join(name))
}

fn waited(folder: &Path) -> io::Result<File> {
    let lock = sign(folder, "lock")?;
    while lock.try_lock().is_err() {
        sleep(AGAIN);
    }
    Ok(lock)
}

pub fn listen(mut hear: impl FnMut(Socket) + Send + 'static) {
    thread::spawn(move || {
        let lives = place().and_then(|folder| {
            made(&folder)?;
            let alive = sign(&folder, "alive")?;
            alive.lock_shared()?;
            Ok((alive, folder))
        });
        let door = lives.as_ref().map_err(|error| error.to_string());
        let door = door.and_then(|(_, folder)| {
            let door = waited(folder).and_then(|lock| Ok((lock, bound(folder)?)));
            door.map_err(|error| error.to_string())
        });
        match door {
            Ok((_lock, door)) => {
                while let Ok((guest, _)) = door.accept() {
                    hear(guest);
                }
            }
            Err(error) => eprintln!("No AI can reach this editor: {error}"),
        }
        loop {
            thread::park();
        }
    });
}

pub fn lines(socket: &Socket, mut hear: impl FnMut(serde_json::Value)) {
    let Ok(socket) = socket.try_clone() else {
        return;
    };
    let lines = BufReader::new(socket).lines().map_while(Result::ok);
    for line in lines {
        if let Ok(said) = serde_json::from_str(&line) {
            hear(said);
        }
    }
}

pub fn say(mut socket: &Socket, said: &serde_json::Value) -> io::Result<()> {
    let mut line = serde_json::to_vec(said)?;
    line.push(b'\n');
    socket.write_all(&line)
}

fn knock(folder: &Path) -> Result<Option<Socket>, String> {
    let knocked = socket(folder).and_then(|(socket, address)| {
        let open = socket.connect(&address);
        open.map(|()| socket)
    });
    match knocked {
        Ok(socket) => Ok(Some(socket)),
        Err(error) => match error.kind() {
            ErrorKind::InvalidInput | ErrorKind::PermissionDenied => Err(format!(
                "Gemma can't be reached through {}: {error}. A shorter or another folder can be given in {PLACE}, for Gemma and for this program.",
                folder.join("editor").display()
            )),
            _ => Ok(None),
        },
    }
}

fn free(folder: &Path, name: &str) -> Option<File> {
    let file = sign(folder, name).ok()?;
    file.try_lock().is_ok().then_some(file)
}

fn started() -> bool {
    let starts = system::own().and_then(|own| {
        let mut starter = Command::new(own);
        starter.args(["mcp", START]);
        starter.stdin(Stdio::null()).stdout(Stdio::null());
        system::group_apart(system::unseen(&mut starter)).status()
    });
    starts.is_ok_and(|end| end.success())
}

pub fn reach(opens: bool) -> Result<Socket, String> {
    let folder = place().and_then(|folder| made(&folder).map(|()| folder));
    let folder = folder.map_err(|error| format!("Gemma has no place for its door: {error}."))?;
    let begun = Instant::now();
    let (mut turn, mut starts) = (None, false);
    while begun.elapsed() < OPENS {
        if let Some(socket) = knock(&folder)? {
            return Ok(socket);
        }
        if !opens {
            break;
        }
        turn = turn.or_else(|| free(&folder, "opens"));
        if turn.is_some() && !starts {
            if free(&folder, "alive").is_none() {
                if begun.elapsed() > ANSWERS {
                    break;
                }
            } else if started() {
                starts = true;
            } else {
                return Err("Gemma does not run, and it could not be opened from here. Ask the user to open it.".into());
            }
        }
        sleep(PAUSE);
    }
    Err("Gemma is open but does not answer. Ask the user to look at it.".into())
}

#[cfg(target_os = "linux")]
fn at_the_desk(editor: &mut Command) {
    let known = |key| std::env::var_os(key).is_some_and(|value| !value.is_empty());
    if known("WAYLAND_DISPLAY") || known("DISPLAY") {
        return;
    }
    let mut session = Command::new("systemctl");
    session.args(["--user", "show-environment"]);
    if !known("XDG_RUNTIME_DIR") {
        let own = format!("/run/user/{}", unsafe { libc::getuid() });
        session.env("XDG_RUNTIME_DIR", &own);
        editor.env("XDG_RUNTIME_DIR", own);
    }
    let Ok(told) = session.stderr(Stdio::null()).output() else {
        return;
    };
    for line in String::from_utf8_lossy(&told.stdout).lines() {
        if let Some((key, value)) = line.split_once('=')
            && !value.starts_with("$'")
            && !known(key)
        {
            editor.env(key, value);
        }
    }
}

pub fn start() -> i32 {
    let Ok(program) = release::program() else {
        return 1;
    };
    let mut editor = Command::new(program);
    #[cfg(target_os = "linux")]
    at_the_desk(&mut editor);
    editor
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut editor) = system::group_apart(&mut editor).spawn() else {
        return 1;
    };
    let late = Instant::now() + TRIAL;
    let open = || place().is_ok_and(|folder| matches!(knock(&folder), Ok(Some(_))));
    while Instant::now() < late && !open() {
        if let Ok(Some(end)) = editor.try_wait() {
            return i32::from(!end.success());
        }
        sleep(PAUSE);
    }
    0
}

pub fn starts(word: &str) -> bool {
    word == START
}
