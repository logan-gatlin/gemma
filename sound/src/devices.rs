use super::RATE;
use cpal::{
    BufferSize, Device, DeviceId, Error, ErrorKind, Host, SampleFormat, StreamConfig,
    SupportedStreamConfig, SupportedStreamConfigRange,
    traits::{DeviceTrait, HostTrait},
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, PoisonError, Weak},
    thread,
    time::{Duration, Instant},
};

const WATCH: Duration = Duration::from_secs(2);

fn known(host: &Host, inputs: bool) -> Option<BTreeMap<String, Device>> {
    let mut known = BTreeMap::new();
    let found: Vec<_> = if inputs {
        host.input_devices().ok()?.collect()
    } else {
        host.output_devices().ok()?.collect()
    };
    for device in found {
        let Ok(about) = device.description() else {
            continue;
        };
        let (name, mut place) = (about.name().trim(), 1);
        let mut full = name.to_owned();
        while known.contains_key(&full) {
            place += 1;
            full = format!("{name} {place}");
        }
        known.insert(full, device);
    }
    Some(known)
}

pub fn devices(inputs: bool) -> Vec<String> {
    let known = named().and_then(|host| known(&host, inputs));
    known.unwrap_or_default().into_keys().collect()
}

pub struct Output {
    pub name: String,
    pub id: String,
    pub channels: Result<u16, String>,
}

#[cfg(target_os = "linux")]
fn hardware() -> BTreeMap<String, Device> {
    let mut ports = BTreeMap::new();
    for device in usual().output_devices().into_iter().flatten() {
        let Ok(id) = device.id() else { continue };
        let Some((card, port)) = id
            .id()
            .strip_prefix("hw:CARD=")
            .and_then(|s| s.split_once(",DEV="))
        else {
            continue;
        };
        if let Ok(n) = card.parse::<u32>() {
            if let Ok(card) = std::fs::read_to_string(format!("/proc/asound/card{n}/id")) {
                let key = format!("hw:CARD={},DEV={port}", card.trim());
                ports.entry(key).or_insert(device);
            }
        } else {
            ports.insert(id.id().to_owned(), device);
        }
    }
    ports
}

struct Destination {
    name: String,
    endpoint: String,
    device: Device,
    direct: bool,
}

fn destinations() -> Vec<Destination> {
    let mut found = vec![];
    for (name, device) in named().and_then(|h| known(&h, false)).unwrap_or_default() {
        if let Ok(id) = device.id() {
            found.push(Destination {
                name,
                endpoint: id.to_string(),
                device,
                direct: false,
            });
        }
    }
    #[cfg(target_os = "linux")]
    for (endpoint, device) in hardware() {
        if let Ok(about) = device.description() {
            found.push(Destination {
                name: about.name().to_owned(),
                endpoint,
                device,
                direct: true,
            });
        }
    }
    found
}

fn width(device: &Device) -> Result<u16, Error> {
    #[cfg(target_os = "linux")]
    if device
        .id()
        .is_ok_and(|id| id.host() == cpal::HostId::PulseAudio)
    {
        return device.default_output_config().map(|c| c.channels());
    }
    if let Ok(configs) = device.supported_output_configs()
        && let Some(width) = configs.map(|c| c.channels()).max()
    {
        return Ok(width);
    }
    device.default_output_config().map(|c| c.channels())
}

