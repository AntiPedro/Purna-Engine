//! Copied from AntiPedro/water `crate/src/gpu.rs`.
#![allow(dead_code)]
use purna_gfx::wgpu::*;
use std::borrow::Cow;

pub const HDR: TextureFormat = TextureFormat::Rgba16Float;
pub const DEPTH: TextureFormat = TextureFormat::Depth32Float;

pub fn shader(d: &Device, label: &str, parts: &[&str]) -> ShaderModule {
    d.create_shader_module(ShaderModuleDescriptor {
        label: Some(label),
        source: ShaderSource::Wgsl(Cow::Owned(parts.join("\n"))),
    })
}

#[derive(Clone, Copy)]
pub enum B {
    Uniform,
    Read,
    Write,
    Tex,
    TexArray,
    Depth,
    Store,
    StoreArray,
    Samp,
}

pub fn layout(d: &Device, vis: ShaderStages, items: &[B]) -> BindGroupLayout {
    let entries: Vec<_> = items
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let buf = |ty| BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            };
            let tex = |dim, sample| BindingType::Texture {
                sample_type: sample,
                view_dimension: dim,
                multisampled: false,
            };
            let st = |dim| BindingType::StorageTexture {
                access: StorageTextureAccess::WriteOnly,
                format: HDR,
                view_dimension: dim,
            };
            let float = TextureSampleType::Float { filterable: true };
            let ty = match b {
                B::Uniform => buf(BufferBindingType::Uniform),
                B::Read => buf(BufferBindingType::Storage { read_only: true }),
                B::Write => buf(BufferBindingType::Storage { read_only: false }),
                B::Tex => tex(TextureViewDimension::D2, float),
                B::TexArray => tex(TextureViewDimension::D2Array, float),
                B::Depth => tex(TextureViewDimension::D2, TextureSampleType::Depth),
                B::Store => st(TextureViewDimension::D2),
                B::StoreArray => st(TextureViewDimension::D2Array),
                B::Samp => BindingType::Sampler(SamplerBindingType::Filtering),
            };
            BindGroupLayoutEntry {
                binding: i as u32,
                visibility: vis,
                ty,
                count: None,
            }
        })
        .collect();
    d.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: None,
        entries: &entries,
    })
}

pub fn bind(d: &Device, l: &BindGroupLayout, res: &[BindingResource]) -> BindGroup {
    let entries: Vec<_> = res
        .iter()
        .enumerate()
        .map(|(i, r)| BindGroupEntry {
            binding: i as u32,
            resource: r.clone(),
        })
        .collect();
    d.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: l,
        entries: &entries,
    })
}

pub fn pipeline_layout(d: &Device, groups: &[&BindGroupLayout]) -> PipelineLayout {
    d.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: groups,
        push_constant_ranges: &[],
    })
}

pub fn compute(d: &Device, l: &PipelineLayout, m: &ShaderModule, entry: &str) -> ComputePipeline {
    d.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(l),
        module: m,
        entry_point: Some(entry),
        // rows and cols initialize every input before the first barrier;
        // each stage then fills the entire alternate bank before it is read.
        compilation_options: PipelineCompilationOptions {
            zero_initialize_workgroup_memory: !matches!(entry, "rows" | "cols"),
            ..Default::default()
        },
        cache: None,
    })
}

pub fn texture(
    d: &Device,
    w: u32,
    h: u32,
    layers: u32,
    mips: u32,
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: layers,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

pub fn view(t: &Texture) -> TextureView {
    t.create_view(&Default::default())
}

pub fn buffer(d: &Device, size: u64, usage: BufferUsages) -> Buffer {
    d.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage,
        mapped_at_creation: false,
    })
}
