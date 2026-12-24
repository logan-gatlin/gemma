use super::{BITS, MARK};
use crate::shot::VIEW;
use image::RgbImage;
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

    pub fn read(
        &self,
        [x, y]: [i16; 2],
        [width, height]: [u16; 2],
    ) -> Result<RgbImage, Box<dyn std::error::Error>> {
        let format = xproto::ImageFormat::Z_PIXMAP;
        let image = self
            .x11
            .get_image(format, self.window, x, y, width, height, !0)?
            .reply()?;
        let (pixels, _) = image.data.as_chunks::<4>();
        let rgb = pixels.iter().flat_map(|&[b, g, r, _]| [r, g, b]).collect();
        RgbImage::from_raw(width.into(), height.into(), rgb).ok_or_else(|| "short image".into())
    }

    pub fn shows(&self, mark: impl Iterator<Item = bool>) -> bool {
        let cell = MARK as u16;
        let Ok(strip) = self.read([0, 0], [cell * (BITS + 1), cell]) else {
            return false;
        };
        mark.enumerate().all(|(i, lit)| {
            let center = (u32::from(cell) * i as u32 + u32::from(cell) / 2, 4);
            (strip.get_pixel(center.0, center.1).0[0] > 127) == lit
        })
    }
}
