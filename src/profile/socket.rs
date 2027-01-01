use super::{Ask, Hello, Report, Request, SECONDS};
use gemma::profiler;
use gemma_shared::Real as _;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    env,
    fs::{self, File},
    hash::{BuildHasher as _, RandomState},
    io::{self, BufRead, BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex, mpsc},
    thread,
    time::Duration,
};
use tempfile::NamedTempFile;

static FRONT: LazyLock<Mutex<profiler::Owner>> = LazyLock::new(Mutex::default);

pub fn focus(project: profiler::Owner) {
    *FRONT.lock().unwrap() = project;
}

const PATIENCE: Duration = Duration::from_secs(3);

fn folder() -> PathBuf {
    let base = dirs::runtime_dir().unwrap_or_else(env::temp_dir);
    base.join("gemma")
}

fn send(stream: &mut TcpStream, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    stream.write_all(&line)
}

fn receive<T: DeserializeOwned>(
    reader: &mut BufReader<TcpStream>,
    wait: Duration,
) -> io::Result<T> {
    reader.get_ref().set_read_timeout(Some(wait))?;
    let mut line = String::new();
    reader.read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}

pub struct Connection(BufReader<TcpStream>);

impl Connection {
    fn open(path: &Path) -> io::Result<(Hello, Self)> {
        let (port, word): (u16, u64) = serde_json::from_reader(File::open(path)?)?;
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        send(&mut stream, &word)?;
        let mut reader = BufReader::new(stream);
        Ok((receive(&mut reader, PATIENCE)?, Self(reader)))
    }

    pub fn record(mut self, request: Request) -> Result<Report, String> {
        let wait = Duration::from_secs_f64(request.seconds) + 3 * PATIENCE;
        send(self.0.get_mut(), &request)
            .and_then(|()| receive::<Option<Report>>(&mut self.0, wait))
            .map_err(|e| format!("The editor gave no answer: {e}"))?
            .ok_or_else(|| "The editor is already recording.".into())
    }
}

pub fn editors() -> Result<Vec<(Hello, Connection)>, String> {
    let (editors, silent) = editors_in(&folder());
    if editors.is_empty() && !silent.is_empty() {
        return Err(format!(
            "{} did not answer. It is frozen, or busy with another recording.",
            silent.join(", ")
        ));
    }
    Ok(editors)
}

fn editors_in(folder: &Path) -> (Vec<(Hello, Connection)>, Vec<String>) {
    let mut editors = vec![];
    let mut silent = vec![];
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|kind| kind != "door") {
            continue;
        }
        match Connection::open(&path) {
            Ok(editor) => editors.push(editor),
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                let _ = fs::remove_file(path);
            }
            Err(_) => silent.extend(path.file_stem().map(|pid| pid.to_string_lossy().into())),
        }
    }
    editors.sort_by_key(|(hello, _)| hello.pid);
    (editors, silent)
}

pub fn serve(root: PathBuf, ask: impl Fn(Ask) + Send + 'static) {
    if let Err(error) = serve_in(&folder(), root, ask) {
        eprintln!("gemma profile cannot reach this editor: {error}");
    }
}

fn serve_in(folder: &Path, root: PathBuf, ask: impl Fn(Ask) + Send + 'static) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let hello = Hello {
        pid: std::process::id(),
        root: root.real().unwrap_or(root),
        optimized: !cfg!(debug_assertions),
    };
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let word = RandomState::new().hash_one(hello.pid);
    let mut door = NamedTempFile::new_in(folder)?;
    serde_json::to_writer(&mut door, &(listener.local_addr()?.port(), word))?;
    door.persist(folder.join(format!("{}.door", hello.pid)))?;
    let answers = move || {
        for stream in listener.incoming().flatten() {
            let _ = answer(stream, word, &hello, &ask);
        }
    };
    thread::Builder::new()
        .name("gemma-profile".into())
        .spawn(answers)?;
    Ok(())
}

fn answer(stream: TcpStream, word: u64, hello: &Hello, ask: &impl Fn(Ask)) -> io::Result<()> {
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut reader = BufReader::new(stream);
    if receive::<u64>(&mut reader, PATIENCE)? != word {
        return Ok(());
    }
    send(reader.get_mut(), hello)?;
    let Request {
        seconds,
        seek,
        since,
    } = receive(&mut reader, PATIENCE)?;
    if let Some(card) = seek {
        let (seen, reply) = mpsc::channel();
        ask(Ask::Seek(card, seen));
        return send(reader.get_mut(), &reply.recv_timeout(PATIENCE).ok());
    }
    if let Some(since) = since {
        let since = Duration::try_from_secs_f64(since).unwrap_or_default();
        let since = std::time::Instant::now().checked_sub(since);
        return send(reader.get_mut(), &since.map(crate::touch::times));
    }
    let seconds = seconds.clamp(*SECONDS.start(), *SECONDS.end());
    let owner = *FRONT.lock().unwrap();
    let Some(session) = owner.start() else {
        return send(reader.get_mut(), &None::<Report>);
    };
    let began = std::time::Instant::now();
    ask(Ask::Watch);
    thread::sleep(Duration::from_secs_f64(seconds));
    let recording = session.finish();
    let (state, reply) = mpsc::channel();
    ask(Ask::State(owner, state));
    let report = Report {
        editor: hello.clone(),
        recording,
        touch: crate::touch::numbers(began),
        state: reply.recv_timeout(PATIENCE).ok(),
    };
    send(reader.get_mut(), &Some(report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_crosses_the_socket_even_if_the_window_hangs() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path();
        let gone = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = gone.local_addr().unwrap().port();
        fs::write(path.join("1.door"), format!("[{port}, 1]")).unwrap();
        drop(gone);
        let (asked, questions) = mpsc::channel();
        serve_in(path, path.into(), move |ask| {
            if matches!(ask, Ask::Watch) {
                let _work = profiler::node_span("execute", "busy");
                crate::patience::pause(20);
                profiler::count("socket test", 7);
            }
            asked.send(ask).unwrap();
        })
        .unwrap();
        let (mut editors, _) = editors_in(path);
        assert!(!path.join("1.door").exists());
        assert_eq!(editors.len(), 1);
        let (hello, connection) = editors.pop().unwrap();
        assert_eq!(hello.pid, std::process::id());
        let report = connection
            .record(Request {
                seconds: 0.1,
                seek: None,
                since: None,
            })
            .unwrap();
        assert!(report.state.is_none());
        assert_eq!(report.recording.counters["socket test"], 7);
        let rows = &report.recording.rows;
        let busy = rows.iter().find(|r| r.node.as_deref() == Some("busy"));
        assert!(busy.unwrap().max_ms >= 20.);
        assert!(matches!(questions.recv(), Ok(Ask::Watch)));
    }
}
