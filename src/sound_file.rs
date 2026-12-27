use gemma::sound::{APRON, CHUNK, Recording, Survey};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Seek, Write},
    path::PathBuf,
    sync::mpsc,
    thread,
    time::Duration,
};

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Request {
    Open(PathBuf),
    Window(u32),
    Shape(bool),
}

#[derive(Default)]
struct Desk {
    sound: Option<Recording>,
    survey: Option<Survey>,
    bytes: Vec<u8>,
}

impl Desk {
    fn answer(&mut self, line: &str, ring: &mut File) -> Result<Value, String> {
        let request =
            serde_json::from_str(line).map_err(|e| format!("Invalid sound request ({e})"))?;
        if let Request::Open(path) = request {
            self.survey = None;
            self.sound = None;
            ring.set_len(0).map_err(|e| e.to_string())?;
            let sound = Recording::open(&path)?;
            sound.check()?;
            let info = json!({"rate":sound.rate, "frames":sound.frames, "seconds":sound.seconds, "chunk":CHUNK, "guard":APRON});
            self.sound = Some(sound);
            return Ok(info);
        }
        let sound = self.sound.as_mut().ok_or("Open a sound file first")?;
        match request {
            Request::Window(index) => {
                sound.window(index, &mut self.bytes)?;
                ring.rewind()
                    .and_then(|()| ring.write_all(&self.bytes))
                    .map_err(|e| e.to_string())?;
                Ok(json!({"window":index, "size":self.bytes.len()}))
            }
            Request::Shape(true) => {
                let mut survey = match self.survey.take() {
                    Some(survey) => survey,
                    None => sound.survey()?,
                };
                let ready = survey.scan(Duration::from_millis(2))?;
                sound.check()?;
                let shape = ready.then(|| survey.shape());
                self.survey = Some(survey);
                Ok(json!({"shape":shape}))
            }
            _ => Err("Invalid sound request".into()),
        }
    }
}

fn run(mut words: impl Iterator<Item = String>) -> io::Result<()> {
    let Some(path) = words.next().map(PathBuf::from) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    if path == std::path::Path::new("--index")
        && let Some(file) = words.next()
    {
        let sound = Recording::open(std::path::Path::new(&file)).map_err(io::Error::other)?;
        println!("{}", sound.page());
        return Ok(());
    }
    let about = path.metadata()?;
    if words.next().is_some() || !about.is_file() || about.len() != 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut ring = gemma_shared::open(&path)?;
    let mut desk = Desk::default();
    let (send, requests) = mpsc::sync_channel(1);
    thread::Builder::new().spawn(move || {
        let mut input = io::stdin().lock();
        while let Some(line) = gemma_shared::order(&mut input) {
            if send.send(line).is_err() {
                return;
            }
        }
        std::process::exit(0);
    })?;
    for line in requests {
        let answer = match gemma_shared::work(|| desk.answer(&line, &mut ring)) {
            Ok(mut reply) => {
                if let Some(warning) = desk.sound.as_ref().and_then(|sound| sound.warning()) {
                    reply["warning"] = json!(warning);
                }
                reply
            }
            Err(error) => {
                ring.set_len(0)?;
                json!({"error":error})
            }
        };
        let mut output = io::stdout().lock();
        writeln!(output, "{answer}")?;
        output.flush()?;
    }
    Ok(())
}

pub fn command(words: impl Iterator<Item = String>) -> i32 {
    if let Err(error) = run(words) {
        let _ = writeln!(io::stdout(), "{}", json!({"error":error.to_string()}));
        return 1;
    }
    0
}
