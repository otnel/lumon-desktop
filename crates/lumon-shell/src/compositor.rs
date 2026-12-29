//! Native GPU compositor for the persistent shell.
//!
//! It draws runtime frames fullscreen and, during an update, runs the exact WGSL update lens from
//! `src/transition.rs` over the frozen old and new frames. The shader source is included verbatim
//! from `lens.wgsl`, which was extracted unchanged from the app, and the timeline uses the same
//! 1.7 s `SWAP_SECS` clock, origin and mode code.

use std::sync::Arc;

use rune::compose::{Compositor, DeviceKey, Frame};
use rune::wgpu;

use crate::ShellState;
use crate::frames::{
    FrameSnapshot, LENS_ORIGIN, LENS_SWAP_PROGRESS, LatestFrame, Present, ViewState,
};

const BLIT_WGSL: &str = include_str!("blit.wgsl");
const LENS_WGSL: &str = include_str!("lens.wgsl");

const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.028,
    g: 0.031,
    b: 0.040,
    a: 1.0,
};
const LENS_MODE_UPDATE: f32 = 6.0;
const LENS_SEED: f32 = 1.0;
const LENS_DIRECTION: f32 = 0.0;

struct TextureSlot {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
}

impl TextureSlot {
    fn new(device: &wgpu::Device, label: &str, width: u32, height: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Runtime frames are already sRGB-encoded bytes and the Rune surface
            // uses non-sRGB sRGB-blend targets (`Bgra8Unorm`/`Rgba8Unorm`).
            // Uploading to a plain Unorm texture preserves the exact desktop
            // colours; an `*Srgb` texture would decode once and crush contrast.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            texture,
            view,
            width,
            height,
        }
    }

    fn upload(&mut self, queue: &wgpu::Queue, frame: &FrameSnapshot) {
        let header = &frame.header;
        debug_assert_eq!(header.width, self.width);
        debug_assert_eq!(header.height, self.height);
        queue.write_texture(
            self.texture.as_image_copy(),
            frame.pixels.as_slice(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
    }
}

struct GpuState {
    key: DeviceKey,
    format: wgpu::TextureFormat,
    blit_pipeline: wgpu::RenderPipeline,
    blit_layout: wgpu::BindGroupLayout,
    lens_pipeline: wgpu::RenderPipeline,
    lens_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,

    live_slot: Option<TextureSlot>,
    live_serial: Option<(u64, u64)>,
    live_group: Option<wgpu::BindGroup>,

    lens_token: Option<u64>,
    old_slot: Option<TextureSlot>,
    new_slot: Option<TextureSlot>,
    pre_group: Option<wgpu::BindGroup>,
    post_group: Option<wgpu::BindGroup>,
}

impl GpuState {
    fn new(device: &wgpu::Device, key: DeviceKey, format: wgpu::TextureFormat) -> Self {
        let blit_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumon-shell-blit"),
            source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });
        let lens_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumon-shell-lens"),
            source: wgpu::ShaderSource::Wgsl(LENS_WGSL.into()),
        });

        let blit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumon-shell-blit"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let lens_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumon-shell-lens"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let blit_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lumon-shell-blit"),
            bind_group_layouts: &[Some(&blit_layout)],
            immediate_size: 0,
        });
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lumon-shell-blit"),
            layout: Some(&blit_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &blit_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &blit_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let lens_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lumon-shell-lens"),
            bind_group_layouts: &[Some(&lens_layout)],
            immediate_size: 0,
        });
        let lens_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lumon-shell-lens"),
            layout: Some(&lens_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &lens_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &lens_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lumon-shell-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumon-shell-lens-params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            key,
            format,
            blit_pipeline,
            blit_layout,
            lens_pipeline,
            lens_layout,
            sampler,
            uniform,
            live_slot: None,
            live_serial: None,
            live_group: None,
            lens_token: None,
            old_slot: None,
            new_slot: None,
            pre_group: None,
            post_group: None,
        }
    }

    fn blit_group(&self, device: &wgpu::Device, slot: &TextureSlot) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumon-shell-blit"),
            layout: &self.blit_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&slot.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    fn lens_group(
        &self,
        device: &wgpu::Device,
        old: &TextureSlot,
        new: &TextureSlot,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumon-shell-lens"),
            layout: &self.lens_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&old.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&new.view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    fn upload_slot(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: &mut Option<TextureSlot>,
        label: &str,
        frame: &FrameSnapshot,
    ) {
        let width = frame.header.width;
        let height = frame.header.height;
        let needs_new = !matches!(
            slot,
            Some(existing) if existing.width == width && existing.height == height
        );
        if needs_new {
            *slot = Some(TextureSlot::new(device, label, width, height));
        }
        if let Some(slot) = slot {
            slot.upload(queue, frame);
        }
    }

    fn ensure_live(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        runtime_id: u64,
        latest: &LatestFrame,
    ) {
        let key = (runtime_id, latest.serial);
        if self.live_serial == Some(key) {
            return;
        }
        Self::upload_slot(
            device,
            queue,
            &mut self.live_slot,
            "lumon-shell-live",
            &latest.frame,
        );
        if let Some(slot) = &self.live_slot {
            self.live_group = Some(self.blit_group(device, slot));
        }
        self.live_serial = Some(key);
    }

    fn ensure_lens(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        token: u64,
        old: &FrameSnapshot,
        new: &FrameSnapshot,
    ) {
        if self.lens_token == Some(token) && self.old_slot.is_some() && self.new_slot.is_some() {
            return;
        }
        Self::upload_slot(device, queue, &mut self.old_slot, "lumon-shell-old", old);
        Self::upload_slot(device, queue, &mut self.new_slot, "lumon-shell-new", new);
        match (&self.old_slot, &self.new_slot) {
            (Some(old_slot), Some(new_slot)) => {
                self.pre_group = Some(self.lens_group(device, old_slot, old_slot));
                self.post_group = Some(self.lens_group(device, old_slot, new_slot));
            }
            _ => {
                self.pre_group = None;
                self.post_group = None;
            }
        }
        self.lens_token = Some(token);
    }

    fn reset_live(&mut self) {
        self.live_serial = None;
        self.live_group = None;
        self.live_slot = None;
    }
}

