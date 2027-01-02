pub mod still;
mod still_psd;
pub mod video;

use ffmpeg_sys_next::*;
use serde::Serialize;
use std::{
    collections::VecDeque,
    ffi::{CStr, CString, c_int, c_void},
    mem,
    path::{Path, PathBuf},
    ptr::{null, null_mut, without_provenance_mut},
    slice,
    sync::mpsc::{Receiver, channel},
    thread,
};

#[cfg(windows)]
mod input;

pub const END: f64 = 1e300;
const STRANGE: &str = "This file is not a film that Gemma can read";
const EMPTY: &str = "This file has no picture";
const SMALL: i32 = 1 << 20;
const ROW: usize = 8192;
const NEAR: f64 = 0.5;
const FAR: f64 = 3.;
const AGAIN: c_int = AVERROR(EAGAIN);

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Part {
    start: usize,
    row: usize,
    step: i32,
    shift: i32,
    depth: i32,
    across: i32,
    down: i32,
}

#[derive(Clone, Serialize)]
pub struct Facts {
    pub unrated: bool,
    pub seconds: f64,
    pub rate: f64,
    pub width: i32,
    pub height: i32,
    pub aspect: f64,
    pub turn: i32,
    pub alpha: bool,
    pub full: bool,
    pub matrix: String,
    pub primaries: String,
    pub curve: String,
    pub siting: [f64; 2],
}

impl Part {
    pub fn rgba(facts: &Facts) -> (Vec<Self>, usize) {
        let (parts, size) =
            lay((AVPixelFormat::AV_PIX_FMT_RGBA, facts.width, facts.height)).unwrap();
        (parts, size.next_multiple_of(ROW))
    }
}

struct Frame(*mut AVFrame);

impl Frame {
    fn new() -> Self {
        Self(unsafe { av_frame_alloc() })
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe { av_frame_free(&mut self.0) }
    }
}

unsafe fn bytes<'a>(start: *const u8, size: i32) -> &'a [u8] {
    match size {
        1.. => unsafe { slice::from_raw_parts(start, size as usize) },
        _ => &[],
    }
}

struct Packet(*mut AVPacket);

unsafe impl Send for Packet {}

impl Packet {
    fn new() -> Self {
        Self(unsafe { av_packet_alloc() })
    }

    fn bytes(&self) -> &[u8] {
        unsafe { bytes((*self.0).data, (*self.0).size) }
    }

    fn renews(&self, about: &AVCodecParameters) -> bool {
        let told = unsafe { bytes(about.extradata, about.extradata_size) };
        let (place, kind): (_, fn(u8) -> bool) = match about.codec_id {
            AVCodecID::AV_CODEC_ID_H264 => (4, |head| head & 31 == 5),
            AVCodecID::AV_CODEC_ID_HEVC => (21, |head| matches!(head >> 1 & 63, 19 | 20)),
            AVCodecID::AV_CODEC_ID_VP8
            | AVCodecID::AV_CODEC_ID_VP9
            | AVCodecID::AV_CODEC_ID_AV1 => {
                return unsafe { (*self.0).flags } & AV_PKT_FLAG_KEY != 0;
            }
            _ => return false,
        };
        let (Some(1), Some(wide)) = (told.first(), told.get(place)) else {
            return false;
        };
        let wide = usize::from(wide & 3) + 1;
        let mut rest = self.bytes();
        while let Some((size, after)) = rest.split_at_checked(wide) {
            let size = size
                .iter()
                .fold(0, |sum, byte| sum << 8 | usize::from(*byte));
            if after.first().is_some_and(|head| kind(*head)) {
                return true;
            }
            rest = after.get(size..).unwrap_or_default();
        }
        false
    }
}

impl Clone for Packet {
    fn clone(&self) -> Self {
        Self(unsafe { av_packet_clone(self.0) })
    }
}

impl Drop for Packet {
    fn drop(&mut self) {
        unsafe { av_packet_free(&mut self.0) }
    }
}

struct Codec(*mut AVCodecContext);

unsafe impl Send for Codec {}

impl Drop for Codec {
    fn drop(&mut self) {
        unsafe { avcodec_free_context(&mut self.0) }
    }
}

impl Codec {
    fn new(codec: *const AVCodec, stream: *const AVStream) -> Self {
        unsafe {
            let made = Self(avcodec_alloc_context3(codec));
            avcodec_parameters_to_context(made.0, (*stream).codecpar);
            (*made.0).max_pixels = 1 << 26;
            (*made.0).pkt_timebase = (*stream).time_base;
            (*made.0).flags |= AV_CODEC_FLAG_COPY_OPAQUE as i32;
            made
        }
    }

    fn threaded(self, kind: i32) -> Option<Self> {
        unsafe { ((*self.0).thread_count, (*self.0).thread_type) = (0, kind) };
        self.open()
    }

    fn open(self) -> Option<Self> {
        let opened = unsafe { avcodec_open2(self.0, (*self.0).codec, null_mut()) };
        (opened >= 0).then_some(self)
    }

    fn send(&self, packet: Option<&Packet>) -> c_int {
        unsafe { avcodec_send_packet(self.0, packet.map_or(null(), |packet| packet.0)) }
    }

