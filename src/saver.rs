use crate::editor::{FULL, stage};
use crate::saving::{
    Failure, FilmFormat, Paint, Recorder, Taken, Wave, develop, filmed, folder, keep, put,
};
use gemma::{Interrupt, Picture, sound::Sample};
use gemma_shared::system;
use image::{
    GrayImage, Luma,
    imageops::{self, FilterType},
};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, BufWriter, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
    time::Duration,
};
use tempfile::TempPath;

const FPS: u32 = 60;
const USUAL: u32 = 48_000;
const APART: f64 = 0.25;
const NEAR: f64 = 0.9;
const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Order {
    Open(PathBuf),
    Picture(Option<Place>, f64),
    Sound { size: usize, rate: u32, time: f64 },
    Text(usize),
    Finish(f64),
    Move(PathBuf),
}

#[derive(Deserialize)]
struct Place {
    slot: u32,
    at: u64,
    width: u32,
    height: u32,
    format: Paint,
}

enum Piece {
    Order(Order),
    Sound(Vec<Sample>, u32, f64),
    Text(Vec<u8>),
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum News {
    Free(u32),
    Saved(PathBuf),
    Error(String),
}

fn tell(news: &News) {
    if let Ok(line) = serde_json::to_string(news) {
        let _ = writeln!(io::stdout(), "{line}");
    }
}

struct Goal {
    file: Mutex<(PathBuf, bool)>,
    news: Condvar,
}

impl Goal {
    fn change(&self, change: impl FnOnce(&mut (PathBuf, bool))) {
        change(&mut self.file.lock().unwrap());
        self.news.notify_all();
    }

    fn within(&self, time: Duration) -> PathBuf {
        let gone =
            |(file, last): &mut (PathBuf, bool)| !*last && !file.parent().is_some_and(Path::is_dir);
        let file = self.file.lock().unwrap();
        let (file, _) = self.news.wait_timeout_while(file, time, gone).unwrap();
        file.0.clone()
    }