pub fn outputs() -> Vec<Output> {
    destinations()
        .into_iter()
        .filter_map(|port| {
            #[cfg(target_os = "linux")]
            let active = super::output::in_use(&port.endpoint);
            #[cfg(not(target_os = "linux"))]
            let active = None;
            let channels = active.map_or_else(|| width(&port.device), Ok);
            if port.direct && active.is_none() && channels.as_ref().is_ok_and(|&n| n < 4) {
                return None;
            }
            Some(Output {
                name: port.name,
                id: port.endpoint,
                channels: channels.map_err(|e| {
                    match e.kind() {
                        ErrorKind::DeviceBusy => "Busy",
                        ErrorKind::PermissionDenied => "Access denied",
                        _ => "Unavailable",
                    }
                    .to_owned()
                }),
            })
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn default_port() -> Option<Device> {
    use alsa_sys::*;
    use std::{ffi::CStr, ptr};
    let mut root = ptr::null_mut();
    let mut pcm = ptr::null_mut();
    unsafe {
        if snd_config_update_ref(&mut root) < 0 {
            return None;
        }
        let found =
            snd_config_search_definition(root, c"pcm".as_ptr(), c"default".as_ptr(), &mut pcm);
        snd_config_unref(root);
        if found < 0 {
            return None;
        }
    }
    let field = |key: &CStr| unsafe {
        let mut value = ptr::null_mut();
        let mut text = ptr::null_mut();
        if snd_config_search(pcm, key.as_ptr(), &mut value) < 0
            || snd_config_get_ascii(value, &mut text) < 0
        {
            return None;
        }
        let result = CStr::from_ptr(text).to_string_lossy().into_owned();
        libc::free(text.cast());
        Some(result)
    };
    let kind = field(c"type");
    let device = field(c"device");
    let card = field(c"card");
    let custom = field(c"server").is_some() || field(c"playback_node").is_some();
    unsafe {
        snd_config_delete(pcm);
    }
    match kind.as_deref()? {
        "pulse" | "pipewire" if !custom => {
            let host = named()?;
            let sink = device.or_else(|| {
                std::env::var("PULSE_SINK")
                    .ok()
                    .filter(|s| !s.is_empty() && s != "@DEFAULT_SINK@")
            });
            if let Some(device) = sink {
                return host
                    .output_devices()
                    .ok()?
                    .find(|d| d.id().is_ok_and(|id| id.id() == device));
            }
            host.default_output_device()
        }
        "hw" => {
            let mut card = card?;
            if let Ok(n) = card.parse::<u32>() {
                card = std::fs::read_to_string(format!("/proc/asound/card{n}/id"))
                    .ok()?
                    .trim()
                    .to_owned();
            }
            let port = device.as_deref().unwrap_or("0");
            hardware().remove(&format!("hw:CARD={card},DEV={port}"))
        }
        _ => None,
    }
}

static PREFERRED: Mutex<[String; 2]> = Mutex::new([String::new(), String::new()]);

pub fn prefer(speakers: &str, microphone: &str) {
    *PREFERRED.lock().unwrap_or_else(PoisonError::into_inner) =
        [speakers, microphone].map(str::to_owned);
}

fn preferred(input: bool) -> Option<Device> {
    let names = PREFERRED.lock().unwrap_or_else(PoisonError::into_inner);
    let name = names[usize::from(input)].clone();
    drop(names);
    if name.is_empty() {
        return None;
    }
    known(&named()?, input)?.remove(&name)
}

pub fn output(name: &str) -> Option<Device> {
    if name.is_empty() {
        if let Some(device) = preferred(false) {
            return Some(device);
        }
        #[cfg(target_os = "linux")]
        if let Some(device) = default_port() {
            return Some(device);
        }

        return usual().default_output_device();
    }
    if let Some((name, endpoint)) = name.split_once('\0') {
        return destinations()
            .into_iter()
            .find(|port| port.name == name && port.endpoint == endpoint)
            .map(|port| port.device);
    }
    known(&named()?, false)?.remove(name)
}

#[cfg(target_os = "linux")]
pub fn playback(name: &str, device: Device) -> Device {
    if name.is_empty()
        && preferred(false).is_none()
        && device
            .id()
            .is_ok_and(|id| id.host() == cpal::HostId::PulseAudio)
        && width(&device).is_ok_and(|n| n <= 2)
        && let Some(default) = usual().default_output_device()
    {
        return default;
    }
    device
}

pub fn input(name: &str) -> Option<Device> {
    if name.is_empty() {
        return preferred(true).or_else(|| usual().default_input_device());
    }
    known(&named()?, true)?.remove(name)
}

pub fn plans(
    usual: Result<SupportedStreamConfig, Error>,
    block: u32,
) -> Vec<(SampleFormat, StreamConfig)> {
    let plan = |channels, sample_rate, buffer_size| StreamConfig {
        channels,
        sample_rate,
        buffer_size,
    };
    let block = BufferSize::Fixed(block);
    let mut plans = vec![(SampleFormat::F32, plan(2, RATE, block))];
    if let Ok(usual) = usual {
        let sizes = [block, BufferSize::Default];
        let usually = |size| plan(usual.channels(), usual.sample_rate(), size);
        plans.extend(sizes.map(|size| (usual.sample_format(), usually(size))));
    }
    plans
}

pub struct Plans {
    pub channels: u16,
    pub candidates: Vec<(SampleFormat, StreamConfig)>,
}

pub fn output_plans(device: &Device, block: u32) -> Result<Plans, Error> {
    let usual = device.default_output_config();
    #[cfg(target_os = "linux")]
    if let Ok(id) = device.id() {
        if id.host() == cpal::HostId::Alsa && id.id() == "default" {
            return Ok(Plans {
                channels: 2,
                candidates: plans(usual, block),
            });
        }
        if id.host() == cpal::HostId::PulseAudio {
            let config = usual?;
            let channels = config.channels();
            let candidates = if channels <= 2 {
                plans(Ok(config), block)
            } else {
                let mut rates = vec![RATE, config.sample_rate(), 44100];
                rates.sort_by_key(|rate| (*rate != RATE, *rate != config.sample_rate()));
                rates.dedup();
                rates
                    .into_iter()
                    .map(|sample_rate| {
                        (
                            SampleFormat::F32,
                            StreamConfig {
                                channels,
                                sample_rate,
                                buffer_size: BufferSize::Fixed(block),
                            },
                        )
                    })
                    .collect()
            };
            return Ok(Plans {
                channels,
                candidates,
            });
        }
    }
    let ranges = match device.supported_output_configs() {
        Ok(configs) => configs.collect::<Vec<_>>(),
        Err(e) if usual.is_err() => return Err(e),
        Err(_) => vec![],
    };
    let channels = ranges
        .iter()
        .map(|c| c.channels())
        .chain(usual.iter().map(|c| c.channels()))
        .max();
    let Some(channels) = channels else {
        return Err(usual.unwrap_err());
    };
    let candidates = if channels <= 2 {
        plans(usual, block)
    } else {
        configurations(usual.ok(), &ranges, block)
    };
    Ok(Plans {
        channels,
        candidates,
    })
}

fn configurations(
    usual: Option<SupportedStreamConfig>,
    ranges: &[SupportedStreamConfigRange],
    block: u32,
) -> Vec<(SampleFormat, StreamConfig)> {
    let preferred = usual.as_ref().map_or(RATE, |c| c.sample_rate());
    let mut candidates = vec![];
    if let Some(c) = usual {
        candidates.push((c.channels(), c.sample_format(), c.sample_rate()));
    }
    for c in ranges {
        for rate in [
            RATE,
            preferred,
            44100,
            88200,
            96000,
            32000,
            176400,
            192000,
            c.min_sample_rate(),
            c.max_sample_rate(),
        ] {
            let rate = rate.clamp(c.min_sample_rate(), c.max_sample_rate());
            candidates.push((c.channels(), c.sample_format(), rate));
        }
    }
    candidates.sort_by_key(|&(channels, format, rate)| {
        (
            std::cmp::Reverse(channels),
            rate != RATE,
            rate != preferred,
            rate.abs_diff(RATE),
            format != SampleFormat::F32,
            format as u32,
        )
    });
    candidates.dedup();
    candidates
        .into_iter()
        .flat_map(|(channels, format, sample_rate)| {
            [BufferSize::Fixed(block), BufferSize::Default].map(|buffer_size| {
                (
                    format,
                    StreamConfig {
                        channels,
                        sample_rate,
                        buffer_size,
                    },
                )
            })
        })
        .collect()
}

pub fn ends(error: &Error) -> bool {
    !matches!(error.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied)
}

#[cfg(target_os = "linux")]
fn usual() -> Host {
    cpal::host_from_id(cpal::HostId::Alsa).unwrap_or_else(|_| cpal::default_host())
}

#[cfg(target_os = "linux")]
fn named() -> Option<Host> {
    cpal::host_from_id(cpal::HostId::PulseAudio).ok()
}

#[cfg(not(target_os = "linux"))]
fn usual() -> Host {
    cpal::default_host()
}

#[cfg(not(target_os = "linux"))]
fn named() -> Option<Host> {
    Some(cpal::default_host())
}

type Status = (Option<DeviceId>, Option<u16>);
struct Snapshot {
    at: Instant,
    names: BTreeMap<String, Status>,
}

type Names = Mutex<Option<Snapshot>>;

pub struct Roster(Arc<Names>);

impl Default for Roster {
    fn default() -> Self {
        let names = Arc::<Names>::default();
        let seen = Arc::downgrade(&names);
        let _ = thread::Builder::new()
            .name("gemma-devices".into())
            .spawn(move || watch(&seen));
        Self(names)
    }
}

impl Roster {
    pub fn changed(
        &self,
        name: &str,
        before: Option<&DeviceId>,
        channels: u16,
        since: Instant,
    ) -> bool {
        let names = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        names.as_ref().is_some_and(|snapshot| {
            snapshot.at >= since
                && match snapshot.names.get(name) {
                    None => true,
                    Some((id, width)) => {
                        before.zip(id.as_ref()).is_some_and(|(a, b)| a != b)
                            || width.is_some_and(|n| n != channels)
                    }
                }
        })
    }
}

fn watch(seen: &Weak<Names>) {
    while seen.strong_count() > 0 {
        let at = Instant::now();
        let mut names = BTreeMap::new();
        for port in destinations() {
            let id = port.device.id().ok();
            let channels = if port.direct {
                None
            } else {
                width(&port.device).ok()
            };
            let status = (id, channels);
            names.insert(format!("{}\0{}", port.name, port.endpoint), status.clone());
            if !port.direct {
                names.insert(port.name, status);
            }
        }
        if let Some(device) = output("") {
            let id = device.id().ok();
            let channels = names
                .values()
                .find(|(known, _)| id.is_some() && *known == id)
                .and_then(|(_, width)| *width);
            #[cfg(target_os = "linux")]
            let channels = channels.map(|n| n.max(2));
            names.insert(String::new(), (id, channels));
        }
        if let Some(seen) = seen.upgrade() {
            *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(Snapshot { at, names });
        }
        thread::sleep(WATCH);
    }
}
