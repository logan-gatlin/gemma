use super::{Menu, Word, direct, leave, mark::Mark, pages::Pages, say};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::Duration,
};
use winit::{
    event_loop::{EventLoopProxy, OwnedDisplayHandle},
    window::Window,
};

const LOOK: Duration = Duration::from_millis(2);

pub struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

type Trouble = Box<dyn std::error::Error>;

impl Gpu {
    pub fn open(
        known: Option<&Arc<Self>>,
        display: OwnedDisplayHandle,
        window: Arc<dyn Window>,
    ) -> Result<(Arc<Self>, wgpu::Surface<'static>), Trouble> {
        if let Some(gpu) = known {
            return Ok((gpu.clone(), gpu.instance.create_surface(window)?));
        }
        let display = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(display));
        let instance = wgpu::Instance::new(display);
        let surface = instance.create_surface(window)?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let wanted = wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        };
        let (device, queue) = match direct::open(&adapter, &wanted) {
            Some(opened) => opened,
            None => pollster::block_on(adapter.request_device(&wanted))?,
        };
        device.set_device_lost_callback(|_, _| leave(1));
        let gpu = Self {
            instance,
            adapter,
            device,
            queue,
        };
        Ok((Arc::new(gpu), surface))
    }
}

#[derive(Default)]
pub struct Link {
    pub page: Mutex<Option<PathBuf>>,
    pub picture: Mutex<Option<[f64; 2]>>,
    pub menu: Mutex<Menu>,
    pub closed: AtomicBool,
    pub uncovered: AtomicBool,
    pub painted: AtomicBool,
}

pub fn start(
    gpu: Arc<Gpu>,
    surface: wgpu::Surface<'static>,
    window: Arc<dyn Window>,
    link: Arc<Link>,
    monitor: String,
    events: EventLoopProxy,
) {
    thread::spawn(move || {
        if let Err(error) = run(&gpu, surface, window, &link, &monitor) {
            eprintln!("gemma windows: {error}");
            leave(1);
        }
        events.wake_up();
    });
}

fn run(
    Gpu {
        adapter,
        device,
        queue,
        ..
    }: &Gpu,
    surface: wgpu::Surface<'static>,
    window: Arc<dyn Window>,
    link: &Link,
    monitor: &str,
) -> Result<(), Trouble> {
    let mut config = surface
        .get_default_config(adapter, 1, 1)
        .ok_or("the graphics card can't draw on this monitor")?;
    let plain = config.format.remove_srgb_suffix();
    if surface.get_capabilities(adapter).formats.contains(&plain) {
        config.format = plain;
    }
    config.present_mode = wgpu::PresentMode::Fifo;
    config.desired_maximum_frame_latency = 1;
    let shader = device.create_shader_module(wgpu::include_wgsl!("picture.wgsl"));
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: None,
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: None,
            compilation_options: Default::default(),
            targets: &[Some(config.format.into())],
        }),
        multiview_mask: None,
        cache: None,
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let (mut pages, mut lent, mut texture) = (None::<Pages>, None, None);
    let mut picture = None;
    let mut mark = Mark::new(device, config.format);
    let (mut told, mut stale) = (false, true);
    while !link.closed.load(Relaxed) {
        let size = window.surface_size();
        let size = (size.width.max(1), size.height.max(1));
        if size != (config.width, config.height) || !told {
            (config.width, config.height) = size;
            surface.configure(device, &config);
            say(&Word::Sized {
                monitor: monitor.into(),
                width: config.width,
                height: config.height,
            });
            (stale, told) = (true, true);
        }
        let page = link
            .page
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(page) = page {
            match Pages::open(&page, config.width, config.height) {
                Ok(Some(new)) => {
                    link.painted.store(false, Relaxed);
                    lent = direct::lend(device, &new.map, &new.file);
                    (pages, texture) = (Some(new), None);
                }
                Ok(None) => {}
                Err(_) => say(&Word::Missed(monitor.into())),
            }
        }
        let extent = wgpu::Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
        };
        device.poll(wgpu::PollType::Poll)?;
        if let Some(pages) = &mut pages
            && let Some(fresh) = pages.fresh()
        {
            stale = true;
            let mut size = link.picture.lock().unwrap_or_else(PoisonError::into_inner);
            if *size != fresh.picture {
                *size = fresh.picture;
                window.request_redraw();
            }
            drop(size);
            picture = fresh.at.map(|at| {
                let texture = texture.get_or_insert_with(|| {
                    device.create_texture(&wgpu::TextureDescriptor {
                        label: None,
                        size: extent,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    })
                });
                let (target, bytes) = (texture.as_image_copy(), pages.map.bytes());
                let layout = wgpu::TexelCopyBufferLayout {
                    offset: at as u64,
                    bytes_per_row: Some(pages.row),
                    rows_per_image: None,
                };
                let mut encoder = device.create_command_encoder(&Default::default());
                match &lent {
                    Some(buffer) => {
                        let source = wgpu::TexelCopyBufferInfo { buffer, layout };
                        encoder.copy_buffer_to_texture(source, target, extent);
                    }
                    None => queue.write_texture(target, bytes, layout, extent),
                }
                queue.submit([encoder.finish()]);
                queue.on_submitted_work_done(|| drop(fresh));
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(
                                &texture.create_view(&Default::default()),
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                    ],
                })
            });
        }
        stale |= link.uncovered.swap(false, Relaxed);
        let menu = *link.menu.lock().unwrap_or_else(PoisonError::into_inner);
        stale |= mark.step(&menu);
        if !stale {
            thread::sleep(LOOK);
            continue;
        }
        use wgpu::CurrentSurfaceTexture::{Outdated, Suboptimal, Success};
        let frame = match surface.get_current_texture() {
            Success(frame) | Suboptimal(frame) => frame,
            Outdated => {
                surface.configure(device, &config);
                continue;
            }
            _ => {
                thread::sleep(LOOK);
                continue;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if let Some(picture) = &picture {
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, picture, &[]);
            pass.draw(0..3, 0..1);
        }
        mark.draw(&menu, size, queue, &mut pass);
        drop(pass);
        queue.submit([encoder.finish()]);
        window.pre_present_notify();
        queue.present(frame);
        if picture.is_some() && !link.painted.swap(true, Relaxed) {
            say(&Word::Presented(monitor.into()));
        }
        if let Some(pages) = &pages {
            pages.ask();
        }
        stale = false;
    }
    Ok(())
}
