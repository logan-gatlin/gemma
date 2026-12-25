use crate::editor::plain;
use ash::vk::{InstanceCreateInfo, PhysicalDeviceType};
use std::{fmt, fs, io, process::Command};

#[derive(Clone, Debug)]
pub struct Note {
    pub word: String,
    pub said: String,
    pub cure: Option<String>,
}

impl Note {
    pub fn new(word: impl Into<String>, said: impl Into<String>) -> Self {
        Self {
            word: word.into(),
            said: said.into(),
            cure: None,
        }
    }

    fn cured(self, [debian, fedora, arch, suse]: [&str; 4]) -> Self {
        let cure = match system() {
            "debian" | "ubuntu" => Some(format!("sudo apt install {debian}")),
            "fedora" => Some(format!("sudo dnf install {fedora}")),
            "arch" => Some(format!("sudo pacman -S {arch}")),
            "suse" | "opensuse" => Some(format!("sudo zypper install {suse}")),
            _ => None,
        };
        Self { cure, ..self }
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said)?;
        let cure = self.cure.iter();
        cure.into_iter()
            .try_for_each(|cure| write!(f, " This installs it: {cure}"))
    }
}

pub fn because(trouble: &str, error: io::Error) -> String {
    let error = plain(error).to_string();
    format!("{trouble}. {}.", error.trim_end_matches('.'))
}

enum Vulkan {
    Missing,
    Slow,
    Ready,
}

fn vulkan() -> Vulkan {
    let look = || unsafe {
        let entry = ash::Entry::load().ok()?;
        let instance = entry.create_instance(&InstanceCreateInfo::default(), None);
        let instance = instance.ok()?;
        let cards = instance.enumerate_physical_devices().unwrap_or_default();
        let kinds = cards.iter().map(|card| {
            let card = instance.get_physical_device_properties(*card);
            card.device_type
        });
        let kinds: Vec<_> = kinds.collect();
        instance.destroy_instance(None);
        Some(kinds)
    };
    let kinds = look().unwrap_or_default();
    if kinds.is_empty() {
        Vulkan::Missing
    } else if kinds.iter().all(|kind| *kind == PhysicalDeviceType::CPU) {
        Vulkan::Slow
    } else {
        Vulkan::Ready
    }
}

fn nvidia() -> bool {
    let cards = fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten();
    let makers =
        cards.filter_map(|card| fs::read_to_string(card.path().join("device/vendor")).ok());
    makers.into_iter().any(|maker| maker.trim() == "0x10de")
}

fn system() -> &'static str {
    let text = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let line = |key: &str| {
        let mut lines = text.lines();
        lines.find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
    };
    let names = [line("ID"), line("ID_LIKE")].map(Option::unwrap_or_default);
    let names = names.join(" ").replace('"', "");
    let known = ["debian", "ubuntu", "fedora", "arch", "suse", "opensuse"];
    let mut names = names.split_whitespace();
    names
        .find_map(|name| known.into_iter().find(|known| *known == name))
        .unwrap_or_default()
}

pub fn missing() -> Vec<Note> {
    let mut missing = vec![];
    let undrawn = "This computer has no Vulkan driver for its graphics card.";
    match vulkan() {
        Vulkan::Missing => {
            let note = Note::new("No driver", format!("Gemma cannot draw yet. {undrawn}"));
            missing.push(note.cured([
                "mesa-vulkan-drivers",
                "mesa-vulkan-drivers",
                "vulkan-icd-loader vulkan-radeon vulkan-intel",
                "libvulkan1 libvulkan_radeon libvulkan_intel",
            ]));
        }
        Vulkan::Slow => {
            let cure = if nvidia() {
                " The driver from NVIDIA brings one."
            } else {
                ""
            };
            let slow = format!("Gemma will be slow. {undrawn}{cure}");
            missing.push(Note::new("No driver", slow));
        }
        Vulkan::Ready => {}
    }
    let cameras = Command::new(gemma::program("gemma-live"))
        .arg("cameras")
        .output();
    if !cameras.is_ok_and(|done| done.status.success()) {
        let trouble = "Cameras and screens will not work. This computer has no PipeWire.";
        missing.push(Note::new("No PipeWire", trouble).cured(["pipewire wireplumber"; 4]));
    }
    missing
}

pub fn explain(error: &dyn fmt::Display) {
    let undrawn = matches!(vulkan(), Vulkan::Missing).then(|| missing().swap_remove(0));
    let undrawn = undrawn.map(|note| note.to_string());
    let trouble = undrawn.unwrap_or_else(|| format!("Gemma cannot open its window. {error}"));
    gemma_start::say("Gemma", &trouble);
}
