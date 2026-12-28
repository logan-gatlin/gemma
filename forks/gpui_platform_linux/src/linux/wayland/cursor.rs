// Changed for Gemma from gpui_platform_linux 0.3.0.
use super::window::picture_buffer;
use crate::linux::Globals;
use crate::linux::{DEFAULT_CURSOR_ICON_NAME, log_cursor_icon_warning};
use anyhow::{Context as _, anyhow};
use gpui::{CursorPicture, HeldCursors};
use gpui_util::ResultExt;

use wayland_client::Connection;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_pointer::WlPointer, wl_shm::WlShm};
use wayland_cursor::{CursorImageBuffer, CursorTheme};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;

const USUAL_SIZE: u32 = 24;

#[derive(Clone)]
struct Picture {
    buffer: WlBuffer,
    size: [i32; 2],
    hotspot: [i32; 2],
}

#[derive(Default)]
struct Pictures {
    size: u32,
    scale: f32,
    drawn: HeldCursors<u16, Picture>,
}

impl Drop for Pictures {
    fn drop(&mut self) {
        for picture in self.drawn.take_all() {
            picture.buffer.destroy();
        }
    }
}

pub(crate) struct Cursor {
    loaded_theme: Option<LoadedTheme>,
    size: u32,
    scaled_size: u32,
    surface: WlSurface,
    picture_surface: WlSurface,
    viewport: Option<WpViewport>,
    pictures: Pictures,
    shm: WlShm,
    connection: Connection,
}

pub(crate) struct LoadedTheme {
    theme: CursorTheme,
    name: Option<String>,
    scaled_size: u32,
}

impl Drop for Cursor {
    fn drop(&mut self) {
        self.loaded_theme.take();
        self.surface.destroy();
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
        self.picture_surface.destroy();
    }
}

impl Cursor {
    pub fn new(connection: &Connection, globals: &Globals) -> Self {
        let size = std::env::var("XCURSOR_SIZE").ok();
        let size = size.and_then(|size| size.parse().ok()).filter(|n| *n > 0);
        let size = size.unwrap_or(USUAL_SIZE);
        let picture_surface = globals.compositor.create_surface(&globals.qh, ());
        let viewporter = globals.viewporter.as_ref();
        let viewport = viewporter.map(|all| all.get_viewport(&picture_surface, &globals.qh, ()));
        let mut this = Self {
            loaded_theme: None,
            size,
            scaled_size: size,
            surface: globals.compositor.create_surface(&globals.qh, ()),
            picture_surface,
            viewport,
            pictures: Pictures::default(),
            shm: globals.shm.clone(),
            connection: connection.clone(),
        };
        this.set_theme_internal(None);
        this
    }

    fn set_theme_internal(&mut self, theme_name: Option<String>) {
        if let Some(loaded_theme) = self.loaded_theme.as_ref()
            && loaded_theme.name == theme_name
            && loaded_theme.scaled_size == self.scaled_size
        {
            return;
        }
        let result = if let Some(theme_name) = theme_name.as_ref() {
            CursorTheme::load_from_name(
                &self.connection,
                self.shm.clone(),
                theme_name,
                self.scaled_size,
            )
        } else {
            CursorTheme::load(&self.connection, self.shm.clone(), self.scaled_size)
        };
        if let Some(theme) = result
            .context("Wayland: Failed to load cursor theme")
            .log_err()
        {
            self.loaded_theme = Some(LoadedTheme {
                theme,
                name: theme_name,
                scaled_size: self.scaled_size,
            });
        }
    }

    pub fn set_theme(&mut self, theme_name: String) {
        self.set_theme_internal(Some(theme_name));
    }

    fn set_scaled_size(&mut self, scaled_size: u32) {
        self.scaled_size = scaled_size;
        let theme_name = self
            .loaded_theme
            .as_ref()
            .and_then(|loaded_theme| loaded_theme.name.clone());
        self.set_theme_internal(theme_name);
    }

    pub fn set_size(&mut self, size: u32) {
        self.size = size;
        self.set_scaled_size(size);
    }

    pub fn set_picture(
        &mut self,
        globals: &Globals,
        wl_pointer: &WlPointer,
        serial_id: u32,
        picture: u16,
        scale: f32,
    ) -> bool {
        let scale = if self.viewport.is_some() {
            scale
        } else {
            scale.ceil()
        };
        if (self.pictures.size, self.pictures.scale) != (self.size, scale) {
            self.pictures = Pictures {
                size: self.size,
                scale,
                drawn: HeldCursors::default(),
            };
        }
        let grown = self.size as f32 / USUAL_SIZE as f32;
        let drawn = self.pictures.drawn.get_or_keep(picture, || {
            let image = CursorPicture::new(picture, grown, scale)?;
            let bytes = gpui::covered_argb(&image.rgba);
            let buffer = picture_buffer(globals, image.pixels, &bytes).log_err()?;
            let made = Picture {
                buffer,
                size: image.size.map(|n| n as i32),
                hotspot: image.hotspot.map(|n| n as i32),
            };
            Some((made, bytes.len()))
        });
        let Some((picture, gone)) = drawn else {
            return false;
        };
        let ([width, height], [x, y]) = (picture.size, picture.hotspot);
        let surface = &self.picture_surface;
        match &self.viewport {
            Some(viewport) => viewport.set_destination(width, height),
            None => surface.set_buffer_scale(scale as i32),
        }
        wl_pointer.set_cursor(serial_id, Some(surface), x, y);
        surface.attach(Some(&picture.buffer), 0, 0);
        surface.damage(0, 0, width, height);
        surface.commit();
        for picture in gone {
            picture.buffer.destroy();
        }
        true
    }

    pub fn set_icon(
        &mut self,
        wl_pointer: &WlPointer,
        serial_id: u32,
        cursor_icon_names: &[&str],
        scale: i32,
    ) {
        self.set_scaled_size(self.size * scale as u32);

        let Some(loaded_theme) = &mut self.loaded_theme else {
            log::warn!("Wayland: Unable to load cursor themes");
            return;
        };
        let theme = &mut loaded_theme.theme;

        let buffer: &CursorImageBuffer;
        'outer: {
            for cursor_icon_name in cursor_icon_names {
                if let Some(cursor) = theme.get_cursor(cursor_icon_name) {
                    buffer = &cursor[0];
                    break 'outer;
                }
            }

            if let Some(cursor) = theme.get_cursor(DEFAULT_CURSOR_ICON_NAME) {
                buffer = &cursor[0];
                log_cursor_icon_warning(anyhow!(
                    "wayland: Unable to get cursor icon {:?}. \
                    Using default cursor icon: '{}'",
                    cursor_icon_names,
                    DEFAULT_CURSOR_ICON_NAME
                ));
            } else {
                log_cursor_icon_warning(anyhow!(
                    "wayland: Unable to fallback on default cursor icon '{}' for theme '{}'",
                    DEFAULT_CURSOR_ICON_NAME,
                    loaded_theme.name.as_deref().unwrap_or("default")
                ));
                return;
            }
        }

        let (width, height) = buffer.dimensions();
        let (hot_x, hot_y) = buffer.hotspot();

        self.surface.set_buffer_scale(scale);

        wl_pointer.set_cursor(
            serial_id,
            Some(&self.surface),
            hot_x as i32 / scale,
            hot_y as i32 / scale,
        );

        self.surface.attach(Some(buffer), 0, 0);
        self.surface.damage(0, 0, width as i32, height as i32);
        self.surface.commit();
    }
}
