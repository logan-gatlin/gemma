use std::{
    fs,
    io::{BufRead as _, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread::{self, sleep},
    time::{Duration, Instant},
};
use x11rb::{
    CURRENT_TIME, NONE,
    connection::{Connection as _, RequestConnection as _},
    protocol::{
        Event,
        damage::{ConnectionExt as _, ReportLevel},
        randr::{self, ConnectionExt as _},
        xkb::{self, ConnectionExt as _},
        xproto::{
            BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConfigureWindowAux, ConnectionExt as _,
            ImageFormat, InputFocus, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT,
            MapState, ModMask,
        },
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

pub const SIZE: [u16; 2] = [1600, 1000];
const TILE: usize = 16;
const RATE: Duration = Duration::from_millis(1);

pub type Spot = [f32; 2];
pub type Does<T> = Result<T, String>;

pub fn why(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[derive(Clone, PartialEq)]
pub struct Shot(pub Vec<u8>);

impl Shot {
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        let at = (y * usize::from(SIZE[0]) + x) * 4;
        [self.0[at + 2], self.0[at + 1], self.0[at]]
    }

    fn near(&self, other: &Self, [x, y]: [usize; 2], by: [isize; 2]) -> bool {
        let own = self.pixel(x, y);
        let [x, y] = [x as isize + by[0], y as isize + by[1]];
        (y - 1..=y + 1).any(|b| {
            (x - 1..=x + 1).any(|a| {
                let inside = a >= 0 && b >= 0 && a < SIZE[0] as isize && b < SIZE[1] as isize;
                inside && {
                    let theirs = other.pixel(a as usize, b as usize);
                    (0..3).all(|i| own[i].abs_diff(theirs[i]) <= 28)
                }
            })
        })
    }

    pub fn differs(
        &self,
        other: &Self,
        [left, top, right, bottom]: [usize; 4],
        by: [isize; 2],
    ) -> f64 {
        let tiles = (top..bottom)
            .step_by(TILE)
            .flat_map(|y| (left..right).step_by(TILE).map(move |x| [x, y]));
        let wrong = tiles.map(|[x, y]| {
            let all = (y..(y + TILE).min(bottom))
                .flat_map(|y| (x..(x + TILE).min(right)).map(move |x| [x, y]));
            let wrong = all.filter(|at| !(self.near(other, *at, by) && other.has(self, *at, by)));
            wrong.count() as f64 / (TILE * TILE) as f64
        });
        wrong.fold(0., f64::max)
    }

    fn has(&self, own: &Self, [x, y]: [usize; 2], by: [isize; 2]) -> bool {
        let [a, b] = [x as isize + by[0], y as isize + by[1]];
        let inside = a >= 0 && b >= 0 && a < SIZE[0] as isize && b < SIZE[1] as isize;
        inside && self.near(own, [a as usize, b as usize], by.map(|n| -n))
    }

    pub fn keep(&self, path: &std::path::Path, [left, top, right, bottom]: [usize; 4]) {
        let (wide, tall) = (right - left, bottom - top);
        let picture = image::RgbImage::from_fn(wide as u32, tall as u32, |x, y| {
            image::Rgb(self.pixel(left + x as usize, top + y as usize))
        });
        if let Err(error) = picture.save(path) {
            eprintln!("{}: {error}", path.display());
        }
    }
}

pub fn no_card() -> bool {
    !(128..136).any(|at| {
        let maker = fs::read_to_string(format!("/sys/class/drm/renderD{at}/device/vendor"));
        maker.is_ok_and(|maker| ["0x10de", "0x1002", "0x8086"].contains(&maker.trim()))
    })
}

pub fn dies_with_us(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    let ends = || match unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    };
    unsafe { command.pre_exec(ends) };
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    Shared,
}

impl Kind {
    pub fn best() -> Self {
        let there = ["mutter", "Xwayland", "dbus-run-session"];
        let there = there.map(|name| Path::new("/usr/bin").join(name).exists());
        if !no_card() && there == [true; 3] {
            Self::Shared
        } else {
            Self::Plain
        }
    }

    pub fn said(self) -> &'static str {
        match self {
            Self::Plain if no_card() => "Xvfb",
            Self::Plain => "Xvfb, which copies every frame through the processor",
            Self::Shared => "Xwayland in a mutter of its own, which takes frames from the card",
        }
    }
}

struct Desk {
    session: Child,
    place: tempfile::TempDir,
}

impl Drop for Desk {
    fn drop(&mut self) {
        unsafe { libc::killpg(self.session.id() as i32, libc::SIGTERM) };
        for _ in 0..40 {
            if matches!(self.session.try_wait(), Ok(Some(_))) {
                break;
            }
            sleep(Duration::from_millis(50));
        }
        unsafe { libc::killpg(self.session.id() as i32, libc::SIGKILL) };
        let _ = self.session.wait();
    }
}

impl Desk {
    fn open() -> Does<Self> {
        use std::os::unix::{fs::PermissionsExt as _, process::CommandExt as _};
        let [wide, tall] = SIZE;
        let place = tempfile::Builder::new()
            .prefix("gemma-desk-")
            .tempdir_in("/var/tmp")
            .map_err(why)?;
        let run = place.path().join("run");
        fs::create_dir(&run).map_err(why)?;
        fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).map_err(why)?;
        let mut session = Command::new("/usr/bin/dbus-run-session");
        session.args(["--", "/usr/bin/mutter", "--headless", "--wayland"]);
        session.args(["--no-x11", "--wayland-display", SHELF]);
        session.args(["--virtual-monitor", &format!("{wide}x{tall}@60")]);
        session.env_clear().env("PATH", "/usr/bin:/bin");
        session.env("HOME", place.path()).env("LANG", "C.UTF-8");
        session
            .env("XDG_RUNTIME_DIR", &run)
            .env("GIO_USE_VFS", "local");
        session.env("GSETTINGS_BACKEND", "memory");
        session.stdin(Stdio::null()).stdout(Stdio::null());
        session.stderr(Stdio::null()).process_group(0);
        dies_with_us(&mut session);
        let session = session.spawn().map_err(|e| format!("mutter: {e}"))?;
        let desk = Self { session, place };
        for _ in 0..200 {
            if run.join(SHELF).exists() {
                return Ok(desk);
            }
            sleep(Duration::from_millis(50));
        }
        Err("mutter opens no screen".into())
    }
}

