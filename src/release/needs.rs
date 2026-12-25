use ash::vk::{InstanceCreateInfo, PhysicalDeviceType};
use std::{
    env, fmt, fs,
    io::{IsTerminal as _, stderr, stdout},
    process::Command,
};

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

fn cure([debian, fedora, arch, suse]: [&str; 4]) -> String {
    match system() {
        "debian" | "ubuntu" => format!("sudo apt install {debian}"),
        "fedora" => format!("sudo dnf install {fedora}"),
        "arch" => format!("sudo pacman -S {arch}"),
        "suse" | "opensuse" => format!("sudo zypper install {suse}"),
        _ => String::new(),
    }
}

fn with(trouble: &str, packages: [&str; 4]) -> String {
    match cure(packages) {
        cure if cure.is_empty() => trouble.into(),
        cure => format!("{trouble} This installs it: {cure}"),
    }
}

pub fn missing() -> Vec<String> {
    let mut missing = vec![];
    let driver = [
        "mesa-vulkan-drivers",
        "mesa-vulkan-drivers",
        "vulkan-icd-loader vulkan-radeon vulkan-intel",
        "libvulkan1 libvulkan_radeon libvulkan_intel",
    ];
    match vulkan() {
        Vulkan::Missing => missing.push(with(
            "Gemma cannot draw yet. This computer has no Vulkan driver for its graphics card.",
            driver,
        )),
        Vulkan::Slow => {
            let slow =
                "Gemma will be slow. This computer has no Vulkan driver for its graphics card.";
            let cure = if nvidia() {
                " The driver from NVIDIA brings one."
            } else {
                ""
            };
            missing.push(format!("{slow}{cure}"));
        }
        Vulkan::Ready => {}
    }
    let cameras = Command::new(gemma::program("gemma-live"))
        .arg("cameras")
        .output();
    if !cameras.is_ok_and(|done| done.status.success()) {
        let trouble = "Cameras and screens will not work. This computer has no PipeWire.";
        missing.push(with(trouble, ["pipewire wireplumber"; 4]));
    }
    missing
}

fn shows() -> bool {
    let named = |name| env::var_os(name).is_some_and(|name| !name.is_empty());
    let read = stdout().is_terminal() || stderr().is_terminal();
    !read && (named("WAYLAND_DISPLAY") || named("DISPLAY"))
}

fn ask(ways: &[(&str, &[&str])], text: &str) -> Option<bool> {
    ways.iter().find_map(|(program, words)| {
        let done = Command::new(program).args(*words).arg(text).status();
        done.ok().map(|done| done.success())
    })
}

pub fn say(text: &str) {
    println!("{text}");
    if shows() {
        let zenity = ["--info", "--title=Gemma", "--no-markup", "--text"];
        ask(
            &[
                ("zenity", &zenity),
                ("kdialog", &["--title", "Gemma", "--msgbox"]),
                ("notify-send", &["Gemma"]),
            ],
            text,
        );
    }
}

pub fn agreed(text: &str) -> bool {
    let zenity = ["--question", "--title=Gemma", "--no-markup", "--text"];
    let ways: [(&str, &[&str]); 2] = [
        ("zenity", &zenity),
        ("kdialog", &["--title", "Gemma", "--yesno"]),
    ];
    !shows() || ask(&ways, text).unwrap_or(true)
}

pub fn explain(error: &dyn fmt::Display) {
    let undrawn = matches!(vulkan(), Vulkan::Missing).then(|| missing().swap_remove(0));
    say(&undrawn.unwrap_or_else(|| format!("Gemma cannot open its window. {error}")));
}
