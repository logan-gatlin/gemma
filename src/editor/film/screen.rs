use super::{BITS, MARK};
use crate::shot::VIEW;
use gpui::{Bounds, Pixels, Point, px, size};
use image::{DynamicImage, RgbImage, RgbaImage};
use x11rb::{
    connection::Connection as _,
    protocol::xproto::{self, ConnectionExt as _},
    rust_connection::RustConnection,
};

pub struct Screen {
    x11: RustConnection,
    window: xproto::Window,
}

impl Screen {
    pub fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let (x11, screen) = x11rb::connect(None)?;
        let root = x11.setup().roots[screen].root;
        let (width, height) = VIEW;
        let mut window = None;
        for child in x11.query_tree(root)?.reply()?.children {
            if x11.get_geometry(child)?.reply()?.width > width / 2 {
                window = Some(child);
            }
        }
        let window = window.ok_or("the editor has no window")?;
        let place = xproto::ConfigureWindowAux::new()
            .x(0)
            .y(0)
            .width(u32::from(width))
            .height(u32::from(height));
        x11.configure_window(window, &place)?;
        let (x, y) = (width as i16 - 1, height as i16 - 1);
        x11.warp_pointer(x11rb::NONE, root, 0, 0, 0, 0, x, y)?;
        x11.flush()?;
        Ok(Self { x11, window })
    }

    pub fn read(&self, part: Bounds<Pixels>) -> Result<RgbImage, Box<dyn std::error::Error>> {
        let [x, y] = [part.origin.x, part.origin.y].map(|v| f32::from(v) as i16);
        let [width, height] = [part.size.width, part.size.height].map(|v| f32::from(v) as u16);
        let format = xproto::ImageFormat::Z_PIXMAP;
        let image = self
            .x11
            .get_image(format, self.window, x, y, width, height, !0)?
            .reply()?;
        let mut pixels = image.data;
        for pixel in pixels.as_chunks_mut::<4>().0 {
            *pixel = [pixel[2], pixel[1], pixel[0], 255];
        }
        let image =
            RgbaImage::from_raw(width.into(), height.into(), pixels).ok_or("short image")?;
        Ok(DynamicImage::from(image).into_rgb8())
    }

    pub fn shows(&self, mark: impl Iterator<Item = bool>) -> bool {
        let strip = size(px(MARK * f32::from(BITS + 1)), px(MARK));
        let Ok(strip) = self.read(Bounds::new(Point::default(), strip)) else {
            return false;
        };
        mark.enumerate().all(|(i, lit)| {
            let x = (i as f32 + 0.5) * MARK;
            (strip.get_pixel(x as u32, MARK as u32 / 2).0[0] > 127) == lit
        })
    }
}