const SHELF: &str = "feel-0";

pub struct Screen {
    server: Child,
    _desk: Option<Desk>,
    pub name: String,
    wire: RustConnection,
    root: u32,
    keys: (u8, usize, Vec<u32>),
    frames: Arc<Mutex<Vec<Instant>>>,
    at: Mutex<Spot>,
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

impl Screen {
    pub fn open(kind: Kind) -> Does<Self> {
        let [wide, tall] = SIZE;
        let desk = (kind == Kind::Shared).then(Desk::open).transpose()?;
        let mut server = Command::new(match &desk {
            Some(_) => "Xwayland",
            None => "Xvfb",
        });
        server.args(["-displayfd", "1", "-noreset", "-nolisten", "tcp"]);
        server.args(["-dpi", "96"]);
        if let Some(desk) = &desk {
            server.args(["-fullscreen", "-geometry", &format!("{wide}x{tall}")]);
            server.env("XDG_RUNTIME_DIR", desk.place.path().join("run"));
            server.env("WAYLAND_DISPLAY", SHELF);
        } else {
            server.args(["-screen", "0", &format!("{wide}x{tall}x24")]);
        }
        server.stdout(Stdio::piped()).stderr(Stdio::null());
        dies_with_us(&mut server);
        let mut server = server.spawn().map_err(|e| format!("X: {e}"))?;
        let mut name = String::new();
        let told = server.stdout.take().ok_or("The screen says nothing")?;
        BufReader::new(told).read_line(&mut name).map_err(why)?;
        let name = format!(":{}", name.trim());
        let (wire, number) = x11rb::connect(Some(&name)).map_err(why)?;
        let root = wire.setup().roots[number].root;
        let (low, high) = (wire.setup().min_keycode, wire.setup().max_keycode);
        let keys = wire.get_keyboard_mapping(low, high - low + 1);
        let keys = keys.map_err(why)?.reply().map_err(why)?;
        let screen = Self {
            server,
            _desk: desk,
            keys: (low, keys.keysyms_per_keycode.into(), keys.keysyms),
            frames: Arc::default(),
            at: Mutex::new([0., 0.]),
            name,
            wire,
            root,
        };
        if kind == Kind::Plain {
            screen.beat_at(60)?;
        }
        let known = screen.wire.xkb_use_extension(1, 0);
        known.map_err(why)?.reply().map_err(why)?;
        screen.watch()?;
        Ok(screen)
    }