    fn receive(&self, frame: &Frame) -> c_int {
        unsafe { avcodec_receive_frame(self.0, frame.0) }
    }

    fn flush(&self) {
        unsafe { avcodec_flush_buffers(self.0) }
    }

    fn only(&self, key: &Packet) -> Option<Frame> {
        let frame = Frame::new();
        self.send(Some(key));
        self.send(None);
        let got = self.receive(&frame);
        self.flush();
        (got >= 0).then_some(frame)
    }

    fn on_card(self, key: &Packet) -> Option<Self> {
        unsafe {
            (*self.0).hw_device_ctx = device((*self.0).codec)?;
            (*self.0).get_format = Some(choose);
            (*self.0).thread_count = 1;
        }
        let codec = self.open()?;
        let shown = codec.only(key)?;
        let there = unsafe { !(*shown.0).hw_frames_ctx.is_null() };
        let here = Frame::new();
        (there && unsafe { av_hwframe_transfer_data(here.0, shown.0, 0) } >= 0).then_some(codec)
    }
}

struct Source {
    unrated: bool,
    format: *mut AVFormatContext,
    stream: *mut AVStream,
    packet: Packet,
    #[cfg(windows)]
    input: Option<input::Input>,
}

impl Drop for Source {
    fn drop(&mut self) {
        unsafe { avformat_close_input(&mut self.format) }
    }
}

struct Turn {
    at: f64,
    card: Codec,
    packets: VecDeque<Packet>,
}

pub struct Reader {
    mask: Option<Box<Reader>>,
    selected: i32,
    path: PathBuf,
    source: Source,
    codec: Codec,
    own: *const AVCodec,
    on_card: bool,
    first: Packet,
    clear: bool,
    coming: Option<Receiver<Option<Codec>>>,
    card: Option<Codec>,
    turn: Option<Turn>,
    again: VecDeque<Packet>,
    renews: bool,
    gave: bool,
    lap: usize,
    lap_shown: usize,
    fresh: Frame,
    pending: Option<(f64, Frame)>,
    plain: Frame,
    fitted: Frame,
    scaler: *mut SwsContext,
    unit: f64,
    zero: i64,
    frame_time: f64,
    pub begins: f64,
    last: f64,
    sought: f64,
    shape: (AVPixelFormat, i32, i32),
    pub size: usize,
    pub facts: Facts,
}

impl Drop for Reader {
    fn drop(&mut self) {
        unsafe { sws_free_context(&mut self.scaler) }
    }
}

fn pixel_format(frame: *const AVFrame) -> AVPixelFormat {
    unsafe { mem::transmute::<c_int, AVPixelFormat>((*frame).format) }
}

fn about<'a>(format: AVPixelFormat) -> &'a AVPixFmtDescriptor {
    unsafe { &*av_pix_fmt_desc_get(format) }
}

fn lay((format, width, height): (AVPixelFormat, i32, i32)) -> Option<(Vec<Part>, usize)> {
    let (mut rows, mut starts, mut heights) = ([0; 4], [null_mut(); 4], [0; 4]);
    let (starts, lines) = (starts.as_mut_ptr(), rows.as_mut_ptr());
    let size = unsafe { av_image_fill_arrays(starts, lines, null(), format, width, height, 1) };
    let wide = rows.map(|row| row as isize);
    unsafe { av_image_fill_plane_sizes(heights.as_mut_ptr(), format, height, wide.as_ptr()) };
    let about = about(format);
    let colours = about.flags & AV_PIX_FMT_FLAG_RGB as u64 == 0 && about.nb_components > 2;
    let parts = about.comp[..about.nb_components.into()].iter().enumerate();
    let parts = parts.map(|(i, part)| {
        let small = colours && (i == 1 || i == 2);
        Part {
            start: heights[..part.plane as usize].iter().sum::<usize>() + part.offset as usize,
            row: rows[part.plane as usize] as usize,
            step: part.step,
            shift: part.shift,
            depth: part.depth,
            across: if small { about.log2_chroma_w.into() } else { 0 },
            down: if small { about.log2_chroma_h.into() } else { 0 },
        }
    });
    Some((parts.collect(), usize::try_from(size).ok()?))
}

unsafe extern "C" fn keep(_: *mut c_void, _: *mut u8) {}

fn word(name: *const std::ffi::c_char) -> String {
    if name.is_null() {
        return "unknown".into();
    }
    unsafe { CStr::from_ptr(name) }.to_string_lossy().into()
}

fn tag(tags: *const AVDictionary, name: &CStr) -> Option<String> {
    let entry = unsafe { av_dict_get(tags, name.as_ptr(), null(), 0) };
    (!entry.is_null()).then(|| word(unsafe { (*entry).value }))
}

unsafe extern "C" fn choose(
    codec: *mut AVCodecContext,
    offered: *const AVPixelFormat,
) -> AVPixelFormat {
    unsafe {
        let mut at = offered;
        while *at != AVPixelFormat::AV_PIX_FMT_NONE {
            let about = av_pix_fmt_desc_get(*at);
            let device = (*(*(*codec).hw_device_ctx).data.cast::<AVHWDeviceContext>()).type_;
            if (*about).flags & AV_PIX_FMT_FLAG_HWACCEL as u64 != 0
                && configs((*codec).codec).any(|(kind, format)| kind == device && format == *at)
            {
                return *at;
            }
            at = at.add(1);
        }
        avcodec_default_get_format(codec, offered)
    }
}

