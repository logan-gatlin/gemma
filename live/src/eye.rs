use crate::{
    desk::{Event, Line, Mail},
    shape::{Facts, ROW, Shape, buffers, pod},
};
use pipewire::{
    self as pw,
    core::CoreRc,
    properties::PropertiesBox,
    spa::{
        buffer::{ChunkFlags, Data},
        param::{
            ParamType,
            format::{MediaSubtype, MediaType},
            format_utils::parse_format,
            video::VideoInfoRaw,
        },
        pod::Pod,
        sys,
        utils::Direction,
    },
    stream::{Stream, StreamFlags, StreamListener, StreamRc, StreamState},
    sys::pw_buffer,
};
use serde_json::json;
use std::{cell::RefCell, os::unix::fs::FileExt, path::Path, ptr::null_mut, rc::Rc, slice};
use tempfile::NamedTempFile;
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

struct Sight {
    line: Line,
    shape: Option<Shape>,
    held: *mut pw_buffer,
    asked: bool,
    ring: Option<(NamedTempFile, usize)>,
    told: Option<Facts>,
    bytes: Vec<u8>,
}

pub struct Eye {
    _listener: StreamListener<Rc<RefCell<Sight>>>,
    sight: Rc<RefCell<Sight>>,
    stream: StreamRc,
}

fn plane(data: &Data, at: usize, more: usize) -> Option<&[u8]> {
    let raw = data.as_raw();
    let start = data.chunk().offset() as usize + at;
    if raw.data.is_null() || start.checked_add(more)? > raw.maxsize as usize {
        return None;
    }
    Some(unsafe { slice::from_raw_parts(raw.data.cast::<u8>().add(start), more) })
}

fn region(buffer: *mut sys::spa_buffer) -> Option<[usize; 4]> {
    let region = unsafe {
        sys::spa_buffer_find_meta_data(
            buffer,
            sys::SPA_META_VideoCrop,
            size_of::<sys::spa_meta_region>(),
        )
        .cast::<sys::spa_meta_region>()
        .as_ref()?
        .region
    };
    let [x, y] = [region.position.x, region.position.y].map(|n| usize::try_from(n).ok());
    let (width, height) = (region.size.width as usize, region.size.height as usize);
    (width > 0 && height > 0).then_some([x?, y?, width, height])
}

fn unpack(photo: &[u8], bytes: &mut Vec<u8>) -> Option<Shape> {
    let mut decoder = JpegDecoder::new(ZCursor::new(photo));
    decoder.decode_headers().ok()?;
    let (colours, space) = match decoder.input_colorspace()? {
        ColorSpace::Luma => (1, ColorSpace::Luma),
        _ => (3, ColorSpace::YCbCr),
    };
    decoder.set_options(DecoderOptions::default().jpeg_set_out_colorspace(space));
    let info = decoder.info()?;
    let shape = Shape::jpeg(info.width.into(), info.height.into(), colours);
    bytes.resize(shape.size(), 0);
    decoder.decode_into(bytes).ok()?;
    Some(shape)
}

fn copy(shape: &Shape, buffer: *mut sys::spa_buffer, bytes: &mut Vec<u8>) -> Option<Shape> {
    let datas = unsafe {
        let buffer = &*buffer;
        slice::from_raw_parts(buffer.datas.cast::<Data>(), buffer.n_datas as usize)
    };
    let stride = datas.first()?.chunk().stride();
    let stride = usize::try_from(stride).ok().filter(|stride| *stride > 0);
    let stride = stride.unwrap_or(shape.planes[0].row);
    if shape.pixel > 0
        && let Some([left, top, width, height]) = region(buffer)
        && left + width <= shape.facts.width
        && top + height <= shape.facts.height
    {
        let shape = shape.cropped(width, height);
        gather(&shape, datas, stride, [left, top], bytes)?;
        return Some(shape);
    }
    gather(shape, datas, stride, [0, 0], bytes)?;
    Some(shape.clone())
}

fn gather(
    shape: &Shape,
    datas: &[Data],
    stride: usize,
    [x, y]: [usize; 2],
    bytes: &mut Vec<u8>,
) -> Option<()> {
    bytes.clear();
    let first = shape.planes[0].row;
    let mut below = 0;
    for (i, sheet) in shape.planes.iter().enumerate() {
        let apart = datas.len() >= shape.planes.len();
        let data = datas.get(if apart { i } else { 0 })?;
        let own = usize::try_from(data.chunk().stride()).unwrap_or(0);
        let wide = match (apart, stride) {
            (true, _) if i > 0 && own > 0 => own,
            _ => stride * sheet.row / first,
        };
        if wide < sheet.row {
            return None;
        }
        let start = if apart { 0 } else { below } + y * wide + x * shape.pixel;
        if wide == sheet.row {
            bytes.extend_from_slice(plane(data, start, wide * sheet.rows)?);
        } else {
            for row in 0..sheet.rows {
                bytes.extend_from_slice(plane(data, start + row * wide, sheet.row)?);
            }
        }
        below += wide * sheet.rows;
    }
    Some(())
}

