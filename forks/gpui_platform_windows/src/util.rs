// Changed for Gemma from gpui_platform_windows 0.3.0.
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    sync::OnceLock,
};

use anyhow::Context as _;
use gpui_util::ResultExt;
use windows::{
    UI::{
        Color,
        ViewManagement::{UIColorType, UISettings},
    },
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::SystemInformation::OSVERSIONINFOW,
        UI::WindowsAndMessaging::*,
    },
    core::BOOL,
};

use crate::*;
use gpui::*;

pub(crate) trait HiLoWord {
    fn hiword(&self) -> u16;
    fn loword(&self) -> u16;
    fn signed_hiword(&self) -> i16;
    fn signed_loword(&self) -> i16;
}

impl HiLoWord for WPARAM {
    fn hiword(&self) -> u16 {
        ((self.0 >> 16) & 0xFFFF) as u16
    }

    fn loword(&self) -> u16 {
        (self.0 & 0xFFFF) as u16
    }

    fn signed_hiword(&self) -> i16 {
        ((self.0 >> 16) & 0xFFFF) as i16
    }

    fn signed_loword(&self) -> i16 {
        (self.0 & 0xFFFF) as i16
    }
}

impl HiLoWord for LPARAM {
    fn hiword(&self) -> u16 {
        ((self.0 >> 16) & 0xFFFF) as u16
    }

    fn loword(&self) -> u16 {
        (self.0 & 0xFFFF) as u16
    }

    fn signed_hiword(&self) -> i16 {
        ((self.0 >> 16) & 0xFFFF) as i16
    }

    fn signed_loword(&self) -> i16 {
        (self.0 & 0xFFFF) as i16
    }
}

pub(crate) unsafe fn get_window_long(hwnd: HWND, nindex: WINDOW_LONG_PTR_INDEX) -> isize {
    #[cfg(target_pointer_width = "64")]
    unsafe {
        GetWindowLongPtrW(hwnd, nindex)
    }
    #[cfg(target_pointer_width = "32")]
    unsafe {
        GetWindowLongW(hwnd, nindex) as isize
    }
}

pub(crate) unsafe fn set_window_long(
    hwnd: HWND,
    nindex: WINDOW_LONG_PTR_INDEX,
    dwnewlong: isize,
) -> isize {
    #[cfg(target_pointer_width = "64")]
    unsafe {
        SetWindowLongPtrW(hwnd, nindex, dwnewlong)
    }
    #[cfg(target_pointer_width = "32")]
    unsafe {
        SetWindowLongW(hwnd, nindex, dwnewlong as i32) as isize
    }
}

pub(crate) fn windows_credentials_target_name(url: &str) -> String {
    format!("zed:url={}", url)
}

thread_local! {
    static CURSOR_SIZE: Cell<Option<f32>> = const { Cell::new(None) };
}

pub(crate) fn forget_cursor_size() {
    CURSOR_SIZE.set(None);
}

fn cursor_size() -> f32 {
    if let Some(size) = CURSOR_SIZE.get() {
        return size;
    }
    let settings = windows_registry::CURRENT_USER.open(r"Control Panel\Cursors");
    let size = settings.and_then(|settings| settings.get_u32("CursorBaseSize"));
    let grown = size.map_or(1., |size| size as f32 / 32.);
    CURSOR_SIZE.set(Some(grown));
    grown
}

fn draw_cursor(picture: u16, scale: f32) -> Option<HCURSOR> {
    thread_local! {
        static DRAWN: RefCell<HeldCursors<(u16, u32), HCURSOR>> = RefCell::default();
    }
    let make = || {
        let picture = CursorPicture::new(picture, scale, 1.)?;
        let cursor = unsafe { create_cursor(&picture) }.log_err()?;
        Some((cursor, picture.rgba.len()))
    };
    let drawn = DRAWN.with_borrow_mut(|all| all.get_or_keep((picture, scale.to_bits()), make));
    let (cursor, gone) = drawn?;
    for cursor in gone {
        unsafe { DestroyCursor(cursor) }.log_err();
    }
    Some(cursor)
}

unsafe fn create_cursor(picture: &CursorPicture) -> anyhow::Result<HCURSOR> {
    let [width, height] = picture.pixels.map(|n| n as i32);
    let mut bgra = picture.rgba.clone();
    for pixel in bgra.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let covered = vec![0xffu8; (width as usize).div_ceil(16) * 2 * height as usize];
    unsafe {
        let screen = GetDC(None);
        let color = CreateCompatibleBitmap(screen, width, height);
        ReleaseDC(None, screen);
        let written = SetBitmapBits(color, bgra.len() as u32, bgra.as_ptr() as *const c_void);
        let mask = CreateBitmap(width, height, 1, 1, Some(covered.as_ptr() as *const c_void));
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: false.into(),
            xHotspot: picture.hotspot[0],
            yHotspot: picture.hotspot[1],
            hbmMask: mask,
            hbmColor: color,
        });
        _ = DeleteObject(color.into());
        _ = DeleteObject(mask.into());
        anyhow::ensure!(written != 0, "the picture of a cursor was refused");
        Ok(HCURSOR(icon.context("creating a cursor")?.0))
    }
}

