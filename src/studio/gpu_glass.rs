use super::acceleration::{Gpu, Health, Status};
use anyhow::Result;
use tiny_skia::Pixmap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Unavailable,
    Init,
    Runtime,
}

pub struct Glass {
    mode: Gpu,
    pub status: Status,
    fault: Option<Failure>,
    failed: bool,
    #[cfg(target_os = "macos")]
    backend: Option<metal::Backend>,
}
impl Default for Glass {
    fn default() -> Self {
        Self::new(Gpu::Off)
    }
}
impl Glass {
    pub fn new(mode: Gpu) -> Self {
        Self {
            mode,
            status: Status::new(
                Health::Unavailable,
                "cached_cpu",
                if mode == Gpu::Off {
                    "GPU 已关闭"
                } else {
                    "等待毛玻璃组件"
                },
            ),
            fault: None,
            failed: false,
            #[cfg(target_os = "macos")]
            backend: None,
        }
    }
    pub fn with_failure(mode: Gpu, stage: Failure) -> Self {
        Self {
            fault: Some(stage),
            ..Self::new(mode)
        }
    }
    pub fn configure(&mut self, mode: Gpu) {
        if self.mode != mode {
            *self = Self::new(mode);
        }
    }
    pub fn surface(
        &mut self,
        backdrop: &Pixmap,
        layer: &Pixmap,
        x: f32,
        y: f32,
        color: [u8; 4],
    ) -> Option<Pixmap> {
        if self.mode == Gpu::Off || self.failed {
            return None;
        }
        let result = self.process(backdrop, layer, x, y, color);
        match result {
            Ok(pm) => {
                self.status = Status::new(Health::Ok, "wgpu_metal", "全分辨率实时毛玻璃");
                Some(pm)
            }
            Err(e) => {
                let reason = format!("{e:#}");
                eprintln!("GPU fallback: {reason}");
                self.status = Status::new(Health::Degraded, "cached_cpu", reason);
                self.failed = true;
                #[cfg(target_os = "macos")]
                {
                    self.backend = None;
                }
                None
            }
        }
    }
    fn process(
        &mut self,
        backdrop: &Pixmap,
        layer: &Pixmap,
        x: f32,
        y: f32,
        color: [u8; 4],
    ) -> Result<Pixmap> {
        anyhow::ensure!(self.fault != Some(Failure::Unavailable), "模拟 GPU 不可用");
        anyhow::ensure!(self.fault != Some(Failure::Init), "模拟 GPU 初始化失败");
        #[cfg(target_os = "macos")]
        {
            if self.backend.is_none() {
                self.backend = Some(metal::Backend::new()?);
            }
            anyhow::ensure!(self.fault != Some(Failure::Runtime), "模拟 GPU 运行错误");
            self.backend
                .as_mut()
                .unwrap()
                .surface(backdrop, layer, x, y, color)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (backdrop, layer, x, y, color);
            anyhow::bail!("本平台使用缓存毛玻璃；GPU 后端尚未实现")
        }
    }
}