fn configs(codec: *const AVCodec) -> impl Iterator<Item = (AVHWDeviceType, AVPixelFormat)> {
    (0..)
        .map_while(move |i| unsafe { avcodec_get_hw_config(codec, i).as_ref() })
        .filter(|config| config.methods & AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32 != 0)
        .map(|config| (config.device_type, config.pix_fmt))
}

fn device(codec: *const AVCodec) -> Option<*mut AVBufferRef> {
    configs(codec).find_map(|(kind, _)| {
        let mut device = null_mut();
        let made = unsafe { av_hwdevice_ctx_create(&mut device, kind, null(), null_mut(), 0) };
        (made >= 0).then_some(device)
    })
}

pub fn sequence(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| CString::new(name.as_encoded_bytes()).ok())
        .is_some_and(|name| unsafe { av_filename_number_test(name.as_ptr()) != 0 })
        && !path.is_file()
}

pub fn identify(path: &Path) -> Option<&'static str> {
    let mut source = Source::open(path).ok()?;
    unsafe {
        let mut audio = false;
        let mut video = None;
        for &stream in source.streams() {
            let codec = &*(*stream).codecpar;
            if codec.codec_type == AVMediaType::AVMEDIA_TYPE_AUDIO {
                audio = true;
            }
            if codec.codec_type == AVMediaType::AVMEDIA_TYPE_VIDEO
                && (*stream).disposition & AV_DISPOSITION_ATTACHED_PIC == 0
            {
                video.get_or_insert(stream);
            }
        }
        let Some(stream) = video else {
            return audio.then_some("sound");
        };
        let brand = tag((*source.format).metadata, c"major_brand");
        if matches!(brand.as_deref(), Some("avif" | "avis")) {
            return Some(if source.animation().is_some() {
                "film"
            } else {
                "image"
            });
        }
        let format = word((*(*source.format).iformat).name);
        if matches!(format.as_str(), "gif" | "apng" | "webp_anim") {
            source.stream = stream;
            source.read()?;
            return Some(if source.read().is_some() {
                "film"
            } else {
                "image"
            });
        }
        Some(if format.ends_with("_pipe") || format == "image2" {
            "image"
        } else {
            "film"
        })
    }
}

fn sequence_rate(path: &Path) -> Option<CString> {
    use std::io::Read as _;
    let pattern = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let mut name = vec![0; pattern.as_bytes().len() + 32];
    let header = (0..5).find_map(|n| {
        let result = unsafe {
            av_get_frame_filename(
                name.as_mut_ptr().cast(),
                name.len() as i32,
                pattern.as_ptr(),
                n,
            )
        };
        if result < 0 {
            return None;
        }
        let file = CStr::from_bytes_until_nul(&name).ok()?.to_str().ok()?;
        let mut bytes = Vec::new();
        std::fs::File::open(file)
            .ok()?
            .take(65536)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    })?;
    let tag = b"framesPerSecond";
    let start = header.windows(tag.len()).position(|s| s == tag)? + tag.len();
    let rest = &header[start..];
    let (num, den) = if let Some(bytes) = rest.strip_prefix(b"\0rational\0\x08\0\0\0") {
        (
            u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?),
            u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?),
        )
    } else {
        let text = rest.strip_prefix(b"=")?;
        let n = text
            .iter()
            .take_while(|c| c.is_ascii_digit() || **c == b'/')
            .count();
        let (a, b) = std::str::from_utf8(&text[..n]).ok()?.split_once('/')?;
        (a.parse().ok()?, b.parse().ok()?)
    };
    if !(0.01..=1000.).contains(&(f64::from(num) / f64::from(den))) {
        return None;
    }
    CString::new(format!("{num}/{den}")).ok()
}