    fn beat_at(&self, rate: u32) -> Does<()> {
        let [wide, tall] = SIZE;
        let mode = randr::ModeInfo {
            width: wide,
            height: tall,
            dot_clock: u32::from(wide) * u32::from(tall) * rate,
            hsync_start: wide,
            hsync_end: wide,
            htotal: wide,
            vsync_start: tall,
            vsync_end: tall,
            vtotal: tall,
            name_len: 4,
            ..Default::default()
        };
        let made = self.wire.randr_create_mode(self.root, mode, b"feel");
        let mode = made.map_err(why)?.reply().map_err(why)?.mode;
        let held = self.wire.randr_get_screen_resources(self.root);
        let held = held.map_err(why)?.reply().map_err(why)?;
        let output = *held.outputs.first().ok_or("The screen has no output")?;
        let crtc = *held.crtcs.first().ok_or("The screen has no lines")?;
        let added = self.wire.randr_add_output_mode(output, mode);
        added.map_err(why)?.check().map_err(why)?;
        let set = self.wire.randr_set_crtc_config(
            crtc,
            CURRENT_TIME,
            held.config_timestamp,
            0,
            0,
            mode,
            randr::Rotation::ROTATE0,
            &[output],
        );
        set.map_err(why)?.reply().map_err(why)?;
        Ok(())
    }

    fn watch(&self) -> Does<()> {
        let (wire, _) = x11rb::connect(Some(&self.name)).map_err(why)?;
        let known = wire.extension_information(x11rb::protocol::damage::X11_EXTENSION_NAME);
        known.map_err(why)?.ok_or("The screen has no DAMAGE")?;
        wire.damage_query_version(1, 1)
            .map_err(why)?
            .reply()
            .map_err(why)?;
        let damage = wire.generate_id().map_err(why)?;
        wire.damage_create(damage, self.root, ReportLevel::RAW_RECTANGLES)
            .map_err(why)?
            .check()
            .map_err(why)?;
        let frames = self.frames.clone();
        thread::spawn(move || {
            while let Ok(event) = wire.wait_for_event() {
                let Event::DamageNotify(event) = event else {
                    continue;
                };
                if event.area.width < 200 || event.area.height < 16 {
                    continue;
                }
                let now = Instant::now();
                let mut frames = frames.lock().unwrap();
                match frames.last_mut() {
                    Some(last) if now - *last < Duration::from_millis(3) => *last = now,
                    _ => frames.push(now),
                }
            }
        });
        Ok(())
    }

    pub fn frames(&self, from: Instant, to: Instant) -> Vec<Instant> {
        let frames = self.frames.lock().unwrap();
        let own = frames.iter().filter(|at| **at >= from && **at <= to);
        own.copied().collect()
    }

    pub fn pixel(&self, [x, y]: Spot) -> Does<[u8; 3]> {
        let taken = self.wire.get_image(
            ImageFormat::Z_PIXMAP,
            self.root,
            x as i16,
            y as i16,
            1,
            1,
            !0,
        );
        let reply = taken.map_err(why)?.reply().map_err(why)?;
        Ok(Shot(reply.data).pixel(0, 0))
    }

    pub fn shot(&self) -> Does<Shot> {
        let [wide, tall] = SIZE;
        let taken = (self.wire).get_image(ImageFormat::Z_PIXMAP, self.root, 0, 0, wide, tall, !0);
        Ok(Shot(taken.map_err(why)?.reply().map_err(why)?.data))
    }

    pub fn still(&self, quiet: Duration, most: Duration) -> Does<(Shot, Instant)> {
        let begun = Instant::now();
        let mut last = (self.shot()?, begun);
        loop {
            sleep(Duration::from_millis(8));
            let now = Instant::now();
            let shot = self.shot()?;
            if shot != last.0 {
                last = (shot, now);
            }
            if now - last.1 >= quiet || now - begun >= most {
                return Ok(last);
            }
        }
    }

    pub fn fill(&self) -> Does<()> {
        for _ in 0..600 {
            let tree = self.wire.query_tree(self.root).map_err(why)?;
            for window in tree.reply().map_err(why)?.children.into_iter().rev() {
                let state = self.wire.get_window_attributes(window).map_err(why)?;
                let shape = self.wire.get_geometry(window).map_err(why)?;
                let (Ok(state), Ok(shape)) = (state.reply(), shape.reply()) else {
                    continue;
                };
                if state.map_state != MapState::VIEWABLE || shape.width < 300 {
                    continue;
                }
                let [wide, tall] = SIZE.map(u32::from);
                let whole = ConfigureWindowAux::new().x(0).y(0).width(wide).height(tall);
                self.wire.configure_window(window, &whole).map_err(why)?;
                let focus = InputFocus::POINTER_ROOT;
                (self.wire.set_input_focus(focus, window, CURRENT_TIME)).map_err(why)?;
                return self.wire.sync().map_err(why);
            }
            sleep(Duration::from_millis(50));
        }
        Err("No window opens".into())
    }

