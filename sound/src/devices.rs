use super::output::RATE;
use cpal::{
    BufferSize, Device, DeviceId, Error, ErrorKind, Host, SampleFormat, StreamConfig,
    SupportedStreamConfig,
    traits::{DeviceTrait, HostTrait},
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, PoisonError, Weak},
    thread,
    time::Duration,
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

pub fn output(name: &str) -> Option<Device> {
    if name.is_empty() {
        return usual().default_output_device();
    }
    known(&named()?, false)?.remove(name)
}

pub fn input(name: &str) -> Option<Device> {
    if name.is_empty() {
        return usual().default_input_device();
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

type Names = Mutex<Option<BTreeMap<String, Option<DeviceId>>>>;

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
    pub fn changed(&self, name: &str, before: Option<&DeviceId>) -> bool {
        let names = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        names.as_ref().is_some_and(|known| match known.get(name) {
            None => true,
            Some(id) => before.zip(id.as_ref()).is_some_and(|(a, b)| a != b),
        })
    }
}

fn watch(seen: &Weak<Names>) {
    let mut host = named();
    while seen.strong_count() > 0 {
        let known = host
            .as_ref()
            .and_then(|host| known(host, false))
            .or_else(|| {
                host = named();
                known(host.as_ref()?, false)
            });
        let mut names: BTreeMap<_, _> = known
            .unwrap_or_default()
            .into_iter()
            .map(|(name, device)| (name, device.id().ok()))
            .collect();
        if let Some(device) = output("") {
            names.insert(String::new(), device.id().ok());
        }
        if let Some(seen) = seen.upgrade() {
            *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(names);
        }
        thread::sleep(WATCH);
    }
}
