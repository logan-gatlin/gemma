use gemma::sound::{APRON, CHUNK, Recording, Survey};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Seek, Write},
    path::{Path, PathBuf},
    process::Stdio,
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
    converted: Option<tempfile::NamedTempFile>,
    survey: Option<Survey>,
    bytes: Vec<u8>,
}

impl Desk {
    fn convert(&mut self, path: &Path) -> Result<Recording, String> {
        let input = File::open(path).map_err(|e| e.to_string())?;
        if !input.metadata().is_ok_and(|m| m.is_file()) {
            return Err("This is not a sound file".into());
        }
        let folder = crate::keeping::recordings().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let out = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile_in(&folder)
            .map_err(|e| e.to_string())?;
        let limit = gemma_shared::system::room(&folder)
            .unwrap_or(u64::MAX)
            .saturating_sub(128 << 20)
            .min(4_000_000_000);
        if limit == 0 {
            return Err("There is no room to unpack this sound.".into());
        }
        let settings = format!(
            "-v error -y -protocol_whitelist fd -i fd: -map 0:a:0 -c:a pcm_f32le -fs {limit} -f wav fd:"
        );
        let status = gemma::helper("ffmpeg")
            .args(settings.split_whitespace())
            .stdin(input)
            .stdout(out.reopen().map_err(|e| e.to_string())?)
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("This file has no sound that Gemma can read".into());
        }
        if out.as_file().metadata().map_err(|e| e.to_string())?.len() >= limit {
            return Err("This sound is too long to unpack.".into());
        }
        let sound = Recording::open(out.path())?;
        self.converted = Some(out);
        Ok(sound)
    }

    fn answer(&mut self, line: &str, ring: &mut File) -> Result<Value, String> {
        let request =
            serde_json::from_str(line).map_err(|e| format!("Invalid sound request ({e})"))?;
        if let Request::Open(path) = request {
            self.survey = None;
            self.sound = None;
            ring.set_len(0).map_err(|e| e.to_string())?;
            self.converted = None;
            let sound = Recording::open(&path).or_else(|error| {
                if !path.is_file() {
                    return Err(error);
                }
                self.convert(&path)
            })?;
            sound.check()?;
            let info = json!({"mono":sound.mono,"rate":sound.rate, "frames":sound.frames, "seconds":sound.seconds, "chunk":CHUNK, "guard":APRON});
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saving::{SoundWriter, mend, sound_codec};

    #[test]
    fn uncompressed_recordings_keep_the_rate_and_both_channels() {
        check_recordings(&["wav 16", "wav 24", "wav float", "aiff", "caf", "w64", "au"]);
    }

    #[test]
    fn compressed_recordings_keep_the_rate_and_both_channels() {
        check_recordings(&[
            "flac", "mp3", "m4a", "m4a alac", "aac", "ogg", "ogg opus", "opus",
        ]);
    }

    #[test]
    fn other_recordings_keep_the_rate_and_both_channels() {
        check_recordings(&["mka", "wma", "ac3", "wv", "tta"]);
    }

    #[test]
    fn mono_stays_mono_in_the_file_and_reaches_both_speakers() {
        check_recordings(&["wav mono", "flac mono"]);
    }

    #[test]
    fn high_and_low_rates_fit_the_encoder() {
        check_recordings(&["mp3 high", "wma high", "ac3 high", "ac3 low"]);
    }

    fn check_recordings(choices: &[&str]) {
        let folder = tempfile::tempdir().unwrap();
        for &choice in choices {
            let (ending, codec) = choice.split_once(' ').unwrap_or((choice, ""));
            let path = folder.path().join(format!("take-{codec}.{ending}"));
            let mut file = File::create_new(&path).unwrap();
            let rate = if codec == "high" {
                96000
            } else if codec == "low" {
                22050
            } else if choice.ends_with("opus") {
                48000
            } else {
                44100
            };
            let mono = codec == "mono";
            let options = sound_codec(ending, codec).unwrap();
            let mut writer =
                SoundWriter::new(file.try_clone().unwrap(), rate, mono, codec, options).unwrap();
            let samples = (0..rate / 2)
                .map(|i| [(i as f32 * 0.16).sin() * 0.6, 0.])
                .collect::<Vec<_>>();
            writer.write(&samples).unwrap();
            writer.finish().unwrap_or_else(|e| panic!("{choice}: {e}"));
            mend(&mut file, ending, 0, &[], false).unwrap();
            let mut desk = Desk::default();
            let mut sound = Recording::open(&path)
                .or_else(|_| desk.convert(&path))
                .unwrap_or_else(|e| panic!("{choice}: {e}"));
            let kept = if codec == "low" {
                32000
            } else {
                rate.min(48000)
            };
            assert_eq!(sound.rate, kept, "{choice}");
            assert_eq!(sound.mono, mono, "{choice}");
            assert!(
                (sound.seconds - 0.5).abs() < 0.12,
                "{choice} {}",
                sound.seconds
            );
            let mut bytes = vec![];
            sound.window(0, &mut bytes).unwrap();
            let mut peaks = [0_f32; 2];
            for frame in bytes.as_chunks::<8>().0 {
                for (i, sample) in frame.as_chunks::<4>().0.iter().enumerate() {
                    peaks[i] = peaks[i].max(f32::from_le_bytes(*sample).abs());
                }
            }
            assert!(peaks[0] > 0.4, "{choice} {peaks:?}");
            assert!(
                if mono {
                    peaks[1] == peaks[0]
                } else {
                    peaks[1] < 0.1
                },
                "{choice} {peaks:?}"
            );
        }
    }
}
