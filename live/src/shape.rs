use pipewire::spa::{
    param::{
        ParamType,
        format::{FormatProperties, MediaSubtype, MediaType},
        video::VideoFormat,
    },
    pod::{
        self, ChoiceValue, Object, Pod, Property, PropertyFlags, Value, serialize::PodSerializer,
    },
    sys,
    utils::{Choice, ChoiceEnum, ChoiceFlags, Fraction, Id, Rectangle, SpaTypes},
};
use serde::Serialize;

pub const ROW: usize = 8192;
const SMOOTH: f64 = 24.;
const LARGE: Rectangle = Rectangle {
    width: 1920,
    height: 1080,
};
const WIDEST: u32 = 16384;
const PLACES: i32 = 4;

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Part {
    start: usize,
    row: usize,
    step: usize,
    shift: u32,
    depth: u32,
    across: u32,
    down: u32,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct Facts {
    pub width: usize,
    pub height: usize,
    aspect: f64,
    turn: u32,
    parts: Vec<Part>,
    alpha: bool,
    pub full: bool,
    pub matrix: &'static str,
    primaries: &'static str,
    curve: &'static str,
    siting: [f64; 2],
}

#[derive(Clone, Copy, PartialEq)]
pub struct Plane {
    pub row: usize,
    pub rows: usize,
}

#[derive(Clone)]
pub struct Shape {
    pub facts: Facts,
    pub planes: Vec<Plane>,
    pub pixel: usize,
}

impl Shape {
    fn new(width: usize, height: usize, matrix: &'static str) -> Self {
        Self {
            facts: Facts {
                width,
                height,
                aspect: 1.,
                turn: 0,
                parts: vec![],
                alpha: false,
                full: matrix == "gbr",
                matrix,
                primaries: "bt709",
                curve: "unknown",
                siting: [0., 0.5],
            },
            planes: vec![],
            pixel: 0,
        }
    }

    fn packed(mut self, row: usize, step: usize, starts: &[usize]) -> Self {
        self.planes = vec![Plane {
            row,
            rows: self.facts.height,
        }];
        let part = |start: &usize| Part {
            start: *start,
            row,
            step,
            shift: 0,
            depth: 8,
            across: 0,
            down: 0,
        };
        self.facts.parts = starts.iter().map(part).collect();
        self
    }

    pub fn raw(format: VideoFormat, width: usize, height: usize) -> Option<Self> {
        let (half, low) = (width.div_ceil(2), height.div_ceil(2));
        let colour = |step: usize, starts: [usize; 3]| {
            let mut shape = Self::new(width, height, "gbr").packed(width * step, step, &starts);
            shape.pixel = step;
            Some(shape)
        };
        let yuv = || Self::new(width, height, "unknown");
        let woven = |light: usize, blue: usize, red: usize| {
            let mut shape = yuv().packed(4 * half, 2, &[light, blue, red]);
            for part in &mut shape.facts.parts[1..] {
                (part.step, part.across) = (4, 1);
            }
            Some(shape)
        };
        let split = |twined: bool, turned: bool| {
            let mut shape = yuv().packed(width, 1, &[0, 0, 0]);
            let (row, step) = if twined { (2 * half, 2) } else { (half, 1) };
            let sheets = if twined { 1 } else { 2 };
            shape.planes.extend(vec![Plane { row, rows: low }; sheets]);
            let first = width * height;
            let second = first + if twined { 1 } else { half * low };
            let starts = if turned {
                [second, first]
            } else {
                [first, second]
            };
            for (part, start) in shape.facts.parts[1..].iter_mut().zip(starts) {
                (part.start, part.row, part.step) = (start, row, step);
                (part.across, part.down) = (1, 1);
            }
            Some(shape)
        };
        match format {
            VideoFormat::RGB => colour(3, [0, 1, 2]),
            VideoFormat::BGR => colour(3, [2, 1, 0]),
            VideoFormat::RGBx | VideoFormat::RGBA => colour(4, [0, 1, 2]),
            VideoFormat::BGRx | VideoFormat::BGRA => colour(4, [2, 1, 0]),
            VideoFormat::xRGB | VideoFormat::ARGB => colour(4, [1, 2, 3]),
            VideoFormat::xBGR | VideoFormat::ABGR => colour(4, [3, 2, 1]),
            VideoFormat::YUY2 => woven(0, 1, 3),
            VideoFormat::YVYU => woven(0, 3, 1),
            VideoFormat::UYVY => woven(1, 0, 2),
            VideoFormat::NV12 => split(true, false),
            VideoFormat::NV21 => split(true, true),
            VideoFormat::I420 => split(false, false),
            VideoFormat::YV12 => split(false, true),
            VideoFormat::GRAY8 => {
                let mut shape = yuv().packed(width, 1, &[0]);
                shape.facts.full = true;
                Some(shape)
            }
            _ => None,
        }
    }

    pub fn jpeg(width: usize, height: usize, colours: usize) -> Self {
        let starts: Vec<_> = (0..colours).collect();
        let mut shape =
            Self::new(width, height, "bt470bg").packed(width * colours, colours, &starts);
        shape.facts.full = true;
        shape
    }

    pub fn cropped(&self, width: usize, height: usize) -> Self {
        let mut shape = self.clone();
        (shape.facts.width, shape.facts.height) = (width, height);
        shape.planes[0] = Plane {
            row: width * self.pixel,
            rows: height,
        };
        for part in &mut shape.facts.parts {
            part.row = width * self.pixel;
        }
        shape
    }

    pub fn size(&self) -> usize {
        self.planes.iter().map(|plane| plane.row * plane.rows).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub format: Option<VideoFormat>,
    pub size: Rectangle,
    pub rate: Fraction,
}

fn id(value: &Value) -> Option<u32> {
    match value {
        Value::Id(id) => Some(id.0),
        Value::Choice(ChoiceValue::Id(Choice(_, ChoiceEnum::None(id)))) => Some(id.0),
        _ => None,
    }
}

fn each<T: Copy + pod::CanonicalFixedSizedPod>(
    choice: &ChoiceEnum<T>,
    fit: impl Fn(T, T) -> T,
) -> Vec<T> {
    match choice {
        ChoiceEnum::None(only) => vec![*only],
        ChoiceEnum::Range { min, max, .. } | ChoiceEnum::Step { min, max, .. } => {
            vec![fit(*min, *max)]
        }
        ChoiceEnum::Enum {
            default,
            alternatives,
        } if alternatives.is_empty() => vec![*default],
        ChoiceEnum::Enum { alternatives, .. } => alternatives.clone(),
        ChoiceEnum::Flags { default, .. } => vec![*default],
    }
}

fn sizes(value: &Value) -> Vec<Rectangle> {
    match value {
        Value::Rectangle(size) => vec![*size],
        Value::Choice(ChoiceValue::Rectangle(Choice(_, choice))) => {
            each(choice, |min, max| Rectangle {
                width: LARGE.width.clamp(min.width, max.width),
                height: LARGE.height.clamp(min.height, max.height),
            })
        }
        _ => vec![],
    }
}

fn speed(rate: Fraction) -> f64 {
    f64::from(rate.num) / f64::from(rate.denom.max(1))
}

fn rates(value: &Value) -> Vec<Fraction> {
    match value {
        Value::Fraction(rate) => vec![*rate],
        Value::Choice(ChoiceValue::Fraction(Choice(_, choice))) => each(choice, |min, max| {
            let usual = Fraction { num: 60, denom: 1 };
            if speed(usual) > speed(max) {
                max
            } else if speed(usual) < speed(min) {
                min
            } else {
                usual
            }
        }),
        _ => vec![],
    }
}

fn formats(value: &Value) -> Vec<VideoFormat> {
    let ids = match value {
        Value::Id(id) => vec![*id],
        Value::Choice(ChoiceValue::Id(Choice(_, choice))) => each(choice, |min, _| min),
        _ => vec![],
    };
    ids.iter().map(|id| VideoFormat::from_raw(id.0)).collect()
}

pub fn offers(format: &Value) -> Vec<Offer> {
    let Value::Object(Object { properties, .. }) = format else {
        return vec![];
    };
    let tiled = |p: &Property| {
        p.key == FormatProperties::VideoModifier.as_raw()
            && p.flags.contains(PropertyFlags::MANDATORY)
    };
    if properties.iter().any(tiled) {
        return vec![];
    }
    let find = |key: FormatProperties| {
        let mut all = properties.iter();
        all.find(|p| p.key == key.as_raw()).map(|p| &p.value)
    };
    let kind = find(FormatProperties::MediaSubtype).and_then(id);
    let formats: Vec<_> = if kind == Some(MediaSubtype::Raw.as_raw()) {
        let named = find(FormatProperties::VideoFormat).map(formats);
        let named = named.unwrap_or_default().into_iter();
        let known = named.filter(|format| Shape::raw(*format, 2, 2).is_some());
        known.map(Some).collect()
    } else if kind == Some(MediaSubtype::Mjpg.as_raw()) {
        vec![None]
    } else {
        vec![]
    };
    let sizes = find(FormatProperties::VideoSize).map(sizes);
    let rates = find(FormatProperties::VideoFramerate).map(rates);
    let rates = rates.filter(|rates| !rates.is_empty());
    let rates = rates.unwrap_or_else(|| vec![Fraction { num: 0, denom: 1 }]);
    let mut all = vec![];
    for format in formats {
        for size in sizes.iter().flatten() {
            let offer = |rate: &Fraction| Offer {
                format,
                size: *size,
                rate: *rate,
            };
            all.extend(rates.iter().map(offer));
        }
    }
    all
}

pub fn best(offers: &[Offer]) -> Option<Offer> {
    let worth = |offer: &Offer| {
        let (area, most) = (
            u64::from(offer.size.width) * u64::from(offer.size.height),
            u64::from(LARGE.width) * u64::from(LARGE.height),
        );
        let speed = speed(offer.rate);
        let whole = |n: f64| (n * 100.) as i64;
        (
            speed >= SMOOTH - 1. || speed == 0.,
            area.min(most),
            std::cmp::Reverse(area),
            whole(speed.min(60.)),
            offer.format.is_some(),
            std::cmp::Reverse(whole(speed)),
        )
    };
    offers.iter().copied().max_by_key(worth)
}

fn property(key: FormatProperties, value: Value) -> Property {
    Property::new(key.as_raw(), value)
}

fn choice<T: pod::CanonicalFixedSizedPod>(choice: ChoiceEnum<T>) -> Choice<T> {
    Choice(ChoiceFlags::empty(), choice)
}

fn packed(object: Object) -> Vec<u8> {
    let sheet = std::io::Cursor::new(vec![]);
    let written = PodSerializer::serialize(sheet, &Value::Object(object));
    written.expect("a small object").0.into_inner()
}

fn wanted(kind: MediaSubtype, more: Vec<Property>) -> Vec<u8> {
    let mut properties = vec![
        property(
            FormatProperties::MediaType,
            Value::Id(Id(MediaType::Video.as_raw())),
        ),
        property(FormatProperties::MediaSubtype, Value::Id(Id(kind.as_raw()))),
    ];
    properties.extend(more);
    packed(Object {
        type_: SpaTypes::ObjectParamFormat.as_raw(),
        id: ParamType::EnumFormat.as_raw(),
        properties,
    })
}

impl Offer {
    pub fn pod(&self) -> Vec<u8> {
        let mut more = vec![];
        if let Some(format) = self.format {
            let format = Value::Id(Id(format.as_raw()));
            more.push(property(FormatProperties::VideoFormat, format));
        }
        more.push(property(
            FormatProperties::VideoSize,
            Value::Rectangle(self.size),
        ));
        more.push(property(
            FormatProperties::VideoFramerate,
            Value::Fraction(self.rate),
        ));
        let kind = match self.format {
            Some(_) => MediaSubtype::Raw,
            None => MediaSubtype::Mjpg,
        };
        wanted(kind, more)
    }
}

pub fn screen() -> Vec<u8> {
    let formats = [
        VideoFormat::BGRx,
        VideoFormat::BGRx,
        VideoFormat::RGBx,
        VideoFormat::BGRA,
        VideoFormat::RGBA,
        VideoFormat::xRGB,
        VideoFormat::xBGR,
        VideoFormat::RGB,
        VideoFormat::BGR,
    ];
    let formats = formats.map(|format| Id(format.as_raw()));
    let small = Rectangle {
        width: 1,
        height: 1,
    };
    let wide = Rectangle {
        width: WIDEST,
        height: WIDEST,
    };
    let rate = |num| Fraction { num, denom: 1 };
    wanted(
        MediaSubtype::Raw,
        vec![
            property(
                FormatProperties::VideoFormat,
                Value::Choice(ChoiceValue::Id(choice(ChoiceEnum::Enum {
                    default: formats[0],
                    alternatives: formats[1..].to_vec(),
                }))),
            ),
            property(
                FormatProperties::VideoSize,
                Value::Choice(ChoiceValue::Rectangle(choice(ChoiceEnum::Range {
                    default: LARGE,
                    min: small,
                    max: wide,
                }))),
            ),
            property(
                FormatProperties::VideoFramerate,
                Value::Choice(ChoiceValue::Fraction(choice(ChoiceEnum::Range {
                    default: rate(60),
                    min: rate(0),
                    max: rate(360),
                }))),
            ),
        ],
    )
}

pub fn offered(width: u32, height: u32) -> Vec<u8> {
    let rate = |num| Fraction { num, denom: 1 };
    let rates = [60, 60, 120, 50, 30, 25, 24, 15].map(rate);
    wanted(
        MediaSubtype::Raw,
        vec![
            property(
                FormatProperties::VideoFormat,
                Value::Id(Id(VideoFormat::RGBA.as_raw())),
            ),
            property(
                FormatProperties::VideoSize,
                Value::Rectangle(Rectangle { width, height }),
            ),
            property(
                FormatProperties::VideoFramerate,
                Value::Choice(ChoiceValue::Fraction(choice(ChoiceEnum::Enum {
                    default: rates[0],
                    alternatives: rates[1..].to_vec(),
                }))),
            ),
        ],
    )
}

fn room_for(more: Vec<Property>) -> Vec<u8> {
    packed(Object {
        type_: SpaTypes::ObjectParamBuffers.as_raw(),
        id: ParamType::Buffers.as_raw(),
        properties: more,
    })
}

fn memory(kinds: u32) -> Property {
    let kinds = ChoiceEnum::Flags {
        default: kinds as i32,
        flags: vec![],
    };
    let kinds = Value::Choice(ChoiceValue::Int(choice(kinds)));
    Property::new(sys::SPA_PARAM_BUFFERS_dataType, kinds)
}

pub fn room(size: usize, row: usize) -> Vec<u8> {
    let int = |key, value| Property::new(key, Value::Int(value));
    let count = ChoiceEnum::Range {
        default: PLACES,
        min: 3,
        max: 16,
    };
    let count = Value::Choice(ChoiceValue::Int(choice(count)));
    room_for(vec![
        Property::new(sys::SPA_PARAM_BUFFERS_buffers, count),
        int(sys::SPA_PARAM_BUFFERS_blocks, 1),
        int(sys::SPA_PARAM_BUFFERS_size, size as i32),
        int(sys::SPA_PARAM_BUFFERS_stride, row as i32),
        memory(1 << sys::SPA_DATA_MemPtr),
    ])
}

pub fn note<T>(kind: u32) -> Vec<u8> {
    packed(Object {
        type_: SpaTypes::ObjectParamMeta.as_raw(),
        id: ParamType::Meta.as_raw(),
        properties: vec![
            Property::new(sys::SPA_PARAM_META_type, Value::Id(Id(kind))),
            Property::new(sys::SPA_PARAM_META_size, Value::Int(size_of::<T>() as i32)),
        ],
    })
}

pub fn noted<T>(buffer: *mut sys::spa_buffer, kind: u32) -> Option<&'static mut T> {
    let found = unsafe { sys::spa_buffer_find_meta_data(buffer, kind, size_of::<T>()) };
    unsafe { found.cast::<T>().as_mut() }
}

pub fn buffers(screen: bool) -> Vec<Vec<u8>> {
    let mut all = vec![note::<sys::spa_meta_region>(sys::SPA_META_VideoCrop)];
    if screen {
        let kinds = 1 << sys::SPA_DATA_MemPtr | 1 << sys::SPA_DATA_MemFd;
        all.push(room_for(vec![memory(kinds)]));
    }
    all
}

pub fn pod(bytes: &[u8]) -> &Pod {
    Pod::from_bytes(bytes).expect("a whole object")
}
