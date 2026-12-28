use super::table::{Answer, Content, Table as _};
use crate::editor::Tabs;
use futures::{future::try_join_all, lock::Mutex};
use gpui::{AppContext as _, AsyncWindowContext, Bounds, Pixels, WeakEntity};
use gpui_renderer_wgpu::{Exposure, look, seen, shut};
use image::{DynamicImage, RgbImage, RgbaImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(4);
const PAUSE: Duration = Duration::from_millis(5);
const MOST: u32 = 1400;
const MARGIN: f32 = 12.;
const SHOTS: u32 = 12;
const ACROSS: u32 = 4;
const SMALL: u32 = 480;
const GAP: u32 = 4;
const FINE: u8 = 85;

const HIDDEN: &str = "The window is hidden, so there is no picture. `look` works all the same.";

static TURN: Mutex<()> = Mutex::new(());

pub const PICTURE: &str = "A picture of the window, or of one card by its name. Only for how something looks (colors, a drawing, a layout): `look` says in text what is there, faster and with fewer tokens, and is enough to find one's way.";

pub const FILM: &str = "Twelve small pictures over some seconds, side by side in one image, to judge a movement: a node at work, or a batch that is being played. Costs many tokens, so prefer `look`.";

pub fn schema(films: bool) -> Value {
    let mut schema = json!({
        "type": "object",
        "properties": {
            "of": {"type": "string", "description": "The name of a card in sight, as in `look`. Without it: the whole window."}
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

async fn glance(
    tabs: &WeakEntity<Tabs>,
    of: Option<&str>,
    cx: &mut AsyncWindowContext,
) -> Result<Shot, String> {
    let _turn = TURN.lock().await;
    let found = tabs.update_in(cx, |tabs, window, cx| {
        let place = of.map(|name| {
            let place = tabs.place(name, window, cx);
            place.ok_or_else(|| format!("“{name}” is not in sight. `look` says what is."))
        });
        let place = place.transpose()?;
        window.on_next_frame(|window, _| {
            look();
            window.refresh();
        });
        Ok::<_, String>((place, window.scale_factor()))
    });
    let (place, scale) = found.map_err(|_| "Gemma is closing.")??;
    let _eye = Eye;
    let late = Instant::now() + PATIENCE;
    loop {
        if let Some(exposure) = seen() {
            return Ok(Shot {
                exposure,
                place,
                scale,
            });
        }
        if Instant::now() > late {
            return Err(HIDDEN.into());
        }
        cx.background_executor().timer(PAUSE).await;
    }
}

fn cut(picture: &DynamicImage, place: Bounds<Pixels>, scale: f32) -> DynamicImage {
    let side = |at: Pixels, by: f32, most: u32| {
        ((f32::from(at) + by) * scale)
            .round()
            .clamp(0., most as f32) as u32
    };
    let (end, wide, high) = (place.bottom_right(), picture.width(), picture.height());
    let (left, top) = (
        side(place.left(), -MARGIN, wide),
        side(place.top(), -MARGIN, high),
    );
    let (right, low) = (side(end.x, MARGIN, wide), side(end.y, MARGIN, high));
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

pub async fn picture(tabs: &WeakEntity<Tabs>, with: &Value, cx: &mut AsyncWindowContext) -> Answer {
    let shot = glance(tabs, with["of"].as_str(), cx).await?;
    let written = cx.background_spawn(async move { written(&shot.developed(MOST)?) });
    Ok(vec![written.await?])
}

pub async fn film(tabs: &WeakEntity<Tabs>, with: &Value, cx: &mut AsyncWindowContext) -> Answer {
    let seconds = with["seconds"].as_f64().unwrap_or(2.);
    let start = Instant::now();
    let (mut shots, mut times) = (vec![], vec![]);
    for at in 0..SHOTS {
        let due = Duration::from_secs_f64(seconds * f64::from(at) / f64::from(SHOTS - 1));
        let early = due.saturating_sub(start.elapsed());
        cx.background_executor().timer(early).await;
        times.push(format!("{:.1}", start.elapsed().as_secs_f32()));
        let shot = glance(tabs, with["of"].as_str(), cx).await?;
        shots.push(cx.background_spawn(async move { shot.developed(SMALL) }));
    }
    let shots = try_join_all(shots).await?;
    let told = format!(
        "From left to right and then down, at these seconds: {}.",
        times.join(", ")
    );
    let sheet = cx.background_spawn(async move { sheet(&shots) });
    Ok(vec![Content::Text(told), sheet.await?])
}

fn sheet(shots: &[RgbImage]) -> Result<Content, String> {
    let side = |side: fn(&RgbImage) -> u32| shots.iter().map(side).max().unwrap_or(1) + GAP;
    let (wide, high) = (side(RgbImage::width), side(RgbImage::height));
    let mut sheet = RgbImage::new(ACROSS * wide - GAP, SHOTS.div_ceil(ACROSS) * high - GAP);
    for (at, shot) in (0..).zip(shots) {
        let (x, y) = (at % ACROSS * wide, at / ACROSS * high);
        image::imageops::replace(&mut sheet, shot, x.into(), y.into());
    }
    written(&sheet)
}