    fn send(&self, kind: u8, detail: u8, [x, y]: Spot) -> Does<()> {
        let [x, y] = [x, y].map(|n| n.round() as i16);
        let sent = self.wire.xtest_fake_input(kind, detail, 0, NONE, x, y, 0);
        sent.map_err(why)?;
        self.wire.flush().map_err(why)
    }

    pub fn at(&self) -> Spot {
        *self.at.lock().unwrap()
    }

    pub fn jump(&self, to: Spot) -> Does<()> {
        *self.at.lock().unwrap() = to;
        self.send(MOTION_NOTIFY_EVENT, 0, to)
    }

    pub fn trace(&self, ms: u64, way: impl Fn(f32) -> Spot) -> Does<()> {
        self.follow(ms, 1, way)
    }

    pub fn follow(&self, ms: u64, every: usize, way: impl Fn(f32) -> Spot) -> Does<()> {
        let begun = Instant::now();
        let mut last = self.at().map(f32::round);
        for step in (1..=ms).step_by(every) {
            let due = begun + RATE * step as u32;
            sleep(due.saturating_duration_since(Instant::now()));
            let to = way(step as f32 / ms as f32);
            if to.map(f32::round) != last {
                last = to.map(f32::round);
                self.jump(to)?;
            }
        }
        Ok(())
    }

    pub fn glide(&self, to: Spot, ms: u64) -> Does<()> {
        let from = self.at();
        self.trace(ms, |t| {
            let t = t * t * t * (t * (t * 6. - 15.) + 10.);
            [0, 1].map(|i| from[i] + (to[i] - from[i]) * t)
        })
    }

    pub fn button(&self, button: u8, down: bool) -> Does<()> {
        let kind = [BUTTON_RELEASE_EVENT, BUTTON_PRESS_EVENT][usize::from(down)];
        self.send(kind, button, [0.; 2])
    }

    pub fn click(&self, button: u8) -> Does<()> {
        self.button(button, true)?;
        sleep(Duration::from_millis(60));
        self.button(button, false)
    }

    fn code(&self, name: &str) -> Does<(u8, bool)> {
        let sign = match name {
            "ctrl" => 0xffe3,
            "shift" => 0xffe1,
            "enter" => 0xff0d,
            "escape" => 0xff1b,
            "tab" => 0xff09,
            "delete" => 0xffff,
            "backspace" => 0xff08,
            "space" => 0x20,
            "end" => 0xff57,
            one if one.chars().count() == 1 => one.chars().next().unwrap() as u32,
            other => return Err(format!("There is no key {other}")),
        };
        let (low, wide, all) = &self.keys;
        let at = all.chunks(*wide).enumerate().find_map(|(at, own)| {
            let level = own.iter().take(2).position(|own| *own == sign)?;
            Some((low + at as u8, level == 1))
        });
        at.ok_or(format!("The keyboard has no {name}"))
    }

    fn holds(&self, codes: &[u8]) -> Does<()> {
        if self._desk.is_none() {
            return Ok(());
        }
        let mut mods = ModMask::from(0u8);
        for (name, mask) in [("ctrl", ModMask::CONTROL), ("shift", ModMask::SHIFT)] {
            if codes.contains(&self.code(name)?.0) {
                mods |= mask;
            }
        }
        let all = ModMask::CONTROL | ModMask::SHIFT;
        let core = xkb::ID::USE_CORE_KBD.into();
        let (group, none) = (xkb::Group::from(0u8), ModMask::from(0u8));
        let held = (self.wire).xkb_latch_lock_state(core, all, mods, false, group, none, false, 0);
        held.map_err(why)?.check().map_err(why)
    }

    pub fn key(&self, chord: &str) -> Does<()> {
        let names: Vec<_> = match chord {
            "+" => vec!["+"],
            chord => chord.split('+').collect(),
        };
        let mut codes = vec![];
        for name in names {
            let (code, shifted) = self.code(name)?;
            if shifted {
                codes.push(self.code("shift")?.0);
            }
            codes.push(code);
        }
        let (last, held) = codes.split_last().ok_or("There is no key")?;
        for code in held {
            self.send(KEY_PRESS_EVENT, *code, [0.; 2])?;
        }
        self.holds(held)?;
        self.send(KEY_PRESS_EVENT, *last, [0.; 2])?;
        sleep(Duration::from_millis(25));
        self.holds(&[])?;
        for code in codes.iter().rev() {
            self.send(KEY_RELEASE_EVENT, *code, [0.; 2])?;
        }
        Ok(())
    }

    pub fn wheel(&self, steps: i32) -> Does<()> {
        let button = if steps > 0 { 4 } else { 5 };
        for _ in 0..steps.abs() {
            self.button(button, true)?;
            self.button(button, false)?;
            sleep(Duration::from_millis(28));
        }
        Ok(())
    }
}
