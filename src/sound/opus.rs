use super::clip::CHUNK;
use ropus::{Channels, DecodeMode, Decoder};
use symphonia::core::{codecs::audio::AudioCodecParameters, packet::Packet};

const RATE: u32 = 48_000;

pub struct Opus {
    decoder: Box<Decoder>,
    gain: i32,
}

fn decoder(gain: i32) -> Option<Box<Decoder>> {
    let mut decoder = Decoder::new(RATE, Channels::Stereo).ok()?;
    decoder.set_gain(gain).ok()?;
    Some(Box::new(decoder))
}

impl Opus {
    pub fn new(params: &AudioCodecParameters) -> Option<Self> {
        let head = params.extra_data.as_deref()?;
        let gain = i32::from(i16::from_le_bytes(*head.get(16..)?.first_chunk()?));
        let decoder = (*head.get(18)? == 0).then(|| decoder(gain))??;
        Some(Self { decoder, gain })
    }

    pub fn reset(&mut self) {
        if let Some(decoder) = decoder(self.gain) {
            self.decoder = decoder;
        }
    }

    pub fn decode(&mut self, packet: &Packet, out: &mut Vec<f32>) -> bool {
        out.resize(2 * CHUNK, 0.);
        let frames = self
            .decoder
            .decode_float(packet.data.as_ref(), out, DecodeMode::Normal);
        let Ok(frames) = frames else {
            return false;
        };
        let [start, end] = [packet.trim_start, packet.trim_end].map(|n| n.get() as usize);
        out.truncate(2 * frames.saturating_sub(end));
        out.drain(..(2 * start).min(out.len()));
        true
    }
}