    fn now(&self) -> PathBuf {
        self.within(PATIENCE)
    }
}

pub fn command() -> i32 {
    let mut words = env::args_os().skip(2).map(PathBuf::from);
    let (Some(home), Some(ring)) = (words.next(), words.next()) else {
        return 1;
    };
    let Ok(ring) = gemma_shared::open(&ring) else {
        return 1;
    };
    system::step_back(10);
    let _stage = gemma_shared::perform();
    let Ok(Some(Piece::Order(Order::Open(file)))) = listen(&mut io::stdin().lock()) else {
        return 1;
    };
    let (file, ready) = placed(file, &home);
    let goal = Arc::new(Goal {
        file: Mutex::new((file.clone(), false)),
        news: Condvar::new(),
    });
    let (send, pieces) = mpsc::channel();
    let told = goal.clone();
    thread::spawn(move || {
        let (mut orders, mut send) = (io::stdin().lock(), Some(send));
        while let Ok(Some(piece)) = listen(&mut orders) {
            if let Piece::Order(Order::Move(file)) = piece {
                let _ = fs::create_dir_all(file.parent().unwrap_or(&file));
                told.change(|goal| goal.0 = file);
                continue;
            }
            let last = matches!(piece, Piece::Order(Order::Finish(_)));
            if let Some(send) = &send {
                let _ = send.send(piece);
            }
            if last {
                send = None;
            }
        }
        told.change(|goal| goal.1 = true);
    });
    let made = ready.and_then(|()| save(&file, &home, &goal, &pieces, &ring));
    match made {
        Ok(Some(path)) => tell(&News::Saved(path)),
        Ok(None) => tell(&News::Error("There was nothing to save.".into())),
        Err(error) => {
            let file = goal.within(Duration::ZERO);
            tell(&News::Error(sentence(&*error, &file)));
        }
    }
    0
}

fn placed(file: PathBuf, home: &Path) -> (PathBuf, Result<(), Failure>) {
    match (env::var_os("GEMMA_SAVES"), file.strip_prefix(home)) {
        (Some(folder), Ok(inner)) => {
            let file = Path::new(&folder).join(inner);
            let ready = fs::create_dir_all(file.parent().unwrap_or(&file));
            (file, ready.map_err(Failure::from))
        }
        _ => (file, Ok(())),
    }
}

fn listen(orders: &mut impl BufRead) -> io::Result<Option<Piece>> {
    let Some(line) = gemma_shared::order(orders) else {
        return Ok(None);
    };
    let mut bytes = |size| {
        let mut bytes = vec![0; size];
        orders.read_exact(&mut bytes).map(|()| bytes)
    };
    Ok(Some(match serde_json::from_str(&line)? {
        Order::Sound { size, rate, time } => {
            let bytes = bytes(size)?;
            let numbers = bytes.as_chunks::<8>().0.iter().map(|frame| {
                let [left, right] = [0, 4].map(|at| frame[at..at + 4].try_into());
                [left, right].map(|side| side.map_or(0., f32::from_le_bytes))
            });
            Piece::Sound(numbers.collect(), rate, time)
        }
        Order::Text(size) => Piece::Text(bytes(size)?),
        order => Piece::Order(order),
    }))
}

fn sentence(error: &(dyn std::error::Error + 'static), file: &Path) -> String {
    let folder = file.parent().unwrap_or(file).display();
    let kind = error.downcast_ref::<io::Error>().map(io::Error::kind);
    match kind {
        Some(io::ErrorKind::StorageFull) => format!("{FULL}."),
        Some(io::ErrorKind::NotFound) => format!("The folder {folder} is gone."),
        Some(io::ErrorKind::PermissionDenied) => format!("You may not write in {folder}."),
        Some(io::ErrorKind::ReadOnlyFilesystem) => format!("Nothing can be written in {folder}."),
        _ => {
            let said = error.to_string();
            let end = if said.ends_with(['.', '!', '?', ')']) {
                ""
            } else {
                "."
            };
            format!("{said}{end}")
        }
    }
}

fn save(
    file: &Path,
    home: &Path,
    goal: &Goal,
    pieces: &mpsc::Receiver<Piece>,
    ring: &File,
) -> Result<Option<PathBuf>, Failure> {
    let patience = if home.is_dir() {
        Duration::ZERO
    } else {
        PATIENCE
    };
    let now = goal.within(patience);
    let place = folder(&now)?;
    let around = home.parent().filter(|_| file.starts_with(home));
    let apart = around.and_then(|around| stage(around).ok());
    let stage = apart.map_or_else(|| stage(place), Ok)?;
    let ending = file.extension().unwrap_or_default().to_ascii_lowercase();
    let made = stage.path().join("made").with_extension(&ending);
    let look = |place: &Place| -> io::Result<Picture> {
        let (width, height) = (place.width, place.height);
        let size = place.format.weigh(width, height);
        let pixels = gemma_shared::read(ring, place.at, size)?;
        tell(&News::Free(place.slot));
        Ok(Picture {
            width,
            height,
            pixels,
        })
    };
    match ending.to_str() {
        Some("mp4") => {
            let mut film = Shoot::new(stage.path())?;
            let shot = pieces.iter().try_for_each(|piece| match piece {
                Piece::Order(Order::Picture(taken, time)) => {
                    let shot = |place: Place| {
                        let taken = look(&place)?;
                        Ok::<_, io::Error>(match place.format {
                            Paint::Rgba8 => filmed(taken),
                            _ => taken,
                        })
                    };
                    film.see(taken.map(shot).transpose()?, time)
                }
                Piece::Sound(sound, rate, time) => film.hear(&sound, rate, time),
                Piece::Order(Order::Finish(time)) => film.wait(time.max(1. / f64::from(FPS))),
                _ => Ok(()),
            });
            if let Err(error) = shot.and_then(|()| film.recorder.develop(&made, Taken::Refuse)) {
                let file = goal.now();
                return Err(match film.recorder.rescue(&file) {
                    Some(kept) => format!("{} {kept}", sentence(&*error, &file)).into(),
                    None => error,
                });
            }
        }
        Some("wav") => {
            let mut wave = Wave::new(stage.path())?;
            let mut ear = Ear::default();
            for piece in pieces {
                if let Piece::Sound(sound, rate, time) = piece {
                    ear.hear(&sound, rate, time, |sound| Ok(wave.write(sound)?))?;
                }
            }
            wave.finish(ear.rate(), &made, Taken::Refuse)?;
        }
        _ => {
            let mut page = None;
            let whole = loop {
                match pieces.recv() {
                    Ok(Piece::Order(Order::Picture(Some(taken), _))) => {
                        let deep = taken.format == Paint::Rgba16f;
                        let write = if deep { keep } else { develop };
                        write(&look(&taken)?, &made, Taken::Refuse)?;
                        break true;
                    }
                    Ok(Piece::Text(text)) => {
                        let page = match &mut page {
                            Some(page) => page,
                            None => page.insert(BufWriter::new(File::create(&made)?)),
                        };
                        page.write_all(&text)?;
                    }
                    Ok(Piece::Order(Order::Finish(_))) => {
                        page.as_mut().map(BufWriter::flush).transpose()?;
                        break page.is_some();
                    }
                    Ok(_) => {}
                    Err(_) => break false,
                }
            };
            if !whole {
                return Ok(None);
            }
        }
    }
    let made = TempPath::try_from_path(made)?;
    Ok(Some(
        put(made, &goal.now(), Taken::Next).map_err(io::Error::from)?,
    ))
}

struct Shoot {
    recorder: Recorder,
    made: u32,
}

impl Shoot {
    fn new(stage: &Path) -> io::Result<Self> {
        let film = FilmFormat {
            fps: FPS,
            size: None,
            rate: USUAL,
            live: true,
        };
        let stop = Interrupt::default();
        let recorder = Recorder::new(film, &stop, stage, Duration::ZERO)?;
        Ok(Self { recorder, made: 0 })
    }

    fn wait(&mut self, time: f64) -> Result<(), Failure> {
        while f64::from(self.made) < (time * f64::from(FPS)).round() {
            self.recorder.hold()?;
            self.made += 1;
        }
        Ok(())
    }

    fn hear(&mut self, sound: &[Sample], rate: u32, time: f64) -> Result<(), Failure> {
        let mut ear = Ear {
            rate: Some(self.recorder.tuned(rate)),
            heard: self.recorder.heard(),
        };
        ear.hear(sound, rate, time, |sound| self.recorder.record(sound))
    }

    fn see(&mut self, taken: Option<Picture>, time: f64) -> Result<(), Failure> {
        let taken = match (taken, self.recorder.size()) {
            (Some(taken), Some(size)) if size != (taken.width, taken.height) => {
                Some(fitted(taken, size)?)
            }
            (taken, _) => taken,
        };
        let time = if self.made == 0 { 0. } else { time };
        let ahead = f64::from(self.made) - time * f64::from(FPS);
        if ahead > NEAR {
            return self.recorder.change(taken, time);
        }
        if ahead < -NEAR {
            self.wait(time)?;
        }
        self.made += 1;
        self.recorder.expose(taken, time)
    }
}

fn fitted(taken: Picture, (width, height): (u32, u32)) -> Result<Picture, Failure> {
    let part = [(width, taken.width), (height, taken.height)]
        .map(|(to, from)| f64::from(to) / f64::from(from));
    let part = part[0].min(part[1]) / 2.;
    let [w, h] = [(taken.width, width), (taken.height, height)]
        .map(|(from, most)| ((f64::from(from) * part).round() as u32).clamp(1, most / 2));
    let [x, y] = [width / 2 - w, height / 2 - h].map(|room| room / 2);
    let lay = |plane: Vec<u8>, blank: u8, times: u32| {
        let print = GrayImage::from_raw(taken.width * times / 2, taken.height * times / 2, plane);
        let print = print.ok_or("This picture is not complete.")?;
        let print = imageops::resize(&print, w * times, h * times, FilterType::Triangle);
        let mut paper = GrayImage::from_pixel(width * times / 2, height * times / 2, Luma([blank]));
        imageops::replace(&mut paper, &print, (x * times).into(), (y * times).into());
        Ok::<_, Failure>(paper.into_raw())
    };
    let (light, tint) = taken
        .pixels
        .split_at(taken.width as usize * taken.height as usize);
    let tint = tint.as_chunks::<2>().0;
    let [far, near] = [0, 1].map(|side| lay(tint.iter().map(|tint| tint[side]).collect(), 128, 1));
    let mut pixels = lay(light.to_vec(), 16, 2)?;
    pixels.extend(
        far?.into_iter()
            .zip(near?)
            .flat_map(|(far, near)| [far, near]),
    );
    Ok(Picture {
        width,
        height,
        pixels,
    })
}

#[derive(Default)]
struct Ear {
    rate: Option<u32>,
    heard: usize,
}

impl Ear {
    fn rate(&self) -> u32 {
        self.rate.unwrap_or(USUAL)
    }

    fn hear(
        &mut self,
        sound: &[Sample],
        rate: u32,
        time: f64,
        mut write: impl FnMut(&[Sample]) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let own = *self.rate.get_or_insert(rate);
        let turned = (rate != own).then(|| paced(sound, f64::from(rate) / f64::from(own)));
        let sound = turned.as_deref().unwrap_or(sound);
        let due = (time * f64::from(own)) as usize;
        let late = due.saturating_sub(self.heard + sound.len());
        if late > (APART * f64::from(own)) as usize {
            write(&vec![[0.; 2]; late])?;
            self.heard += late;
        }
        self.heard += sound.len();
        write(sound)
    }
}

fn paced(sound: &[Sample], step: f64) -> Vec<Sample> {
    let count = (sound.len() as f64 / step).round() as usize;
    let at = |i: usize| sound[i.min(sound.len() - 1)];
    let made = (0..count).map(|i| {
        let place = i as f64 * step;
        let (a, b, part) = (
            at(place as usize),
            at(place as usize + 1),
            place.fract() as f32,
        );
        [0, 1].map(|side| a[side] + (b[side] - a[side]) * part)
    });
    made.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_another_size_lies_whole_in_the_middle_of_a_film() {
        let (light, tint) = ([90; 8 * 16], [[60, 200]; 4 * 8]);
        let taken = Picture {
            width: 8,
            height: 16,
            pixels: [&light[..], tint.as_flattened()].concat(),
        };
        let pixels = fitted(taken, (16, 8)).unwrap().pixels;
        let (light, tint) = pixels.split_at(16 * 8);
        let shows = |x: usize| (6..10).contains(&x);
        for (i, shown) in light.iter().enumerate() {
            assert_eq!(*shown, if shows(i % 16) { 90 } else { 16 });
        }
        for (i, shown) in tint.as_chunks::<2>().0.iter().enumerate() {
            assert_eq!(
                *shown,
                if shows(i % 8 * 2) {
                    [60, 200]
                } else {
                    [128; 2]
                }
            );
        }
    }
}