pub(crate) fn load_cursor(style: CursorStyle, scale_factor: f32) -> Option<HCURSOR> {
    if let CursorStyle::Picture(picture) = style
        && let Some(cursor) = draw_cursor(picture, cursor_size() * scale_factor)
    {
        return Some(cursor);
    }
    static ARROW: OnceLock<SafeCursor> = OnceLock::new();
    static IBEAM: OnceLock<SafeCursor> = OnceLock::new();
    static CROSS: OnceLock<SafeCursor> = OnceLock::new();
    static HAND: OnceLock<SafeCursor> = OnceLock::new();
    static SIZEWE: OnceLock<SafeCursor> = OnceLock::new();
    static SIZENS: OnceLock<SafeCursor> = OnceLock::new();
    static SIZENWSE: OnceLock<SafeCursor> = OnceLock::new();
    static SIZENESW: OnceLock<SafeCursor> = OnceLock::new();
    static NO: OnceLock<SafeCursor> = OnceLock::new();
    let (lock, name) = match style {
        CursorStyle::IBeam | CursorStyle::IBeamCursorForVerticalLayout => (&IBEAM, IDC_IBEAM),
        CursorStyle::Crosshair => (&CROSS, IDC_CROSS),
        CursorStyle::PointingHand | CursorStyle::DragLink => (&HAND, IDC_HAND),
        CursorStyle::ResizeLeft
        | CursorStyle::ResizeRight
        | CursorStyle::ResizeLeftRight
        | CursorStyle::ResizeColumn => (&SIZEWE, IDC_SIZEWE),
        CursorStyle::ResizeUp
        | CursorStyle::ResizeDown
        | CursorStyle::ResizeUpDown
        | CursorStyle::ResizeRow => (&SIZENS, IDC_SIZENS),
        CursorStyle::ResizeUpLeftDownRight => (&SIZENWSE, IDC_SIZENWSE),
        CursorStyle::ResizeUpRightDownLeft => (&SIZENESW, IDC_SIZENESW),
        CursorStyle::OperationNotAllowed => (&NO, IDC_NO),
        _ => (&ARROW, IDC_ARROW),
    };
    Some(
        *(*lock.get_or_init(|| {
            HCURSOR(
                unsafe { LoadImageW(None, name, IMAGE_CURSOR, 0, 0, LR_DEFAULTSIZE | LR_SHARED) }
                    .log_err()
                    .unwrap_or_default()
                    .0,
            )
            .into()
        })),
    )
}

/// This function is used to configure the dark mode for the window built-in title bar.
pub(crate) fn configure_dwm_dark_mode(hwnd: HWND, appearance: WindowAppearance) {
    let dark_mode_enabled: BOOL = match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => true.into(),
        WindowAppearance::Light | WindowAppearance::VibrantLight => false.into(),
    };
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode_enabled as *const _ as _,
            std::mem::size_of::<BOOL>() as u32,
        )
        .log_err();
    }
}

#[inline]
pub(crate) fn logical_point(x: f32, y: f32, scale_factor: f32) -> Point<Pixels> {
    Point {
        x: px(x / scale_factor),
        y: px(y / scale_factor),
    }
}

// https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/apply-windows-themes
#[inline]
pub(crate) fn system_appearance() -> Result<WindowAppearance> {
    let ui_settings = UISettings::new()?;
    let foreground_color = ui_settings.GetColorValue(UIColorType::Foreground)?;
    // If the foreground is light, then is_color_light will evaluate to true,
    // meaning Dark mode is enabled.
    if is_color_light(&foreground_color) {
        Ok(WindowAppearance::Dark)
    } else {
        Ok(WindowAppearance::Light)
    }
}

#[inline(always)]
fn is_color_light(color: &Color) -> bool {
    ((5 * color.G as u32) + (2 * color.R as u32) + color.B as u32) > (8 * 128)
}

/// Returns the build number of the running Windows OS, or 0 if it can't be determined.
pub(crate) fn windows_build_number() -> u32 {
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // `RtlGetVersion` is used over `GetVersionEx`, which lies about the version for
    // applications that aren't manifested for it.
    let status = unsafe { windows::Wdk::System::SystemServices::RtlGetVersion(&mut version) };
    if let Err(error) = status.ok() {
        log::error!("Failed to query the Windows version: {error}");
        return 0;
    }
    version.dwBuildNumber
}
