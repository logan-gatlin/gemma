// Changed for Gemma from gpui_renderer_d3d11 0.3.0.
#![cfg(target_os = "windows")]

use anyhow::{Context as _, Result};
use gpui::{
    DevicePixels, GpuSpecs, PlatformAtlas, Scene, Size, WindowBackgroundAppearance, size,
};
use gpui_renderer_wgpu::{
    DeviceErrorState, GpuContext, RenderingParameters, WgpuRenderer, WgpuSurfaceConfig,
};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::{
    mem::ManuallyDrop,
    num::NonZeroIsize,
    sync::{Arc, Mutex},
    time::Duration,
};
use windows::Win32::Foundation::HWND;

thread_local! {
    static CONTEXT: ManuallyDrop<GpuContext> = ManuallyDrop::default();
}

#[derive(Clone, Copy)]
pub struct FontRenderingParams {
    pub gamma_ratios: [f32; 4],
    pub grayscale_enhanced_contrast: f32,
    pub subpixel_enhanced_contrast: f32,
    pub is_bgr: bool,
}

#[derive(Clone, Copy, Debug)]
struct Place(NonZeroIsize);

impl HasWindowHandle for Place {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = Win32WindowHandle::new(self.0);
        Ok(unsafe { WindowHandle::borrow_raw(handle.into()) })
    }
}

impl HasDisplayHandle for Place {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

#[derive(Clone, Default)]
pub struct D3D11Session {
    device: Arc<Mutex<Option<Arc<DeviceErrorState>>>>,
}

pub struct D3D11Renderer {
    place: Place,
    font_params: FontRenderingParams,
    renderer: WgpuRenderer,
}

impl D3D11Session {
    pub fn new(_disable_direct_composition: bool) -> Result<Self> {
        Ok(Self::default())
    }

    pub fn uses_direct_composition(&self) -> bool {
        false
    }

    fn watch(&self) {
        let device = CONTEXT.with(|context| Some(context.borrow().as_ref()?.errors().clone()));
        *self.device.lock().unwrap() = device;
    }

    pub fn create_renderer(
        &self,
        hwnd: HWND,
        font_params: FontRenderingParams,
    ) -> Result<D3D11Renderer> {
        let place = Place(NonZeroIsize::new(hwnd.0 as isize).context("There is no window")?);
        let config = WgpuSurfaceConfig {
            size: size(DevicePixels(1), DevicePixels(1)),
            transparent: false,
            preferred_present_mode: None,
        };
        let context = CONTEXT.with(|context| GpuContext::clone(context));
        let renderer = WgpuRenderer::new(context, &place, config, None)?;
        self.watch();
        let mut renderer = D3D11Renderer {
            place,
            font_params,
            renderer,
        };
        renderer.dress();
        Ok(renderer)
    }

    pub fn recover_renderer(&self, renderer: &mut D3D11Renderer) -> Result<()> {
        renderer.renderer.recover(&renderer.place)?;
        renderer.dress();
        self.watch();
        Ok(())
    }

    pub fn same_session(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.device, &other.device)
    }

    pub fn device_monitor(
        &self,
        on_recovered: impl Fn(&D3D11Session) + Send + 'static,
    ) -> impl FnMut() -> Result<()> + Send + 'static {
        let session = self.clone();
        move || {
            let device = session.device.lock().unwrap().clone();
            if device.is_some_and(|device| device.device_lost()) {
                std::thread::sleep(Duration::from_millis(350));
                on_recovered(&session);
            }
            Ok(())
        }
    }
}

impl D3D11Renderer {
    fn dress(&mut self) {
        let FontRenderingParams {
            gamma_ratios,
            grayscale_enhanced_contrast,
            subpixel_enhanced_contrast,
            is_bgr,
        } = self.font_params;
        self.renderer.set_subpixel_layout(is_bgr);
        self.renderer.set_rendering_parameters(RenderingParameters {
            gamma_ratios,
            grayscale_enhanced_contrast,
            subpixel_enhanced_contrast,
        });
    }

    pub fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        self.renderer.sprite_atlas().clone()
    }

    pub fn draw(&mut self, scene: &Scene, _: WindowBackgroundAppearance) -> Result<()> {
        self.renderer.draw(scene);
        Ok(())
    }

    pub fn resize(&mut self, size: Size<DevicePixels>) {
        self.renderer.update_drawable_size(size);
    }

    pub fn gpu_specs(&self) -> Result<GpuSpecs> {
        self.renderer
            .gpu_specs()
            .context("The graphics card is gone")
    }

    pub fn mark_drawable(&mut self) {}
}
