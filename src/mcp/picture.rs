use super::table::{Answer, Content, Table as _};
use crate::editor::{Reader, Tabs};
use futures::{channel::oneshot, future::try_join_all, lock::Mutex};
use gpui::{
    AppContext as _, AsyncWindowContext, Bounds, IntoElement, Pixels, Styled, WeakEntity, canvas,
};
use gpui_renderer_wgpu::{Exposure, look, seen, shut};
use image::{DynamicImage, RgbImage, RgbaImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(4);
const PAUSE: Duration = Duration::from_millis(5);
const MOST: u32 = 1400;
const OUTPUT: u32 = 2048;
const SHOTS: u32 = 12;
const ACROSS: u32 = 4;
const SMALL: u32 = 480;
const GAP: u32 = 4;
const FINE: u8 = 85;

const HIDDEN: &str = "The window is hidden, so there is no picture. `look` works all the same.";

static TURN: Mutex<()> = Mutex::new(());

pub const PICTURE: &str = "A picture of the window, a card in sight, or Card.Output directly, even out of sight or with the window hidden (up to 2048 pixels per side). Only for how something looks (colors, a drawing, a layout): `look` says in text what is there, faster and with fewer tokens, and is enough to find one's way.";

pub const FILM: &str = "Twelve pictures over some seconds (up to 480 pixels per side each) of the window, a card in sight or Card.Output, side by side in one image, to judge a movement: a node at work, or a batch that is being played. Costs many tokens, so prefer `look`.";

pub fn schema(films: bool) -> Value {
    let mut schema = json!({
        "type": "object",
        "properties": {
            "of": {"type": "string", "description": "A card in sight, or a picture output such as Render.Image anywhere in the project. Omit for the whole window."}
        },
        "additionalProperties": false
    });
    if films {
        schema["properties"]["seconds"] =
            json!({"type": "number", "minimum": 0.5, "maximum": 10, "default": 2});
    }
    schema
}

struct Eye;

impl Drop for Eye {
    fn drop(&mut self) {
        shut();
    }
}

struct Shot {
    exposure: Exposure,
    place: Option<Bounds<Pixels>>,
    scale: f32,
}

impl Shot {
    fn developed(self, most: u32) -> Result<RgbImage, String> {
        let picture = self.exposure.developed();
        let picture = picture.map_err(|error| error.to_string())?;
        let picture = RgbaImage::from_raw(picture.width, picture.height, picture.pixels);
        let picture = DynamicImage::from(picture.ok_or("There is no picture.")?);
        let picture = match self.place {
            Some(place) => cut(&picture, place, self.scale),
            None => picture,
        };
        Ok(shrunk(picture, most))
    }
}

pub(crate) struct Snapshot {
    of: Option<String>,
    ready: oneshot::Sender<Result<Frame, String>>,
}

struct Frame {
    place: Option<Bounds<Pixels>>,
    scale: f32,
}

impl Snapshot {
    pub(crate) fn frame(self, tabs: WeakEntity<Tabs>) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                if self.ready.is_canceled() {
                    return;
                }
                let place = self.of.map(|name| {
                    let place = tabs.update(cx, |tabs, cx| tabs.place(&name, window, cx));
                    place
                        .ok()
                        .flatten()
                        .ok_or_else(|| format!("“{name}” is not in sight. `look` says what is."))
                });
                let frame = place.transpose().map(|place| {
                    look();
                    Frame {
                        place,
                        scale: window.scale_factor(),
                    }
                });
                let _ = self.ready.send(frame);
            },
        )
        .absolute()
    }
}

async fn glance(
    tabs: &WeakEntity<Tabs>,
    of: Option<&str>,
    cx: &mut AsyncWindowContext,
) -> Result<Shot, String> {
    let _turn = TURN.lock().await;
    let (ready, mut frame) = oneshot::channel();
    let _eye = Eye;
    tabs.update_in(cx, |tabs, _, cx| {
        tabs.snapshot = Some(Snapshot {
            of: of.map(str::to_owned),
            ready,
        });
        cx.notify();
    })
    .map_err(|_| "Gemma is closing.")?;
    let late = Instant::now() + PATIENCE;
    let mut captured = None;
    loop {
        if captured.is_none() {
            captured = frame
                .try_recv()
                .map_err(|_| "Gemma is closing.")?
                .transpose()?;
        }
        if let Some(Frame { place, scale }) = &captured
            && let Some(exposure) = seen()
        {
            return Ok(Shot {
                exposure,
                place: *place,
                scale: *scale,
            });
        }
        if Instant::now() > late {
            return Err(HIDDEN.into());
        }
        cx.background_executor().timer(PAUSE).await;
    }
}

fn cut(picture: &DynamicImage, place: Bounds<Pixels>, scale: f32) -> DynamicImage {
    let side =
        |at: Pixels, most: u32| (f32::from(at) * scale).round().clamp(0., most as f32) as u32;
    let (end, wide, high) = (place.bottom_right(), picture.width(), picture.height());
    let (left, top) = (side(place.left(), wide), side(place.top(), high));
    let (right, low) = (side(end.x, wide), side(end.y, high));
    picture.crop_imm(
        left,
        top,
        right.saturating_sub(left).max(1),
        low.saturating_sub(top).max(1),
    )
}

