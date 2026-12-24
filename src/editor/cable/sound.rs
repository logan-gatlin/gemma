use rodio::{Decoder, DeviceSinkBuilder, Source};
use std::{io::Cursor, sync::mpsc, thread, time::Duration};

#[derive(Clone, Copy)]
pub(super) enum Click {
    Seat,
    Release,
}

impl Click {
    fn source(self) -> impl Source {
        let wav: &[u8] = match self {
            Self::Seat => include_bytes!("../../../assets/cables/seat.wav"),
            Self::Release => include_bytes!("../../../assets/cables/release.wav"),
        };
        Decoder::new_wav(Cursor::new(wav)).expect("embedded cable sound must be a valid WAV")
    }
}

#[derive(Default)]
pub(super) struct Audio(Option<mpsc::SyncSender<Click>>);

impl Audio {
    pub fn play(&mut self, click: Click) {
        if let Some(tx) = &self.0 {
            match tx.try_send(click) {
                Ok(()) | Err(mpsc::TrySendError::Full(_)) => return,
                Err(mpsc::TrySendError::Disconnected(_)) => (),
            }
        }
        let (tx, rx) = mpsc::sync_channel::<Click>(4);
        let _ = tx.try_send(click);
        self.0 = Some(tx);
        let _ = thread::Builder::new()
            .name("cable sounds".into())
            .spawn(move || {
                let Ok(mut stream) = DeviceSinkBuilder::open_default_sink() else {
                    return;
                };
                stream.log_on_drop(false);
                while let Ok(sound) = rx.recv_timeout(Duration::from_secs(15)) {
                    stream.mixer().add(sound.source());
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_are_distinct_bounded_and_decay_to_silence() {
        let [seat, release] = [Click::Seat, Click::Release].map(|click| {
            let source = click.source();
            let (channels, rate) = (source.channels().get(), source.sample_rate().get());
            assert_eq!((channels, rate), (1, 48_000));
            source.collect::<Vec<_>>()
        });
        assert_ne!(seat, release);
        for wave in [seat, release] {
            let peak = |s: &[f32]| s.iter().fold(0_f32, |m, n| m.max(n.abs()));
            assert!(wave.iter().all(|n| n.is_finite()));
            assert!((0.1..0.8).contains(&peak(&wave)));
            assert!(peak(&wave[wave.len() - 96..]) < 0.002);
        }
    }
}