pub struct ShellCompositor {
    view: Arc<ViewState>,
    gpu: Option<GpuState>,
    animating: bool,
}

impl ShellCompositor {
    pub fn new(view: Arc<ViewState>) -> Self {
        Self {
            view,
            gpu: None,
            animating: false,
        }
    }

    fn ensure_gpu(&mut self, f: &Frame<'_, ShellState>) -> bool {
        let key = f.device_key();
        let format = f.format;
        if self
            .gpu
            .as_ref()
            .is_some_and(|gpu| gpu.key == key && gpu.format == format)
        {
            return true;
        }
        self.gpu = Some(GpuState::new(f.device, key, format));
        true
    }
}

impl Compositor<ShellState> for ShellCompositor {
    fn render(&mut self, f: &mut Frame<'_, ShellState>) {
        let present = self.view.current();
        if !self.ensure_gpu(f) {
            return;
        }
        let width = f.size.0.max(1);
        let height = f.size.1.max(1);
        let lens_active = matches!(present, Present::Lens { .. });
        let mut drew = false;

        match present {
            Present::Empty => {}
            Present::Live(frames) => {
                if let Some(latest) = frames.latest() {
                    if let Some(gpu) = self.gpu.as_mut() {
                        gpu.ensure_live(f.device, f.queue, frames.id(), &latest);
                        if let Some(group) = &gpu.live_group {
                            draw_blit(f, gpu, group, width, height);
                            drew = true;
                        }
                    }
                }
            }
            Present::Lens {
                token,
                old,
                new,
                started,
            } => {
                let progress = (started.elapsed().as_secs_f64() / crate::frames::SWAP_SECS)
                    .clamp(0.0, 1.0) as f32;
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.ensure_lens(f.device, f.queue, token, &old, &new);
                    let params = [
                        progress,
                        LENS_MODE_UPDATE,
                        LENS_SEED,
                        LENS_DIRECTION,
                        width as f32 / height as f32,
                        LENS_ORIGIN[0],
                        LENS_ORIGIN[1],
                        0.0,
                    ];
                    write_uniform(f.queue, &gpu.uniform, &params);
                    let group = if progress < LENS_SWAP_PROGRESS {
                        gpu.pre_group.as_ref()
                    } else {
                        gpu.post_group.as_ref()
                    };
                    if let Some(group) = group {
                        draw_lens(f, gpu, group, width, height);
                        drew = true;
                    }
                }
            }
        }