fn shrunk(picture: DynamicImage, most: u32) -> RgbImage {
    let picture = if picture.width().max(picture.height()) > most {
        picture.resize(most, most, FilterType::Triangle)
    } else {
        picture
    };
    picture.to_rgb8()
}

fn written(picture: &RgbImage) -> Result<Content, String> {
    let mut bytes = vec![];
    let done = picture.write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, FINE));
    done.map_err(|error| error.to_string())?;
    Ok(Content::Picture(bytes))
}

fn png(picture: &RgbaImage) -> Result<Content, String> {
    let mut bytes = vec![];
    picture
        .write_with_encoder(image::codecs::png::PngEncoder::new(&mut bytes))
        .map_err(|error| error.to_string())?;
    Ok(Content::Picture(bytes))
}

struct Output {
    source: [u32; 2],
    image: RgbaImage,
}

impl Output {
    fn size(&self) -> String {
        let [w, h] = self.source;
        let (width, height) = self.image.dimensions();
        if (w, h) == (width, height) {
            format!("{w} × {h}.")
        } else {
            format!("Reduced from {w} × {h} to {width} × {height}.")
        }
    }
}

fn reader(
    tabs: &WeakEntity<Tabs>,
    of: Option<&str>,
    most: u32,
    cx: &mut AsyncWindowContext,
) -> Result<Option<Reader>, String> {
    let Some(name) = of.filter(|name| name.contains('.')) else {
        return Ok(None);
    };
    tabs.update_in(cx, |tabs, _, cx| tabs.output(name, most, cx))
        .map_err(|_| "Gemma is closing.")?
}

async fn output(reader: &Reader) -> Result<Output, String> {
    match reader.read().await? {
        gemma::Inspection::Text(why) => Err(why),
        gemma::Inspection::Image(source, picture) => {
            let image = RgbaImage::from_raw(picture.width, picture.height, picture.pixels)
                .ok_or("Missing pixels.")?;
            Ok(Output { source, image })
        }
    }
}

pub async fn picture(tabs: &WeakEntity<Tabs>, with: &Value, cx: &mut AsyncWindowContext) -> Answer {
    let of = with["of"].as_str();
    if let Some(reader) = reader(tabs, of, OUTPUT, cx)? {
        let output = output(&reader).await?;
        return cx
            .background_spawn(
                async move { Ok(vec![Content::Text(output.size()), png(&output.image)?]) },
            )
            .await;
    }
    let shot = glance(tabs, of, cx).await?;
    let written = cx.background_spawn(async move { written(&shot.developed(MOST)?) });
    Ok(vec![written.await?])
}

pub async fn film(tabs: &WeakEntity<Tabs>, with: &Value, cx: &mut AsyncWindowContext) -> Answer {
    let seconds = with["seconds"].as_f64().unwrap_or(2.);
    let start = Instant::now();
    let of = with["of"].as_str();
    let reader = reader(tabs, of, SMALL, cx)?;
    let (mut shots, mut times, mut sizes) = (vec![], vec![], vec![]);
    for at in 0..SHOTS {
        let due = Duration::from_secs_f64(seconds * f64::from(at) / f64::from(SHOTS - 1));
        let early = due.saturating_sub(start.elapsed());
        cx.background_executor().timer(early).await;
        times.push(format!("{:.1}", start.elapsed().as_secs_f32()));
        if let Some(reader) = &reader {
            let output = output(reader).await?;
            let size = output.size();
            if !sizes.contains(&size) {
                sizes.push(size);
            }
            shots.push(cx.background_spawn(async move { Ok(output.image) }));
        } else {
            let shot = glance(tabs, of, cx).await?;
            shots.push(cx.background_spawn(async move {
                shot.developed(SMALL)
                    .map(|rgb| DynamicImage::from(rgb).into_rgba8())
            }));
        }
    }
    let shots = try_join_all(shots).await?;
    let told = format!(
        "From left to right and then down, at these seconds: {}.",
        times.join(", ")
    );
    let told = std::iter::once(told)
        .chain(sizes)
        .collect::<Vec<_>>()
        .join(" ");
    let direct = reader.is_some();
    let sheet = cx.background_spawn(async move { sheet(&shots, direct) });
    Ok(vec![Content::Text(told), sheet.await?])
}

fn sheet(shots: &[RgbaImage], direct: bool) -> Result<Content, String> {
    let side = |side: fn(&RgbaImage) -> u32| shots.iter().map(side).max().unwrap_or(1) + GAP;
    let (wide, high) = (side(RgbaImage::width), side(RgbaImage::height));
    let mut sheet = RgbaImage::new(ACROSS * wide - GAP, SHOTS.div_ceil(ACROSS) * high - GAP);
    for (at, shot) in (0..).zip(shots) {
        let (x, y) = (at % ACROSS * wide, at / ACROSS * high);
        image::imageops::replace(&mut sheet, shot, x.into(), y.into());
    }
    if direct {
        png(&sheet)
    } else {
        written(&DynamicImage::from(sheet).into_rgb8())
    }
}
