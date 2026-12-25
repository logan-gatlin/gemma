use super::Menu;
use crate::editor::motion::Spring;
use std::time::Instant;
use wgpu::util::DeviceExt as _;

pub const ROUND: f64 = 47.;

pub struct Mark {
    pipeline: wgpu::RenderPipeline,
    place: wgpu::Buffer,
    group: wgpu::BindGroup,
    open: Spring,
    lit: Spring,
    seen: Option<Instant>,
}

impl Mark {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("mark.wgsl"));
        let target = wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        };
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
                targets: &[Some(target)],
            }),
            multiview_mask: None,
            cache: None,
        });
        let place = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: &[0; 32],
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: place.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            place,
            group,
            open: Spring::default(),
            lit: Spring::default(),
            seen: None,
        }
    }

    pub fn step(&mut self, menu: &Menu) -> bool {
        let now = Instant::now();
        let gone = self
            .seen
            .map_or(Spring::FIRST, |seen| now.duration_since(seen).as_secs_f32());
        let was = (self.open.at, self.lit.at);
        let goal = |on: bool| f32::from(on);
        let opened = self.open.go(goal(menu.open), (520., 32.), gone);
        let turned = self.lit.go(goal(menu.lit), (620., 33.), gone);
        self.seen = (!opened || !turned).then_some(now);
        self.seen.is_some() || was != (self.open.at, self.lit.at)
    }

    pub fn draw(
        &self,
        menu: &Menu,
        (width, height): (u32, u32),
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass,
    ) {
        if self.open.at <= 0. {
            return;
        }
        let [x, y] = menu.middle.map(|n| n as f32);
        let grown = self.open.at * (1. + 0.1 * self.lit.at) * menu.scale as f32;
        let place = [
            width as f32,
            height as f32,
            x,
            y,
            grown * ROUND as f32,
            self.lit.at,
            0.,
            0.,
        ];
        let bytes: Vec<u8> = place.into_iter().flat_map(f32::to_ne_bytes).collect();
        queue.write_buffer(&self.place, 0, &bytes);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..6, 0..1);
    }
}
