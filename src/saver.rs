use crate::editor::{FULL, blank, stage};
use crate::saving::{
    Failure, FilmFormat, Paint, Recorder, Taken, Wave, develop, filmed, folder, keep, put,
};
use gemma::{Interrupt, Picture, sound::Sample};
use image::{
    GrayImage, Luma,
    imageops::{self, FilterType},
};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead as _, BufReader, BufWriter, IntoInnerError, Read as _, Write as _},
    os::fd::FromRawFd as _,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};
use tempfile::TempDir;

const FPS: u32 = 60;
const USUAL: u32 = 48_000;
const APART: f64 = 0.25;
const NEAR: f64 = 0.9;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Order {
    Open(PathBuf),
    Picture(Option<Place>, f64),
    Sound { size: usize, rate: u32, time: f64 },
    Text(usize),
    Finish(f64),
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

fn tell(mut pipe: &File, news: &News) {
    if let Ok(mut line) = serde_json::to_vec(news) {
        line.push(b'\n');
        let _ = pipe.write_all(&line);
    }
}

pub fn command() -> i32 {
    let [pipe, ring] = [3, 4].map(|file| unsafe { File::from_raw_fd(file) });
    #[cfg(target_os = "linux")]
    unsafe {
        libc::nice(10);
    }
    let _stage = gemma_shared::perform();
    let Ok(orders) = pipe.try_clone() else {
        return 1;
    };
    let (send, pieces) = mpsc::channel();
    thread::spawn(move || {
        let mut orders = BufReader::new(orders);
        while let Ok(Some(piece)) = listen(&mut orders) {
            let last = matches!(piece, Piece::Order(Order::Finish(_)));
            if send.send(piece).is_err() || last {
                return;
            }
        }
    });
    let Ok(Piece::Order(Order::Open(file))) = pieces.recv() else {
        return 1;
    };
    let (file, ready) = placed(file);
    let made = ready.and_then(|()| save(&file, &pieces, &ring, |news| tell(&pipe, &news)));
    match made {
        Ok(Some(path)) => tell(&pipe, &News::Saved(path)),
        Ok(None) => tell(&pipe, &News::Error("There was nothing to save.".into())),
        Err(error) => tell(&pipe, &News::Error(sentence(&*error, &file))),
    }
    0
}

fn placed(file: PathBuf) -> (PathBuf, Result<(), Failure>) {
    let own = env::current_dir().unwrap_or_default();
    match (env::var_os("GEMMA_SAVES"), file.strip_prefix(own)) {
        (Some(folder), Ok(inner)) => {
            let file = Path::new(&folder).join(inner);
            let ready = fs::create_dir_all(file.parent().unwrap_or(&file));
            (file, ready.map_err(Failure::from))
        }
        _ => (file, Ok(())),
    }
}

fn listen(orders: &mut BufReader<File>) -> io::Result<Option<Piece>> {
    let mut line = String::new();
    if orders.read_line(&mut line)? == 0 {
        return Ok(None);
    }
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
    pieces: &mpsc::Receiver<Piece>,
    ring: &File,
    tell: impl Fn(News),
) -> Result<Option<PathBuf>, Failure> {
    let place = folder(file)?;
    let ending = file.extension().unwrap_or_default().to_ascii_lowercase();
    let look = |place: &Place| -> io::Result<Picture> {
        let (width, height) = (place.width, place.height);
        let size = place.format.weigh(width, height);
        let pixels = gemma_shared::read(ring, place.at, size)?;
        tell(News::Free(place.slot));
        Ok(Picture {
            width,
            height,
            pixels,
        })
    };
    match ending.to_str() {
        Some("mp4") => {
            let mut film = Shoot::new(stage(place)?)?;
            let made = pieces.iter().try_for_each(|piece| match piece {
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
            match made.and_then(|()| film.recorder.develop(file, Taken::Next)) {
                Ok((path, _)) => Ok(Some(path)),
                Err(error) => Err(match film.recorder.rescue(file) {
                    Some(kept) => format!("{} {kept}", sentence(&*error, file)).into(),
                    None => error,
                }),
            }
        }
        Some("wav") => {
            let mut wave = Wave::new(place)?;
            let mut ear = Ear::default();
            for piece in pieces {
                if let Piece::Sound(sound, rate, time) = piece {
                    ear.hear(&sound, rate, time, |sound| Ok(wave.write(sound)?))?;
                }
            }
            Ok(Some(wave.finish(ear.rate(), file, Taken::Next)?))
        }
        _ => {
            let mut page = None;
            for piece in pieces {
                match piece {
                    Piece::Order(Order::Picture(Some(taken), _)) => {
                        let deep = taken.format == Paint::Rgba16f;
                        let write = if deep { keep } else { develop };
                        return Ok(Some(write(&look(&taken)?, file, Taken::Next)?));
                    }
                    Piece::Text(text) => {
                        let page = match &mut page {
                            Some(page) => page,
                            None => page.insert(BufWriter::new(blank(place)?)),
                        };
                        page.write_all(&text)?;
                    }
                    Piece::Order(Order::Finish(_)) => {
                        let Some(page) = page else {
                            return Ok(None);
                        };
                        let page = page.into_inner().map_err(IntoInnerError::into_error)?;
                        return Ok(Some(put(page.into_temp_path(), file, Taken::Next)?));
                    }
                    _ => {}
                }
            }
            Ok(None)
        }
    }
}

struct Shoot {
    recorder: Recorder,
    made: u32,
    _stage: TempDir,
}

impl Shoot {
    fn new(stage: TempDir) -> Result<Self, Failure> {
        let film = FilmFormat {
            fps: FPS,
            size: None,
            rate: USUAL,
            live: true,
        };
        let stop = Interrupt::default();
        let recorder = Recorder::new(film, &stop, stage.path(), Duration::ZERO)?;
        Ok(Self {
            recorder,
            made: 0,
            _stage: stage,
        })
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
