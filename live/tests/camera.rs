use pipewire::{
    self as pw,
    channel::Sender,
    context::ContextRc,
    main_loop::MainLoopRc,
    properties::properties,
    spa::{
        param::{
            ParamType,
            format::{FormatProperties, MediaSubtype, MediaType},
            video::VideoFormat,
        },
        pod::{Object, Pod, Property, Value, serialize::PodSerializer},
        sys,
        utils::{Direction, Fraction, Id, Rectangle, SpaTypes},
    },
    stream::{StreamFlags, StreamRc},
};
use std::{
    fs,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread::{self, JoinHandle, sleep},
    time::{Duration, Instant},
};
use tempfile::TempDir;

const SIZE: Rectangle = Rectangle {
    width: 64,
    height: 16,
};

pub struct Stage {
    servers: Vec<Child>,
    _home: TempDir,
}

impl Stage {
    pub fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path();
        for name in [
            "XDG_RUNTIME_DIR",
            "XDG_CONFIG_HOME",
            "XDG_STATE_HOME",
            "XDG_DATA_HOME",
        ] {
            unsafe { std::env::set_var(name, folder) };
        }
        unsafe {
            std::env::remove_var("PIPEWIRE_REMOTE");
            std::env::remove_var("PIPEWIRE_RUNTIME_DIR");
            std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nowhere");
        }
        fs::create_dir(folder.join("wireplumber")).unwrap();
        fs::create_dir(folder.join("wireplumber/wireplumber.conf.d")).unwrap();
        fs::write(
            folder.join("wireplumber/wireplumber.conf.d/bare.conf"),
            "wireplumber.profiles = { main = { hardware.audio = disabled, hardware.bluetooth = disabled, hardware.video-capture = disabled } }",
        )
        .unwrap();
        let start = |name: &str| {
            let quiet = Command::new(name)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            quiet.unwrap_or_else(|error| panic!("{name}: {error}"))
        };
        let mut servers = vec![start("pipewire")];
        let end = Instant::now() + Duration::from_secs(10);
        while !folder.join("pipewire-0").exists() {
            assert!(Instant::now() < end, "PipeWire does not start");
            sleep(Duration::from_millis(10));
        }
        servers.push(start("wireplumber"));
        Self {
            servers,
            _home: home,
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        for server in self.servers.iter_mut().rev() {
            let _ = server.kill();
            let _ = server.wait();
        }
    }
}

pub struct Camera {
    count: Arc<AtomicU64>,
    end: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

fn object(kind: SpaTypes, id: ParamType, properties: &[(u32, Value)]) -> Vec<u8> {
    let property = |(key, value): &(u32, Value)| Property::new(*key, value.clone());
    let object = Value::Object(Object {
        type_: kind.as_raw(),
        id: id.as_raw(),
        properties: properties.iter().map(property).collect(),
    });
    let sheet = std::io::Cursor::new(vec![]);
    let (sheet, _) = PodSerializer::serialize(sheet, &object).unwrap();
    sheet.into_inner()
}

fn paint(sheet: &mut [u8], number: u64) {
    for (i, pixel) in sheet.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let bit = i % SIZE.width as usize / 4;
        pixel.fill(if number >> bit & 1 == 1 { 255 } else { 0 });
    }
}

fn film(count: &Arc<AtomicU64>, end: pw::channel::Receiver<()>) -> Result<(), pw::Error> {
    pw::init();
    let main = MainLoopRc::new(None)?;
    let quit = main.clone();
    let _end = end.attach(main.loop_(), move |()| quit.quit());
    let core = ContextRc::new(&main, None)?.connect_rc(None)?;
    let words = properties! {
        *pw::keys::MEDIA_CLASS => "Video/Source",
        *pw::keys::NODE_NAME => "counting",
        *pw::keys::NODE_DESCRIPTION => "Counting Camera: Counting C",
    };
    let stream = StreamRc::new(core, "camera", words)?;
    let count = count.clone();
    let _listener = stream
        .add_local_listener::<()>()
        .param_changed(|stream, (), id, format| {
            if id != ParamType::Format.as_raw() || format.is_none() {
                return;
            }
            let [row, size] = [4, 4 * SIZE.height].map(|n| Value::Int((n * SIZE.width) as i32));
            let buffers = object(
                SpaTypes::ObjectParamBuffers,
                ParamType::Buffers,
                &[
                    (sys::SPA_PARAM_BUFFERS_buffers, Value::Int(4)),
                    (sys::SPA_PARAM_BUFFERS_blocks, Value::Int(1)),
                    (sys::SPA_PARAM_BUFFERS_size, size),
                    (sys::SPA_PARAM_BUFFERS_stride, row),
                ],
            );
            stream
                .update_params(&mut [Pod::from_bytes(&buffers).unwrap()])
                .unwrap();
        })
        .process(move |stream, ()| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let data = &mut buffer.datas_mut()[0];
            let number = count.fetch_add(1, Ordering::Relaxed) + 1;
            let sheet = data.data().unwrap();
            paint(sheet, number);
            let size = sheet.len() as u32;
            let chunk = data.chunk_mut();
            *chunk.offset_mut() = 0;
            *chunk.stride_mut() = (4 * SIZE.width) as i32;
            *chunk.size_mut() = size;
        })
        .register()?;
    let id = |id| Value::Id(Id(id));
    let format = object(
        SpaTypes::ObjectParamFormat,
        ParamType::EnumFormat,
        &[
            (
                FormatProperties::MediaType.as_raw(),
                id(MediaType::Video.as_raw()),
            ),
            (
                FormatProperties::MediaSubtype.as_raw(),
                id(MediaSubtype::Raw.as_raw()),
            ),
            (
                FormatProperties::VideoFormat.as_raw(),
                id(VideoFormat::BGRx.as_raw()),
            ),
            (FormatProperties::VideoSize.as_raw(), Value::Rectangle(SIZE)),
            (
                FormatProperties::VideoFramerate.as_raw(),
                Value::Fraction(Fraction { num: 30, denom: 1 }),
            ),
        ],
    );
    stream.connect(
        Direction::Output,
        None,
        StreamFlags::MAP_BUFFERS,
        &mut [Pod::from_bytes(&format).unwrap()],
    )?;
    main.run();
    Ok(())
}

impl Camera {
    pub fn plug() -> Self {
        let count = Arc::new(AtomicU64::new(0));
        let (end, ended) = pw::channel::channel();
        let counted = count.clone();
        let thread = thread::spawn(move || film(&counted, ended).unwrap());
        Self {
            count,
            end,
            thread: Some(thread),
        }
    }

    pub fn count(&self) -> u64 {
        self.count.load(Ordering::Relaxed)
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        let _ = self.end.send(());
        let _ = self.thread.take().unwrap().join();
    }
}