impl Source {
    fn open(path: &Path) -> Result<Self, String> {
        let name = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| STRANGE)?;
        let mut source = Self {
            unrated: false,
            format: null_mut(),
            stream: null_mut(),
            packet: Packet::new(),
            #[cfg(windows)]
            input: if sequence(path) {
                None
            } else {
                Some(input::Input::open(path).ok_or(STRANGE)?)
            },
        };
        unsafe {
            #[cfg(windows)]
            if let Some(input) = &source.input {
                source.format = avformat_alloc_context();
                if source.format.is_null() {
                    return Err(STRANGE.into());
                }
                (*source.format).pb = input.0;
            }
            let mut options = null_mut();
            let format = if sequence(path) {
                let rate = sequence_rate(path);
                source.unrated = rate.is_none();
                av_dict_set(
                    &mut options,
                    c"framerate".as_ptr(),
                    rate.as_deref().unwrap_or(c"60").as_ptr(),
                    0,
                );
                av_dict_set(
                    &mut options,
                    c"pattern_type".as_ptr(),
                    c"sequence".as_ptr(),
                    0,
                );
                av_find_input_format(c"image2".as_ptr())
            } else {
                null()
            };
            let opened =
                avformat_open_input(&mut source.format, name.as_ptr(), format, &mut options);
            av_dict_free(&mut options);
            if opened < 0
                || !source.told() && avformat_find_stream_info(source.format, null_mut()) < 0
            {
                return Err(STRANGE.into());
            }
        }
        Ok(source)
    }

    fn streams(&self) -> &[*mut AVStream] {
        match unsafe { (*self.format).nb_streams } {
            0 => &[],
            count => unsafe { slice::from_raw_parts((*self.format).streams, count as usize) },
        }
    }

    fn told(&self) -> bool {
        let about = |stream: &*mut AVStream| unsafe { (&**stream, &*(**stream).codecpar) };
        let mut films = (self.streams().iter().map(about))
            .filter(|(_, codec)| codec.codec_type == AVMediaType::AVMEDIA_TYPE_VIDEO);
        let (Some((stream, codec)), None) = (films.next(), films.next()) else {
            return false;
        };
        word(unsafe { (*(*self.format).iformat).name }).starts_with("mov,")
            && stream.nb_frames > 0
            && codec.width > 0
            && codec.extradata_size > 0
            && matches!(
                codec.codec_id,
                AVCodecID::AV_CODEC_ID_H264
                    | AVCodecID::AV_CODEC_ID_HEVC
                    | AVCodecID::AV_CODEC_ID_VP9
                    | AVCodecID::AV_CODEC_ID_AV1
            )
    }

    fn animation(&self) -> Option<(i32, Option<i32>)> {
        unsafe {
            let brand = tag((*self.format).metadata, c"major_brand")?;
            if !matches!(brand.as_str(), "avif" | "avis") {
                return None;
            }
            let mut color = None;
            let mut alpha = None;
            for &stream in self.streams() {
                let codec = &*(*stream).codecpar;
                if codec.codec_id != AVCodecID::AV_CODEC_ID_AV1 || (*stream).nb_frames <= 1 {
                    continue;
                }
                if [
                    AVPixelFormat::AV_PIX_FMT_GRAY8,
                    AVPixelFormat::AV_PIX_FMT_GRAY10LE,
                    AVPixelFormat::AV_PIX_FMT_GRAY12LE,
                    AVPixelFormat::AV_PIX_FMT_GRAY16LE,
                ]
                .iter()
                .any(|p| *p as i32 == codec.format)
                {
                    alpha = Some((*stream).index);
                } else if color.is_none() {
                    color = Some((*stream).index);
                }
            }
            Some((color?, alpha))
        }
    }

    fn choose(&mut self, selected: i32) -> Result<(*const AVCodec, bool), String> {
        unsafe {
            let mut codec = null();
            let kind = AVMediaType::AVMEDIA_TYPE_VIDEO;
            let index = av_find_best_stream(self.format, kind, selected, -1, &mut codec, 0);
            if index < 0 {
                return Err(if index == AVERROR_DECODER_NOT_FOUND {
                    "FFmpeg cannot decode the picture of this file".into()
                } else {
                    EMPTY.into()
                });
            }
            self.stream = self.streams()[index as usize];
            if (*self.stream).disposition & AV_DISPOSITION_ATTACHED_PIC != 0 {
                return Err(EMPTY.into());
            }
            for stream in self.streams() {
                if *stream != self.stream {
                    (**stream).discard = AVDiscard::AVDISCARD_ALL;
                }
            }
            let own = match (*(*self.stream).codecpar).codec_id {
                AVCodecID::AV_CODEC_ID_VP9 => Some(c"libvpx-vp9"),
                AVCodecID::AV_CODEC_ID_VP8 => Some(c"libvpx"),
                _ => None,
            };
            let clear = tag((*self.stream).metadata, c"alpha_mode").is_some_and(|mode| mode == "1");
            if let Some(name) = own.filter(|_| clear) {
                let named = avcodec_find_decoder_by_name(name.as_ptr());
                if !named.is_null() {
                    codec = named;
                }
            }
            Ok((codec, clear))
        }
    }

    fn seek(&self, stamp: i64, most: i64) -> bool {
        unsafe {
            let index = (*self.stream).index;
            avformat_seek_file(self.format, index, i64::MIN, stamp, most, 0) >= 0
        }
    }

    fn read(&self) -> Option<Packet> {
        unsafe {
            while av_read_frame(self.format, self.packet.0) >= 0 {
                let ours = (*self.packet.0).stream_index == (*self.stream).index;
                let packet = ours.then(|| self.packet.clone());
                av_packet_unref(self.packet.0);
                if packet.is_some() {
                    return packet;
                }
            }
        }
        None
    }
}

impl Reader {
    pub fn open(path: &Path) -> Result<(Self, Option<Picture>), String> {
        let source = Source::open(path)?;
        let (selected, mask) = source.animation().unwrap_or((-1, None));
        let (mut reader, first) = Self::track(path, source, selected)?;
        if let Some(index) = mask {
            let (alpha, _) = Self::track(path, Source::open(path)?, index)?;
            if alpha.shape.1 != reader.shape.1 || alpha.shape.2 != reader.shape.2 {
                return Err(STRANGE.into());
            }
            reader.facts.alpha = true;
            reader.clear = true;
            reader.size += alpha.size;
            reader.mask = Some(Box::new(alpha));
        }
        Ok((reader, first))
    }

