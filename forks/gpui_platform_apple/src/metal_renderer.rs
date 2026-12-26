// Changed for Gemma from gpui_platform_apple 0.3.0.
use anyhow::Result;
use gpui::{Bounds, ContentMask, DevicePixels, ScaledPixels, Scene, Size, size};
use gpui_renderer_wgpu::{Canvas, GpuContext, WgpuAtlas, WgpuRenderer, WgpuSurfaceConfig, wgpu};
use gpui_util::ResultExt as _;
use objc2::rc::Retained;
use objc2_quartz_core::{CAAutoresizingMask, CAMetalLayer};
use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle};
use std::sync::Arc;

pub type Context = GpuContext;

#[derive(Clone, Debug)]
struct Layer(usize);

impl HasDisplayHandle for Layer {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::appkit())
    }
}

impl Canvas for Layer {
    fn target(&self) -> Result<wgpu::SurfaceTargetUnsafe> {
        Ok(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(self.0 as _))
    }
}

pub struct Renderer {
    layer: Retained<CAMetalLayer>,
    renderer: WgpuRenderer,
}

pub fn new_renderer(
    context: Context,
    transparent: bool,
    _use_display_p3: bool,
) -> Result<Renderer> {
    let layer = CAMetalLayer::new();
    layer.setNeedsDisplayOnBoundsChange(true);
    layer.setAutoresizingMask(
        CAAutoresizingMask::LayerWidthSizable | CAAutoresizingMask::LayerHeightSizable,
    );
    let config = WgpuSurfaceConfig {
        size: size(DevicePixels(1), DevicePixels(1)),
        transparent,
        preferred_present_mode: None,
    };
    let renderer = WgpuRenderer::new(context, &Layer::of(&layer), config, None)?;
    Ok(Renderer { layer, renderer })
}

impl Layer {
    fn of(layer: &Retained<CAMetalLayer>) -> Self {
        Self(Retained::as_ptr(layer) as usize)
    }
}

impl Renderer {
    pub fn layer(&self) -> Option<&CAMetalLayer> {
        Some(&self.layer)
    }

    pub fn layer_ptr(&self) -> *mut CAMetalLayer {
        Retained::as_ptr(&self.layer).cast_mut()
    }

    pub fn sprite_atlas(&self) -> &Arc<WgpuAtlas> {
        self.renderer.sprite_atlas()
    }

    pub fn presents_with_transaction(&self) -> bool {
        self.layer.presentsWithTransaction()
    }

    pub fn set_presents_with_transaction(&mut self, presents_with_transaction: bool) {
        self.layer
            .setPresentsWithTransaction(presents_with_transaction);
    }

    pub fn update_drawable_size(&mut self, size: Size<DevicePixels>) {
        self.renderer.update_drawable_size(size);
    }

    pub fn update_transparency(&mut self, transparent: bool) {
        self.renderer.update_transparency(transparent);
    }

    pub fn destroy(&mut self) {
        self.renderer.destroy();
    }

    pub fn draw(&mut self, scene: &Scene) {
        if self.renderer.device_lost() {
            self.renderer.recover(&Layer::of(&self.layer)).log_err();
        } else {
            self.renderer.draw(scene);
        }
    }
}

#[derive(Clone, Debug)]
#[repr(C)]
pub struct SurfaceBounds {
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
}