        if !drew {
            clear_target(f);
            if let Some(gpu) = self.gpu.as_mut() {
                if !lens_active {
                    // Drop the old live upload marker so the next live frame uploads fresh.
                    if matches!(self.view.current(), Present::Live(_)) {
                        gpu.reset_live();
                    }
                }
            }
        }
        self.animating = lens_active;
    }

    fn animating(&self) -> bool {
        self.animating
    }

    fn draws_own(&self) -> bool {
        true
    }

    fn release_gpu(&mut self) {
        self.gpu = None;
        self.animating = false;
    }
}

fn clear_target(f: &mut Frame<'_, ShellState>) {
    let _pass = f.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("lumon-shell-clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: f.target,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(CLEAR),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
}

fn draw_blit(
    f: &mut Frame<'_, ShellState>,
    gpu: &GpuState,
    group: &wgpu::BindGroup,
    width: u32,
    height: u32,
) {
    let mut pass = f.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("lumon-shell-blit-pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: f.target,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(CLEAR),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
    pass.set_pipeline(&gpu.blit_pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

fn draw_lens(
    f: &mut Frame<'_, ShellState>,
    gpu: &GpuState,
    group: &wgpu::BindGroup,
    width: u32,
    height: u32,
) {
    let mut pass = f.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("lumon-shell-lens-pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: f.target,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(CLEAR),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
    pass.set_pipeline(&gpu.lens_pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

fn write_uniform(queue: &wgpu::Queue, buffer: &wgpu::Buffer, params: &[f32; 8]) {
    let mut bytes = [0u8; 32];
    for (index, value) in params.iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_ne_bytes());
    }
    queue.write_buffer(buffer, 0, &bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The embedded lens shader must remain byte-identical to the app's update lens.
    #[test]
    fn embedded_lens_shader_matches_app_transition_verbatim() {
        let app = include_str!("../../../src/transition.rs");
        let marker = "const TRANSITION_WGSL: &str = r#\"";
        let start = app
            .find(marker)
            .expect("TRANSITION_WGSL in src/transition.rs")
            + marker.len();
        let end = app[start..].find("\"#;").expect("end of TRANSITION_WGSL") + start;
        // Compare ignoring line-ending differences between checkout files.
        let normalize = |text: &str| text.replace("\r\n", "\n").trim().to_string();
        assert_eq!(normalize(LENS_WGSL), normalize(&app[start..end]));
    }

    /// Timeline, origin and mode must stay aligned with the app's update sequence.
    #[test]
    fn lens_timing_and_origin_match_app_transition() {
        let app = include_str!("../../../src/transition.rs");
        assert!(app.contains("pub const SWAP_SECS: f64 = 1.7;"));
        assert!(app.contains("pub const MODE_UPDATE: f32 = 6.0;"));
        assert!(app.contains("self.swap_origin = [0.13, 0.86];"));
        assert_eq!(crate::frames::SWAP_SECS, 1.7);
        assert_eq!(LENS_MODE_UPDATE, 6.0);
        assert_eq!(LENS_ORIGIN, [0.13, 0.86]);
        assert_eq!(LENS_DIRECTION, 0.0);
    }
}