    fn track(
        path: &Path,
        mut source: Source,
        selected: i32,
    ) -> Result<(Self, Option<Picture>), String> {
        let (own, clear) = source.choose(selected)?;
        let kind = word(unsafe { (*(*source.format).iformat).name });
        let duration = if matches!(kind.as_str(), "apng" | "webp_anim") {
            let mut ticks = 0i64;
            for frame in 0..=1_000_000 {
                let Some(packet) = source.read() else { break };
                if frame == 1_000_000 {
                    return Err("There are too many frames in this animation".into());
                }
                ticks = ticks.saturating_add(unsafe { (*packet.0).duration }.max(0));
            }
            source = Source::open(path)?;
            source.choose(selected)?;
            (ticks > 0).then_some(ticks as f64 * unsafe { av_q2d((*source.stream).time_base) })
        } else {
            None
        };
        let stream = source.stream;
        let unrated = source.unrated;
        let first = source.read().ok_or(STRANGE)?;
        let still = Codec::new(own, stream)
            .threaded(FF_THREAD_SLICE)
            .and_then(|codec| codec.only(&first));
        let codec = Codec::new(own, stream)
            .threaded(FF_THREAD_FRAME)
            .ok_or(STRANGE)?;
        let renews = first.renews(unsafe { &*(*stream).codecpar });
        let shown = still.as_ref().map_or(null_mut(), |still| still.0);
        let mut reader = unsafe {
            let about = (*stream).codecpar;
            let whole = &*source.format;
            let unit = av_q2d((*stream).time_base);
            let rate = av_q2d(av_guess_frame_rate(source.format, stream, null_mut()));
            let rate = if rate.is_finite() && rate > 0. {
                rate
            } else {
                25.
            };
            let late = (*whole.iformat).flags & AVFMT_TS_DISCONT != 0;
            let zero = if matches!(kind.as_str(), "mpeg" | "flv" | "asf")
                && (*stream).start_time != AV_NOPTS_VALUE
            {
                (*stream).start_time
            } else if late && whole.start_time != AV_NOPTS_VALUE {
                (whole.start_time as f64 / f64::from(AV_TIME_BASE) / unit).round() as i64
            } else {
                0
            };
            let duration = if kind == "mpeg" && whole.duration > 0 {
                Some(whole.duration as f64 / f64::from(AV_TIME_BASE))
            } else {
                duration
            };
            let seconds = duration
                .or_else(|| film_length::picture_seconds(path))
                .or_else(|| {
                    let lasts = (*stream).duration;
                    (lasts > 0).then_some(lasts as f64 * unit)
                })
                .or_else(|| {
                    let lasts = whole.duration;
                    (lasts > 0).then(|| lasts as f64 / f64::from(AV_TIME_BASE))
                });
            let aspect = av_q2d(av_guess_sample_aspect_ratio(source.format, stream, shown));
            let turned = av_packet_side_data_get(
                (*about).coded_side_data,
                (*about).nb_coded_side_data,
                AVPacketSideDataType::AV_PKT_DATA_DISPLAYMATRIX,
            );
            let turn = turned.as_ref().map_or(0., |turned| {
                av_display_rotation_get(turned.data.cast::<i32>())
            });
            Self {
                path: path.to_owned(),
                mask: None,
                selected,
                source,
                codec,
                own,
                on_card: false,
                first,
                clear,
                coming: None,
                card: None,
                turn: None,
                again: VecDeque::new(),
                renews,
                gave: false,
                lap: 0,
                lap_shown: 0,
                fresh: Frame::new(),
                pending: None,
                plain: Frame::new(),
                fitted: Frame::new(),
                scaler: sws_alloc_context(),
                unit,
                zero,
                frame_time: 1. / rate,
                begins: 0.,
                last: 0.,
                sought: 0.,
                shape: (AVPixelFormat::AV_PIX_FMT_NONE, 0, 0),
                size: 0,
                facts: Facts {
                    unrated,
                    seconds: seconds.unwrap_or(0.),
                    rate,
                    width: 0,
                    height: 0,
                    aspect: if aspect.is_finite() && aspect > 0. {
                        aspect
                    } else {
                        1.
                    },
                    turn: if turn.is_finite() {
                        (-turn / 90.).round() as i32 & 3
                    } else {
                        0
                    },
                    alpha: false,
                    full: false,
                    matrix: String::new(),
                    primaries: String::new(),
                    curve: String::new(),
                    siting: [0., 0.5],
                },
            }
        };
        if let Some(still) = still {
            reader.begins = reader.time(&still);
            reader.describe(&still)?;
            return Ok((reader, Some(Picture(still))));
        }
        reader.again.push_back(reader.first.clone());
        reader.fill();
        let (from, frame) = reader.pending.take().ok_or(STRANGE)?;
        reader.begins = from;
        reader.describe(&frame)?;
        reader.pending = Some((-END, frame));
        Ok((reader, None))
    }

