//! GPU renderer for NV12 video frames.
//!
//! Converting 4K video to RGBA on the CPU is too expensive for 60 fps, so the
//! decoded luma/chroma planes are uploaded as two textures and converted in a
//! small WGSL shader during the egui render pass.

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ColorUniforms {
    m0: [f32; 4],
    m1: [f32; 4],
    m2: [f32; 4],
    range: [f32; 4],
}

fn uniforms(bt709: bool, full_range: bool) -> ColorUniforms {
    if full_range {
        let (r_v, g_u, g_v, b_u) = if bt709 {
            (1.5748, 0.1873, 0.4681, 1.8556)
        } else {
            (1.4020, 0.3441, 0.7141, 1.7720)
        };
        ColorUniforms {
            m0: [1.0, 1.0, 1.0, 0.0],
            m1: [0.0, -g_u, b_u, 0.0],
            m2: [r_v, -g_v, 0.0, 0.0],
            range: [0.0, 0.0, 0.0, 0.0],
        }
    } else {
        let (r_v, g_u, g_v, b_u) = if bt709 {
            (1.792741, 0.213249, 0.532909, 2.112402)
        } else {
            (1.596027, 0.391762, 0.812968, 2.017232)
        };
        ColorUniforms {
            m0: [1.164384, 1.164384, 1.164384, 0.0],
            m1: [0.0, -g_u, b_u, 0.0],
            m2: [r_v, -g_v, 0.0, 0.0],
            range: [16.0 / 255.0, 0.0, 0.0, 0.0],
        }
    }
}

struct Plane {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    staging: Vec<u8>,
}

pub struct YuvRenderer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    bind_group: Option<wgpu::BindGroup>,
    y: Option<Plane>,
    uv: Option<Plane>,
    size: [u32; 2],
}

pub struct YuvCallback {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
}

impl YuvRenderer {
    pub fn new(render_state: &egui_wgpu::RenderState) -> Self {
        let device = &render_state.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fs_play-yuv-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/yuv.wgsl").into()),
        });

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fs_play-yuv-layout"),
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
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fs_play-yuv-pipeline-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fs_play-yuv-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: render_state.target_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fs_play-yuv-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fs_play-yuv-uniforms"),
            size: std::mem::size_of::<ColorUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            layout,
            sampler,
            uniform_buffer,
            bind_group: None,
            y: None,
            uv: None,
            size: [0, 0],
        }
    }

    pub fn is_ready(&self) -> bool {
        self.bind_group.is_some()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        y: &[u8],
        uv: &[u8],
        width: usize,
        height: usize,
        bt709: bool,
        full_range: bool,
    ) {
        if width == 0 || height == 0 || width % 2 != 0 || height % 2 != 0 {
            return;
        }
        let (width, height) = (width as u32, height as u32);

        if self.size != [width, height] || self.bind_group.is_none() {
            let y = create_plane(device, width, height, wgpu::TextureFormat::R8Unorm);
            let uv = create_plane(device, width / 2, height / 2, wgpu::TextureFormat::Rg8Unorm);
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fs_play-yuv-bind-group"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&y.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&uv.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self.uniform_buffer.as_entire_binding(),
                    },
                ],
            });
            self.y = Some(y);
            self.uv = Some(uv);
            self.bind_group = Some(bind_group);
            self.size = [width, height];
        }

        if let (Some(y_plane), Some(uv_plane)) = (&mut self.y, &mut self.uv) {
            write_plane(queue, y_plane, y);
            write_plane(queue, uv_plane, uv);
        }

        queue.write_buffer(
            &self.uniform_buffer,
            0,
            bytemuck::bytes_of(&uniforms(bt709, full_range)),
        );
    }

    pub fn reset(&mut self) {
        self.bind_group = None;
        self.y = None;
        self.uv = None;
        self.size = [0, 0];
    }

    pub fn callback(&self) -> Option<YuvCallback> {
        self.bind_group.as_ref().map(|bind_group| YuvCallback {
            pipeline: self.pipeline.clone(),
            bind_group: bind_group.clone(),
        })
    }
}

fn create_plane(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> Plane {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fs_play-yuv-plane"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    Plane {
        texture,
        view,
        staging: Vec::new(),
    }
}

fn bytes_per_pixel(format: wgpu::TextureFormat) -> u32 {
    match format {
        wgpu::TextureFormat::R8Unorm => 1,
        _ => 2,
    }
}

fn write_plane(queue: &wgpu::Queue, plane: &mut Plane, data: &[u8]) {
    let texture = &plane.texture;
    let width = texture.width();
    let height = texture.height();
    let row_bytes = width * bytes_per_pixel(texture.format());
    const ALIGNMENT: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_row = row_bytes.div_ceil(ALIGNMENT) * ALIGNMENT;

    let (source, stride): (&[u8], u32) = if padded_row == row_bytes {
        (data, row_bytes)
    } else {
        let required = (padded_row as usize) * (height as usize);
        if data.len() < (row_bytes as usize) * (height as usize) {
            return;
        }
        if plane.staging.len() != required {
            plane.staging.resize(required, 0);
        }
        for row in 0..height as usize {
            let src = row * row_bytes as usize;
            let dst = row * padded_row as usize;
            plane.staging[dst..dst + row_bytes as usize]
                .copy_from_slice(&data[src..src + row_bytes as usize]);
        }
        (&plane.staging, padded_row)
    };

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        source,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(stride),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

impl egui_wgpu::CallbackTrait for YuvCallback {
    fn paint(
        &self,
        info: egui::epaint::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        _resources: &egui_wgpu::CallbackResources,
    ) {
        let viewport = info.viewport_in_pixels();
        if viewport.width_px <= 0 || viewport.height_px <= 0 {
            return;
        }
        render_pass.set_viewport(
            viewport.left_px as f32,
            viewport.top_px as f32,
            viewport.width_px as f32,
            viewport.height_px as f32,
            0.0,
            1.0,
        );
        render_pass.set_scissor_rect(
            viewport.left_px as u32,
            viewport.top_px as u32,
            viewport.width_px as u32,
            viewport.height_px as u32,
        );
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &self.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
    }
}