#[cfg(target_os = "macos")]
mod metal {
    use anyhow::{ensure, Context, Result};
    use std::{
        sync::{Arc, Mutex},
        time::Duration,
    };
    use tiny_skia::{IntSize, Pixmap};
    struct Resources {
        size: (u32, u32, u32, u32),
        input: wgpu::Texture,
        output: wgpu::Texture,
        uniform: wgpu::Buffer,
        readback: wgpu::Buffer,
        groups: [wgpu::BindGroup; 3],
        stride: u32,
    }
    pub struct Backend {
        device: wgpu::Device,
        queue: wgpu::Queue,
        layout: wgpu::BindGroupLayout,
        pipelines: [wgpu::ComputePipeline; 3],
        resources: Vec<Resources>,
        error: Arc<Mutex<Option<String>>>,
    }
    impl Backend {
        pub fn new() -> Result<Self> {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::METAL,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            });
            let adapter =
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    ..Default::default()
                }))
                .context("Metal adapter unavailable")?;
            let (device, queue) =
                pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                    label: Some("Studio glass"),
                    ..Default::default()
                }))?;
            let error = Arc::new(Mutex::new(None));
            let errors = error.clone();
            device.on_uncaptured_error(Arc::new(move |e| {
                *errors.lock().unwrap() = Some(format!("{e}"));
            }));
            let errors = error.clone();
            device.set_device_lost_callback(move |reason, message| {
                *errors.lock().unwrap() = Some(format!("Device lost {reason:?}: {message}"));
            });
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture {
                            access: wgpu::StorageTextureAccess::WriteOnly,
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            view_dimension: wgpu::TextureViewDimension::D2,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::COMPUTE,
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
                label: None,
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            });
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Full resolution Gaussian"),
                source: wgpu::ShaderSource::Wgsl(include_str!("acceleration/glass.wgsl").into()),
            });
            let pipelines = ["blur_x", "blur_y", "compose"].map(|name| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(name),
                    layout: Some(&pipeline_layout),
                    module: &shader,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    cache: None,
                })
            });
            if let Some(e) = error.lock().unwrap().as_ref() {
                anyhow::bail!("{e}");
            }
            Ok(Self {
                device,
                queue,
                layout,
                pipelines,
                resources: Vec::new(),
                error,
            })
        }
        pub fn surface(
            &mut self,
            backdrop: &Pixmap,
            layer: &Pixmap,
            x: f32,
            y: f32,
            color: [u8; 4],
        ) -> Result<Pixmap> {
            if let Some(e) = self.error.lock().unwrap().as_ref() {
                anyhow::bail!("{e}");
            }
            // Upload only the card plus the Gaussian halo, at native pixel resolution.
            // Clamping at the canvas boundary matches the full-backdrop convolution.
            let px = x.round() as i32;
            let py = y.round() as i32;
            let left = (px - 36).clamp(0, backdrop.width() as i32 - 1) as u32;
            let top = (py - 36).clamp(0, backdrop.height() as i32 - 1) as u32;
            let right = (px + layer.width() as i32 + 36)
                .min(backdrop.width() as i32)
                .max(left as i32 + 1) as u32;
            let bottom = (py + layer.height() as i32 + 36)
                .min(backdrop.height() as i32)
                .max(top as i32 + 1) as u32;
            let size = (right - left, bottom - top, layer.width(), layer.height());
            if !self.resources.iter().any(|r| r.size == size) {
                // At most the scene's 128 components can own resource dimensions; old scene sizes are evicted.
                if self.resources.len() >= 16 {
                    self.resources.remove(0);
                }
                let (w, h, lw, lh) = size;
                let texture = |width, height| {
                    self.device.create_texture(&wgpu::TextureDescriptor {
                        label: None,
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::STORAGE_BINDING
                            | wgpu::TextureUsages::COPY_DST
                            | wgpu::TextureUsages::COPY_SRC,
                        view_formats: &[],
                    })
                };
                let textures = [
                    texture(w, h),
                    texture(w, h),
                    texture(lw, lh),
                    texture(lw, lh),
                ];
                let views = textures
                    .each_ref()
                    .map(|t| t.create_view(&Default::default()));
                let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: 48,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let groups = [(0, 1), (1, 2), (2, 3)].map(|(src, dst)| {
                    self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: None,
                        layout: &self.layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&views[src]),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&views[dst]),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: uniform.as_entire_binding(),
                            },
                        ],
                    })
                });
                let stride = (lw * 4).div_ceil(256) * 256;
                let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: (stride * lh) as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let [input, _, _, output] = textures;
                self.resources.push(Resources {
                    size,
                    input,
                    output,
                    uniform,
                    readback,
                    groups,
                    stride,
                });
            }
            let r = self.resources.iter().find(|r| r.size == size).unwrap();
            let (w, h, lw, lh) = size;
            let params = [
                w as f32,
                h as f32,
                lw as f32,
                lh as f32,
                (px - left as i32) as f32,
                (py - top as i32) as f32,
                0.,
                0.,
                color[0] as f32 / 255.,
                color[1] as f32 / 255.,
                color[2] as f32 / 255.,
                color[3] as f32 / 255.,
            ]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>();
            self.queue.write_buffer(&r.uniform, 0, &params);
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &r.input,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &backdrop.data()[((top * backdrop.width() + left) * 4) as usize..],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(backdrop.width() * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            let mut commands = self.device.create_command_encoder(&Default::default());
            for i in 0..3 {
                let mut pass = commands.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: None,
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.pipelines[i]);
                pass.set_bind_group(0, &r.groups[i], &[]);
                pass.dispatch_workgroups(
                    lw.div_ceil(16),
                    (lh + if i == 0 { 72 } else { 0 }).div_ceil(16),
                    1,
                );
            }
            commands.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &r.output,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &r.readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(r.stride),
                        rows_per_image: Some(lh),
                    },
                },
                wgpu::Extent3d {
                    width: lw,
                    height: lh,
                    depth_or_array_layers: 1,
                },
            );
            let submission = self.queue.submit([commands.finish()]);
            let (send, recv) = std::sync::mpsc::channel();
            r.readback
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    let _ = send.send(result);
                });
            self.device.poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_millis(500)),
            })?;
            recv.recv_timeout(Duration::from_millis(500))??;
            let mapped = r.readback.slice(..).get_mapped_range()?;
            let mut pixels = Vec::with_capacity((lw * lh * 4) as usize);
            for row in mapped.chunks_exact(r.stride as usize) {
                pixels.extend_from_slice(&row[..(lw * 4) as usize]);
            }
            drop(mapped);
            r.readback.unmap();
            if let Some(e) = self.error.lock().unwrap().as_ref() {
                anyhow::bail!("{e}");
            }
            ensure!(
                pixels.len() == (lw * lh * 4) as usize,
                "GPU readback length mismatch"
            );
            Pixmap::from_vec(pixels, IntSize::from_wh(lw, lh).unwrap()).context("GPU pixmap")
        }
    }
}