    pub fn call_card(&mut self) {
        unsafe {
            let about = &*(*self.source.stream).codecpar;
            let codec = match about.codec_id {
                AVCodecID::AV_CODEC_ID_AV1 => avcodec_find_decoder_by_name(c"av1".as_ptr()),
                _ => self.own,
            };
            let small = about.width * about.height <= SMALL;
            if self.clear || small || codec.is_null() || configs(codec).next().is_none() {
                return;
            }
            let (tell, coming) = channel();
            let (codec, first) = (Codec::new(codec, self.source.stream), self.first.clone());
            thread::spawn(move || tell.send(codec.on_card(&first)));
            self.coming = Some(coming);
        }
    }

    fn arrived(&mut self) -> Option<Codec> {
        let card = self.coming.as_ref()?.try_recv().ok()?;
        self.coming = None;
        card
    }

    fn take_card(&mut self, card: Codec) {
        (self.codec, self.on_card) = (card, true);
    }

    pub fn leave_card(&mut self) -> bool {
        if !self.on_card {
            return false;
        }
        let own = Codec::new(self.own, self.source.stream).threaded(FF_THREAD_FRAME);
        self.codec = own.expect("the decoder that opened this film");
        (self.on_card, self.pending) = (false, None);
        true
    }

    fn describe(&mut self, Frame(frame): &Frame) -> Result<(), String> {
        let frame = *frame;
        unsafe {
            let mut format = pixel_format(frame);
            let odd = AV_PIX_FMT_FLAG_BE
                | AV_PIX_FMT_FLAG_PAL
                | AV_PIX_FMT_FLAG_BITSTREAM
                | AV_PIX_FMT_FLAG_FLOAT
                | AV_PIX_FMT_FLAG_BAYER
                | AV_PIX_FMT_FLAG_XYZ;
            let mut about = about(format);
            let facts = &mut self.facts;
            facts.matrix = word(av_color_space_name((*frame).colorspace));
            facts.full = (*frame).color_range == AVColorRange::AVCOL_RANGE_JPEG
                || about.flags & AV_PIX_FMT_FLAG_RGB as u64 != 0
                || word(about.name).starts_with("yuvj");
            if about.flags & odd as u64 != 0 {
                format = AVPixelFormat::AV_PIX_FMT_GBRAP16LE;
                about = self::about(format);
                facts.full = true;
            }
            if about.flags & AV_PIX_FMT_FLAG_RGB as u64 != 0 {
                facts.matrix = "gbr".into();
            }
            facts.primaries = word(av_color_primaries_name((*frame).color_primaries));
            facts.curve = word(av_color_transfer_name((*frame).color_trc));
            facts.alpha = about.flags & AV_PIX_FMT_FLAG_ALPHA as u64 != 0;
            let (mut x, mut y) = (0, 0);
            if av_chroma_location_enum_to_pos(&mut x, &mut y, (*frame).chroma_location) >= 0 {
                facts.siting = [f64::from(x) / 256., f64::from(y) / 256.];
            }
            let (width, height) = ((*frame).width, (*frame).height);
            (facts.width, facts.height) = (width, height);
            self.shape = (format, width, height);
        }
        self.size = lay(self.shape).ok_or(STRANGE)?.1.next_multiple_of(ROW);
        Ok(())
    }

    fn time(&self, frame: &Frame) -> f64 {
        match unsafe { (*frame.0).best_effort_timestamp } {
            AV_NOPTS_VALUE => self.last + self.frame_time,
            at => (at - self.zero) as f64 * self.unit,
        }
    }

    fn over(&mut self) -> Option<Packet> {
        if !self.renews || !self.gave || self.coming.is_some() || self.turn.is_some() {
            return None;
        }
        let first = unsafe { (*self.first.0).pts };
        self.source.seek(self.zero, i64::MAX);
        let packet = self.source.read()?;
        if unsafe { (*packet.0).pts } != first || packet.bytes() != self.first.bytes() {
            return None;
        }
        (self.gave, self.lap) = (false, self.lap + 1);
        Some(packet)
    }

    fn feed(&mut self) -> c_int {
        let packet = (self.again.pop_front())
            .or_else(|| self.source.read())
            .or_else(|| self.over());
        if let Some(packet) = &packet {
            unsafe { (*packet.0).opaque = without_provenance_mut(self.lap) };
        }
        let sent = self.codec.send(packet.as_ref());
        let Some(packet) = packet else { return sent };
        let (at, flags) = unsafe { ((*packet.0).pts, (*packet.0).flags) };
        if self.turn.is_none()
            && self.again.is_empty()
            && at != AV_NOPTS_VALUE
            && flags & AV_PKT_FLAG_KEY != 0
            && let Some(card) = self.arrived()
        {
            self.turn = Some(Turn {
                at: (at - self.zero) as f64 * self.unit,
                card,
                packets: VecDeque::new(),
            });
        }
        if let Some(turn) = &mut self.turn {
            turn.packets.push_back(packet);
        }
        sent
    }

    fn turn_to_card(&mut self, mut turn: Turn) {
        let frame = Frame::new();
        loop {
            match turn.card.receive(&frame) {
                0 if self.time(&frame) < turn.at => {}
                0 if self.time(&frame) == self.time(&self.fresh) => break,
                AGAIN => match turn.packets.pop_front() {
                    Some(packet) if turn.card.send(Some(&packet)) >= 0 => {}
                    Some(_) => return,
                    None => return self.card = Some(turn.card),
                },
                _ => return,
            }
        }
        if self.plain(frame.0).is_ok() {
            (self.fresh, self.again) = (frame, turn.packets);
            self.take_card(turn.card);
        }
    }

