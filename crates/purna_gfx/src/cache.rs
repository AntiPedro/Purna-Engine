//! Per-device resources. Keys are local to the owning renderer.
use std::collections::HashMap;
use wgpu::*;

/// Persistent slots for one device. Replacing a slot drops the previous resource.
#[derive(Default)]
pub struct Cache {
    buffers: HashMap<&'static str, Buffer>,
    targets: HashMap<&'static str, Texture>,
    shaders: HashMap<&'static str, ShaderModule>,
    pipelines: HashMap<&'static str, RenderPipeline>,
}
impl Cache {
    /// Get a writable buffer that can fit at least `bytes` bytes.
    pub fn buffer(
        &mut self,
        d: &Device,
        key: &'static str,
        bytes: u64,
        usage: BufferUsages,
    ) -> Buffer {
        let usage = usage | BufferUsages::COPY_DST;
        if let Some(b) = self
            .buffers
            .get(key)
            .filter(|b| b.size() >= bytes && b.usage() == usage)
        {
            return b.clone();
        }
        let b = d.create_buffer(&BufferDescriptor {
            label: Some(key),
            size: bytes
                .max(4)
                .next_power_of_two()
                .min(d.limits().max_buffer_size),
            usage,
            mapped_at_creation: false,
        });
        self.buffers.insert(key, b.clone());
        b
    }
    /// Reuse a single-sample target until its dimensions or format change.
    pub fn target(
        &mut self,
        d: &Device,
        key: &'static str,
        size: Extent3d,
        format: TextureFormat,
    ) -> Texture {
        if let Some(t) = self
            .targets
            .get(key)
            .filter(|t| t.size() == size && t.format() == format)
        {
            return t.clone();
        }
        let t = d.create_texture(&TextureDescriptor {
            label: Some(key),
            size,
            format,
            dimension: TextureDimension::D2,
            mip_level_count: 1,
            sample_count: 1,
            usage: TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.targets.insert(key, t.clone());
        t
    }
    /// Compile each unique WGSL source once.
    pub fn shader(&mut self, d: &Device, source: &'static str) -> ShaderModule {
        self.shaders
            .entry(source)
            .or_insert_with(|| {
                d.create_shader_module(ShaderModuleDescriptor {
                    label: None,
                    source: ShaderSource::Wgsl(source.into()),
                })
            })
            .clone()
    }
    /// Use a distinct key for each shader, format and pipeline state combination.
    pub fn pipeline(
        &mut self,
        key: &'static str,
        build: impl FnOnce() -> RenderPipeline,
    ) -> RenderPipeline {
        self.pipelines.entry(key).or_insert_with(build).clone()
    }
}
