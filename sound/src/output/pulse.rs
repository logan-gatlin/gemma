use super::{DEAF, Playback, Speaker};
use futures::executor::block_on;
use pulseaudio::{
    AsPlaybackSource,
    protocol::{
        PlaybackStreamParams, SampleFormat, SampleSpec,
        stream::{BufferAttr, StreamFlags},
    },
};
use std::{ffi::CString, sync::mpsc, thread, time::Instant};

pub(super) fn start(id: &str, speaker: Speaker, block: u32) -> Option<Playback> {
    let (send, receive) = mpsc::channel();
    let name = CString::new(id).ok()?;
    thread::Builder::new()
        .name("gemma-output".into())
        .spawn(move || {
            let _ = send.send(open(name, speaker, block));
        })
        .ok()?;
    receive.recv_timeout(DEAF).ok()?
}

fn open(name: CString, mut speaker: Speaker, block: u32) -> Option<Playback> {
    let client = pulseaudio::Client::from_env(c"Gemma").ok()?;
    let device = block_on(client.sink_info_by_name(name.clone())).ok()?;
    let channels = speaker.channels;
    if device.name != name || usize::from(device.sample_spec.channels) != channels {
        return None;
    }
    let bytes = block * channels as u32 * 4;
    let params = PlaybackStreamParams {
        sink_name: Some(name),
        sample_spec: SampleSpec {
            format: SampleFormat::Float32Le,
            sample_rate: speaker.rate,
            ..device.sample_spec
        },
        channel_map: device.channel_map,
        flags: StreamFlags {
            no_remap_channels: true,
            no_remix_channels: true,
            no_move: true,
            adjust_latency: true,
            ..Default::default()
        },
        buffer_attr: BufferAttr {
            max_length: 2 * bytes,
            target_length: 2 * bytes,
            minimum_request_length: bytes,
            ..Default::default()
        },
        ..Default::default()
    };
    let spec = params.sample_spec;
    let mut data = vec![0f32; block as usize * channels];
    let play = move |out: &mut [u8]| {
        let len = (out.len() / 4).min(data.len()) / channels * channels;
        speaker.fill(Instant::now(), &mut data[..len]);
        for (bytes, sample) in out.as_chunks_mut::<4>().0.iter_mut().zip(&data[..len]) {
            bytes.copy_from_slice(&sample.to_le_bytes());
        }
        len * 4
    };
    let stream = block_on(client.create_playback_stream(params, play.as_playback_source())).ok()?;
    (stream.sink() == device.index && *stream.sample_spec() == spec)
        .then_some(Playback::Pulse { _stream: stream })
}