    fn decode(&mut self) -> Option<f64> {
        loop {
            let told = match self.codec.receive(&self.fresh) {
                0 => {
                    self.gave = true;
                    self.last = self.time(&self.fresh);
                    if let Some(turn) = self.turn.take_if(|turn| turn.at <= self.last) {
                        self.turn_to_card(turn);
                    }
                    return Some(self.last);
                }
                AVERROR_EOF if self.gave => return None,
                AGAIN => self.feed(),
                told => told,
            };
            if told < 0 && self.leave_card() || told == AVERROR_EOF {
                return None;
            }
        }
    }

    fn fill(&mut self) -> bool {
        let carded = self.on_card;
        self.pending = self
            .decode()
            .map(|at| (at, mem::replace(&mut self.fresh, Frame::new())));
        if let Some((from, frame)) = &mut self.pending {
            let lap = unsafe { (*frame.0).opaque }.addr();
            if mem::replace(&mut self.lap_shown, lap) != lap {
                self.sought = 0.;
                if *from <= self.begins {
                    *from = -END;
                } else {
                    (self.renews, self.pending) = (false, None);
                }
            }
        }
        self.on_card || !carded
    }

    pub fn next(&mut self) -> Option<(f64, f64, Picture)> {
        let (from, frame) = self.pending.take()?;
        if !self.fill() {
            return None;
        }
        let to = match self.pending {
            Some((at, _)) if at != -END => at.max(from),
            _ => END,
        };
        Some((from, to, Picture(frame)))
    }

    fn key(&self, at: f64, flags: i32) -> Option<f64> {
        let stamp = self.zero + (at / self.unit) as i64;
        let entry =
            unsafe { avformat_index_get_entry_from_timestamp(self.source.stream, stamp, flags) };
        let entry = unsafe { entry.as_ref() }?;
        Some((entry.timestamp - self.zero) as f64 * self.unit)
    }

    pub fn leads_to(&self, goal: f64) -> bool {
        let Some((from, _)) = self.pending else {
            return false;
        };
        let from = from.max(0.);
        let skips = goal > self.sought + NEAR
            && self
                .key(goal, AVSEEK_FLAG_BACKWARD)
                .is_some_and(|key| key > from + NEAR);
        let unknown = goal > from.max(self.sought) + FAR && self.key(goal, 0).is_none();
        from <= goal.max(0.) && !skips && !unknown
    }

    pub fn seek(&mut self, goal: f64) -> Result<(), String> {
        let goal = goal.clamp(0., self.facts.seconds.max(0.));
        let turning = self.turn.take().map(|turn| turn.card);
        let kept = turning.or_else(|| self.card.take());
        if let Some(card) = kept.or_else(|| self.arrived()) {
            self.take_card(card);
        }
        let mut back = 0.;
        loop {
            let to = goal - back;
            let start = to <= 0.;
            let stamp = self.zero + (to.max(0.) / self.unit) as i64;
            let most = if start { i64::MAX } else { stamp };
            self.codec.flush();
            self.again.clear();
            (self.gave, self.lap_shown) = (false, self.lap);
            let moved = self.source.seek(stamp, most);
            self.pending = None;
            if moved && !self.fill() {
                continue;
            }
            if start
                && self
                    .pending
                    .as_ref()
                    .is_none_or(|(from, _)| *from > self.begins)
            {
                self.source = Source::open(&self.path)?;
                self.source.choose(self.selected)?;
                self.codec.flush();
                self.gave = false;
                if !self.fill() {
                    continue;
                }
            }
            if start && let Some((from, _)) = &mut self.pending {
                *from = -END;
            }
            match &self.pending {
                Some((from, _)) if *from <= goal => {
                    self.sought = goal;
                    return Ok(());
                }
                None if start => return Err(STRANGE.into()),
                _ => back = if back == 0. { NEAR } else { back * 2. },
            }
        }
    }

    fn plain(&mut self, frame: *mut AVFrame) -> Result<*mut AVFrame, String> {
        unsafe {
            if (*frame).hw_frames_ctx.is_null() {
                return Ok(frame);
            }
            av_frame_unref(self.plain.0);
            if av_hwframe_transfer_data(self.plain.0, frame, 0) < 0 {
                return Err("The graphics card gave no picture".into());
            }
            av_frame_copy_props(self.plain.0, frame);
            av_frame_apply_cropping(self.plain.0, AV_FRAME_CROP_UNALIGNED as i32);
            Ok(self.plain.0)
        }
    }

    fn layout(&self, format: AVPixelFormat) -> Option<Vec<Part>> {
        let (own, width, height) = self.shape;
        let (parts, size) = lay((format, width, height))?;
        let (one, other) = (about(format), about(own));
        let kind = |about: &AVPixFmtDescriptor| {
            let depths = about.comp.map(|part| part.depth);
            (
                about.nb_components,
                about.log2_chroma_w,
                about.log2_chroma_h,
                depths,
            )
        };
        let odd = (AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB) as u64;
        let alike = (one.flags | other.flags) & odd == 0 && kind(one) == kind(other);
        (format == own || alike && size <= self.size).then_some(parts)
    }

