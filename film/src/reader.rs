use ffmpeg_sys_next::*;
use serde::Serialize;
use std::{
    ffi::{CStr, CString, c_int},
    mem,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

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
    pub seconds: f64,
    pub rate: f64,
    pub width: i32,
    pub height: i32,
    pub aspect: f64,
    pub turn: i32,
    pub parts: Vec<Part>,
    pub alpha: bool,
    pub full: bool,
    pub matrix: String,
    pub primaries: String,
    pub curve: String,
    pub siting: [f64; 2],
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

struct Source {
    format: *mut AVFormatContext,
    codec: *mut AVCodecContext,
    packet: *mut AVPacket,
}

impl Drop for Source {
    fn drop(&mut self) {
        unsafe {
            av_packet_free(&mut self.packet);
            avcodec_free_context(&mut self.codec);
            avformat_close_input(&mut self.format);
        }
    }
}

pub struct Reader {
    path: PathBuf,
    card: bool,
    source: Source,
    stream: *mut AVStream,
    fresh: Frame,
    pending: Option<(f64, Frame)>,
    plain: Frame,
    fitted: Frame,
    scaler: *mut SwsContext,
    unit: f64,
    zero: i64,
    frame_time: f64,
    begins: f64,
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

impl Source {
    fn open(path: &Path, card: bool) -> Result<(Self, *mut AVStream), String> {
        let name = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| STRANGE)?;
        let mut source = Self {
            format: null_mut(),
            codec: null_mut(),
            packet: unsafe { av_packet_alloc() },
        };
        unsafe {
            let name = name.as_ptr();
            if avformat_open_input(&mut source.format, name, null(), null_mut()) < 0
                || avformat_find_stream_info(source.format, null_mut()) < 0
            {
                return Err(STRANGE.into());
            }
            let mut codec = null();
            let kind = AVMediaType::AVMEDIA_TYPE_VIDEO;
            let index = av_find_best_stream(source.format, kind, -1, -1, &mut codec, 0);
            if index < 0 {
                return Err(if index == AVERROR_DECODER_NOT_FOUND {
                    "FFmpeg cannot decode the picture of this file".into()
                } else {
                    EMPTY.into()
                });
            }
            let stream = *(*source.format).streams.add(index as usize);
            if (*stream).disposition & AV_DISPOSITION_ATTACHED_PIC != 0 {
                return Err(EMPTY.into());
            }
            let about = (*stream).codecpar;
            if card && (*about).width * (*about).height <= SMALL {
                return Err("No card".into());
            }
            let own = match (*about).codec_id {
                AVCodecID::AV_CODEC_ID_AV1 if card => Some(c"av1"),
                AVCodecID::AV_CODEC_ID_VP9 => Some(c"libvpx-vp9"),
                AVCodecID::AV_CODEC_ID_VP8 => Some(c"libvpx"),
                _ => None,
            };
            let clear = tag((*stream).metadata, c"alpha_mode").is_some_and(|mode| mode == "1");
            if let Some(name) = own.filter(|name| clear || *name == c"av1") {
                let named = avcodec_find_decoder_by_name(name.as_ptr());
                if !named.is_null() {
                    codec = named;
                }
            }
            source.codec = avcodec_alloc_context3(codec);
            avcodec_parameters_to_context(source.codec, about);
            (*source.codec).thread_count = 0;
            (*source.codec).pkt_timebase = (*stream).time_base;
            if card {
                (*source.codec).hw_device_ctx = device(codec).ok_or("No card")?;
                (*source.codec).get_format = Some(choose);
                (*source.codec).extra_hw_frames = 4;
            }
            if avcodec_open2(source.codec, codec, null_mut()) < 0 {
                return Err(STRANGE.into());
            }
            for i in 0..(*source.format).nb_streams {
                if i as i32 != index {
                    (**(*source.format).streams.add(i as usize)).discard = AVDiscard::AVDISCARD_ALL;
                }
            }
            Ok((source, stream))
        }
    }
}

impl Reader {
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::start(path, true).or_else(|_| Self::start(path, false))
    }

    fn start(path: &Path, card: bool) -> Result<Self, String> {
        let (source, stream) = Source::open(path, card)?;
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
            let zero = if late && whole.start_time != AV_NOPTS_VALUE {
                (whole.start_time as f64 / f64::from(AV_TIME_BASE) / unit).round() as i64
            } else {
                0
            };
            let seconds = film_length::picture_seconds(path)
                .or_else(|| {
                    let lasts = (*stream).duration;
                    (lasts > 0).then_some(lasts as f64 * unit)
                })
                .or_else(|| {
                    let lasts = whole.duration;
                    (lasts > 0).then(|| lasts as f64 / f64::from(AV_TIME_BASE))
                });
            let aspect = av_q2d(av_guess_sample_aspect_ratio(
                source.format,
                stream,
                null_mut(),
            ));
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
                card,
                source,
                stream,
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
                    parts: vec![],
                    alpha: false,
                    full: false,
                    matrix: String::new(),
                    primaries: String::new(),
                    curve: String::new(),
                    siting: [0., 0.5],
                },
            }
        };
        reader.fill();
        let (from, _) = reader.pending.as_mut().ok_or(STRANGE)?;
        reader.begins = mem::replace(from, -END);
        reader.describe(card)?;
        Ok(reader)
    }

    fn describe(&mut self, card: bool) -> Result<(), String> {
        let frame = self.pending.as_ref().unwrap().1.0;
        unsafe {
            if card && (*frame).hw_frames_ctx.is_null() {
                return Err("No card".into());
            }
            let plain = self.plain(frame)?;
            let mut format = pixel_format(plain);
            let odd = AV_PIX_FMT_FLAG_BE
                | AV_PIX_FMT_FLAG_PAL
                | AV_PIX_FMT_FLAG_BITSTREAM
                | AV_PIX_FMT_FLAG_FLOAT
                | AV_PIX_FMT_FLAG_BAYER
                | AV_PIX_FMT_FLAG_XYZ;
            let mut about = &*av_pix_fmt_desc_get(format);
            let facts = &mut self.facts;
            facts.matrix = word(av_color_space_name((*frame).colorspace));
            facts.full = (*frame).color_range == AVColorRange::AVCOL_RANGE_JPEG
                || about.flags & AV_PIX_FMT_FLAG_RGB as u64 != 0
                || word(about.name).starts_with("yuvj");
            if about.flags & odd as u64 != 0 {
                format = AVPixelFormat::AV_PIX_FMT_GBRAP16LE;
                about = &*av_pix_fmt_desc_get(format);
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
            let (mut rows, mut starts) = ([0; 4], [null_mut(); 4]);
            let size = av_image_fill_arrays(
                starts.as_mut_ptr(),
                rows.as_mut_ptr(),
                null(),
                format,
                width,
                height,
                1,
            );
            self.size = usize::try_from(size)
                .map_err(|_| STRANGE)?
                .next_multiple_of(ROW);
            let mut heights = [0; 4];
            let wide = rows.map(|row| row as isize);
            av_image_fill_plane_sizes(heights.as_mut_ptr(), format, height, wide.as_ptr());
            let colours = about.flags & AV_PIX_FMT_FLAG_RGB as u64 == 0 && about.nb_components > 2;
            facts.parts = about.comp[..about.nb_components.into()]
                .iter()
                .enumerate()
                .map(|(i, part)| {
                    let small = colours && (i == 1 || i == 2);
                    Part {
                        start: heights[..part.plane as usize].iter().sum::<usize>()
                            + part.offset as usize,
                        row: rows[part.plane as usize] as usize,
                        step: part.step,
                        shift: part.shift,
                        depth: part.depth,
                        across: if small { about.log2_chroma_w.into() } else { 0 },
                        down: if small { about.log2_chroma_h.into() } else { 0 },
                    }
                })
                .collect();
        }
        Ok(())
    }

    fn decode(&mut self) -> Option<f64> {
        let Source {
            format,
            codec,
            packet,
        } = self.source;
        unsafe {
            loop {
                match avcodec_receive_frame(codec, self.fresh.0) {
                    0 => {
                        let at = (*self.fresh.0).best_effort_timestamp;
                        self.last = if at == AV_NOPTS_VALUE {
                            self.last + self.frame_time
                        } else {
                            (at - self.zero) as f64 * self.unit
                        };
                        return Some(self.last);
                    }
                    AVERROR_EOF => return None,
                    AGAIN => {}
                    _ => continue,
                }
                loop {
                    if av_read_frame(format, packet) < 0 {
                        avcodec_send_packet(codec, null());
                        break;
                    }
                    let ours = (*packet).stream_index == (*self.stream).index;
                    if ours {
                        avcodec_send_packet(codec, packet);
                    }
                    av_packet_unref(packet);
                    if ours {
                        break;
                    }
                }
            }
        }
    }

    fn fill(&mut self) {
        self.pending = self
            .decode()
            .map(|at| (at, mem::replace(&mut self.fresh, Frame::new())));
    }

    pub fn next(&mut self) -> Option<(f64, f64, Picture)> {
        let (from, frame) = self.pending.take()?;
        self.fill();
        let to = self.pending.as_ref().map_or(END, |(at, _)| at.max(from));
        Some((from, to, Picture(frame)))
    }

    fn key(&self, at: f64, flags: i32) -> Option<f64> {
        let stamp = self.zero + (at / self.unit) as i64;
        let entry = unsafe { avformat_index_get_entry_from_timestamp(self.stream, stamp, flags) };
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
        let mut back = 0.;
        loop {
            let to = goal - back;
            let start = to <= 0.;
            let stamp = self.zero + (to.max(0.) / self.unit) as i64;
            let most = if start { i64::MAX } else { stamp };
            let moved = unsafe {
                avcodec_flush_buffers(self.source.codec);
                let index = (*self.stream).index;
                avformat_seek_file(self.source.format, index, i64::MIN, stamp, most, 0) >= 0
            };
            self.pending = None;
            if moved {
                self.fill();
            }
            if start
                && self
                    .pending
                    .as_ref()
                    .is_none_or(|(from, _)| *from > self.begins)
            {
                (self.source, self.stream) = Source::open(&self.path, self.card)?;
                self.fill();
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
            Ok(self.plain.0)
        }
    }

    pub fn write(&mut self, picture: &Picture, bytes: &mut Vec<u8>) -> Result<(), String> {
        let mut frame = self.plain(picture.0.0)?;
        let (format, width, height) = self.shape;
        bytes.resize(self.size, 0);
        unsafe {
            if (pixel_format(frame), (*frame).width, (*frame).height) != self.shape {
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
        }
        Ok(())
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
        Ok(())
    }
}

pub struct Picture(Frame);