impl Sight {
    fn see(&mut self, stream: &Stream) {
        loop {
            let fresh = unsafe { stream.dequeue_raw_buffer() };
            if fresh.is_null() {
                break;
            }
            let good = unsafe {
                let buffer = &*(*fresh).buffer;
                buffer.n_datas > 0 && {
                    let chunk = (*buffer.datas.cast::<Data>()).chunk();
                    chunk.size() > 0 && !chunk.flags().contains(ChunkFlags::CORRUPTED)
                }
            };
            let old = if good {
                std::mem::replace(&mut self.held, fresh)
            } else {
                fresh
            };
            if !old.is_null() {
                unsafe { stream.queue_raw_buffer(old) };
            }
        }
        self.show(stream);
    }

    fn show(&mut self, stream: &Stream) {
        if !self.asked || self.held.is_null() {
            return;
        }
        let held = std::mem::replace(&mut self.held, null_mut());
        let buffer = unsafe { (*held).buffer };
        let shape = match &self.shape {
            Some(shape) => copy(shape, buffer, &mut self.bytes),
            None => {
                let data = unsafe { &*(*buffer).datas.cast::<Data>() };
                let photo = plane(data, 0, data.chunk().size() as usize);
                photo.and_then(|photo| unpack(photo, &mut self.bytes))
            }
        };
        unsafe { stream.queue_raw_buffer(held) };
        if let Some(shape) = shape
            && self.tell(shape.facts).is_ok()
        {
            self.asked = false;
        }
    }

    fn tell(&mut self, facts: Facts) -> std::io::Result<()> {
        let size = self.bytes.len().next_multiple_of(ROW);
        let mut news = json!({ "picture": true });
        let (ring, known) = match self.ring.take() {
            Some(ring) if ring.1 >= size && ring.1 <= size * 4 => (ring, true),
            _ => {
                let memory = Path::new("/dev/shm");
                let folder = if memory.is_dir() {
                    memory.to_owned()
                } else {
                    std::env::temp_dir()
                };
                let mut name = tempfile::Builder::new();
                (
                    (name.prefix("gemma-live-").tempfile_in(folder)?, size),
                    false,
                )
            }
        };
        let (ring, size) = self.ring.insert(ring);
        let size = *size;
        if !known {
            ring.as_file().set_len(size as u64)?;
            news["ring"] = json!(ring.path());
            news["size"] = size.into();
        }
        ring.as_file().write_all_at(&self.bytes, 0)?;
        if self.told.as_ref() != Some(&facts) {
            news["facts"] = json!(facts);
            self.told = Some(facts);
        }
        self.line.say(news);
        Ok(())
    }

    fn agree(&mut self, format: &Pod) {
        let Ok((MediaType::Video, kind)) = parse_format(format) else {
            return;
        };
        self.shape = None;
        if kind == MediaSubtype::Raw {
            let mut info = VideoInfoRaw::new();
            if info.parse(format).is_err() {
                return;
            }
            let size = info.size();
            self.shape = Shape::raw(info.format(), size.width as usize, size.height as usize);
            if let Some(shape) = self.shape.as_mut().filter(|shape| shape.pixel == 0) {
                let facts = &mut shape.facts;
                match info.color_range() {
                    sys::SPA_VIDEO_COLOR_RANGE_0_255 => facts.full = true,
                    sys::SPA_VIDEO_COLOR_RANGE_16_235 => facts.full = false,
                    _ => {}
                }
                match info.color_matrix() {
                    sys::SPA_VIDEO_COLOR_MATRIX_BT709 => facts.matrix = "bt709",
                    sys::SPA_VIDEO_COLOR_MATRIX_BT601 => facts.matrix = "smpte170m",
                    sys::SPA_VIDEO_COLOR_MATRIX_BT2020 => facts.matrix = "bt2020nc",
                    _ => {}
                }
            }
        }
    }
}

impl Eye {
    pub fn open(
        core: &CoreRc,
        properties: PropertiesBox,
        node: Option<u32>,
        format: &[u8],
        line: Line,
        mail: &Mail,
    ) -> Result<Self, pw::Error> {
        let stream = StreamRc::new(core.clone(), "Gemma", properties)?;
        let live = line.live;
        let sight = Rc::new(RefCell::new(Sight {
            line,
            shape: None,
            held: null_mut(),
            asked: true,
            ring: None,
            told: None,
            bytes: vec![],
        }));
        let (screen, mail) = (node.is_some(), mail.clone());
        let listener = stream
            .add_local_listener_with_user_data(sight.clone())
            .state_changed(move |_, _, old, new| {
                let ended = new == StreamState::Unconnected && old != StreamState::Connecting;
                if ended || matches!(new, StreamState::Error(_)) {
                    mail.put(Event::Lost(live));
                }
            })
            .param_changed(move |stream, sight, id, format| {
                if id == ParamType::Format.as_raw()
                    && let Some(format) = format
                {
                    sight.borrow_mut().agree(format);
                    let wishes = buffers(screen);
                    let mut wishes: Vec<_> = wishes.iter().map(|wish| pod(wish)).collect();
                    let _ = stream.update_params(&mut wishes);
                }
            })
            .remove_buffer(|_, sight, buffer| {
                let held = &mut sight.borrow_mut().held;
                if *held == buffer {
                    *held = null_mut();
                }
            })
            .process(|stream, sight| sight.borrow_mut().see(stream))
            .register()?;
        stream.connect(
            Direction::Input,
            node,
            StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS | StreamFlags::DONT_RECONNECT,
            &mut [pod(format)],
        )?;
        Ok(Self {
            _listener: listener,
            sight,
            stream,
        })
    }

    pub fn next(&self) {
        let mut sight = self.sight.borrow_mut();
        sight.asked = true;
        sight.show(&self.stream);
    }
}