    fn fetch(&self, frame: *const AVFrame, bytes: &mut [u8]) -> Option<Vec<Part>> {
        unsafe {
            let from = &*frame;
            let frames = from.hw_frames_ctx.as_ref()?.data;
            let format = (*frames.cast::<AVHWFramesContext>()).sw_format;
            let (_, width, height) = self.shape;
            if (from.width, from.height, from.crop_top, from.crop_left) != (width, height, 0, 0) {
                return None;
            }
            let parts = self.layout(format)?;
            let goal = Frame::new();
            let to = &mut *goal.0;
            (to.format, to.width, to.height) = (format as i32, width, height);
            let (planes, rows) = (to.data.as_mut_ptr(), to.linesize.as_mut_ptr());
            av_image_fill_arrays(planes, rows, bytes.as_ptr(), format, width, height, 1);
            to.buf[0] =
                av_buffer_create(bytes.as_mut_ptr(), bytes.len(), Some(keep), null_mut(), 0);
            (av_hwframe_transfer_data(to, frame, 0) >= 0).then_some(parts)
        }
    }

    fn mask_at(&mut self, picture: &Picture) -> Result<Option<(&mut Reader, Picture)>, String> {
        let time = self.time(&picture.0);
        let Some(mask) = &mut self.mask else {
            return Ok(None);
        };
        if !mask.leads_to(time) {
            mask.seek(time)?;
        }
        loop {
            let (_, end, alpha) = mask.next().ok_or(STRANGE)?;
            if end > time {
                return Ok(Some((mask, alpha)));
            }
        }
    }

    pub fn write(&mut self, picture: &Picture, bytes: &mut Vec<u8>) -> Result<Vec<Part>, String> {
        let mut parts = self.planes(picture, bytes)?;
        if let Some((mask, alpha)) = self.mask_at(picture)? {
            let offset = bytes.len() - mask.size;
            let mut data = Vec::new();
            let mut plane = mask.planes(&alpha, &mut data)?[0];
            plane.start += offset;
            bytes[offset..].copy_from_slice(&data);
            parts.push(plane);
        }
        Ok(parts)
    }

    fn planes(&mut self, picture: &Picture, bytes: &mut Vec<u8>) -> Result<Vec<Part>, String> {
        bytes.resize(self.size, 0);
        if let Some(parts) = self.fetch(picture.0.0, bytes) {
            return Ok(parts);
        }
        let mut frame = self.plain(picture.0.0)?;
        let (mut format, width, height) = self.shape;
        unsafe {
            let same = ((*frame).width, (*frame).height) == (width, height);
            let found = pixel_format(frame);
            let mut parts = same.then(|| self.layout(found)).flatten();
            if parts.is_some() {
                format = found;
            } else {
                let fitted = self.fitted.0;
                av_frame_unref(fitted);
                av_frame_copy_props(fitted, frame);
                (*fitted).format = format as i32;
                ((*fitted).width, (*fitted).height) = (width, height);
                if self.facts.matrix == "gbr" {
                    (*fitted).colorspace = AVColorSpace::AVCOL_SPC_RGB;
                    (*fitted).color_range = AVColorRange::AVCOL_RANGE_JPEG;
                }
                if sws_scale_frame(self.scaler, fitted, frame) < 0 {
                    return Err(STRANGE.into());
                }
                frame = fitted;
                parts = self.layout(format);
            }
            av_image_copy_to_buffer(
                bytes.as_mut_ptr(),
                self.size as i32,
                (*frame).data.as_ptr().cast(),
                (*frame).linesize.as_ptr(),
                format,
                width,
                height,
                1,
            );
            parts.ok_or(STRANGE.into())
        }
    }

    pub fn shrink(
        &mut self,
        picture: &Picture,
        [width, height]: [i32; 2],
        bytes: &mut Vec<u8>,
    ) -> Result<(), String> {
        let frame = self.plain(picture.0.0)?;
        let size = width.max(0) as usize * height.max(0) as usize * 4;
        bytes.resize(size, 0);
        unsafe {
            let small = self.fitted.0;
            av_frame_unref(small);
            (*small).format = AVPixelFormat::AV_PIX_FMT_BGRA as i32;
            ((*small).width, (*small).height) = (width, height);
            (*self.scaler).flags = SwsFlags::SWS_AREA as u32;
            if sws_scale_frame(self.scaler, small, frame) < 0 {
                return Err(STRANGE.into());
            }
            av_image_copy_to_buffer(
                bytes.as_mut_ptr(),
                size as i32,
                (*small).data.as_ptr().cast(),
                (*small).linesize.as_ptr(),
                AVPixelFormat::AV_PIX_FMT_BGRA,
                width,
                height,
                1,
            );
        }
        if let Some((mask, alpha)) = self.mask_at(picture)? {
            let mut data = Vec::new();
            mask.shrink(&alpha, [width, height], &mut data)?;
            for (pixel, gray) in bytes
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(data.as_chunks::<4>().0)
            {
                pixel[3] = gray[0];
            }
        }
        Ok(())
    }
}

pub struct Picture(Frame);
