//! Camera-facing particle quads, depth tested against the scene without writing depth.
use crate::glam::{Mat4, Vec3};
use purna_gfx::wgpu::*;
use std::collections::HashMap;

/// Untextured sprites are a soft disc, or a thin cross.
pub const DISC: u32 = 0;
pub const CROSS: u32 = 1;
const LAYERS: u32 = 16;
const SIDE: u32 = 128;
const LIMIT: usize = 4096;

/// One particle in world space.
#[derive(Clone, Debug, PartialEq)]
pub struct Sprite {
    pub position: [f32; 3],
    /// Half the width of the quad before the glow halo, in studs.
    pub radius: f32,
    /// Premultiplied sRGB; alpha below the color makes it additive.
    pub color: [u8; 4],
    /// Radians.
    pub rotation: f32,
    pub shape: u32,
    /// Extra halo, 0 to 1.
    pub glow: f32,
    /// Project-relative PNG or JPEG.
    pub texture: Option<String>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Raw {
    place: [f32; 4],
    color: [f32; 4],
    /// Rotation, shape, texture layer plus one (zero means none), glow.
    look: [f32; 4],
}

pub(crate) struct Sprites {
    pipeline: RenderPipeline,
    group: BindGroup,
    camera: Buffer,
    instances: Buffer,
    atlas: Texture,
    loaded: HashMap<String, Option<u32>>,
    count: u32,
}

impl Sprites {
    pub fn new(d: &Device, color: TextureFormat, depth: TextureFormat, samples: u32) -> Self {
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("particles"),
            source: ShaderSource::Wgsl(include_str!("sprites.wgsl").into()),
        });
        let attributes = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("particles"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<Raw>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &attributes,
                }],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: color,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            depth_stencil: Some(DepthStencilState {
                format: depth,
                depth_write_enabled: false,
                depth_compare: CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            primitive: Default::default(),
            multisample: MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview: None,
            cache: None,
        });
        let buffer = |size, usage| {
            d.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let camera = buffer(96, BufferUsages::UNIFORM);
        let instances = buffer(
            (LIMIT * std::mem::size_of::<Raw>()) as u64,
            BufferUsages::VERTEX,
        );
        let atlas = d.create_texture(&TextureDescriptor {
            label: Some("particle textures"),
            size: Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: LAYERS,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = atlas.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&view),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self {
            pipeline,
            group,
            camera,
            instances,
            atlas,
            loaded: HashMap::new(),
            count: 0,
        }
    }

    /// The array layer holding `path`, loading it on first use.
    fn layer(&mut self, q: &Queue, path: &str) -> Option<u32> {
        if let Some(found) = self.loaded.get(path) {
            return *found;
        }
        let used = self.loaded.values().flatten().count() as u32;
        let pixels = (used < LAYERS).then(|| load(path)).flatten();
        let layer = pixels.map(|data| {
            q.write_texture(
                TexelCopyTextureInfo {
                    texture: &self.atlas,
                    mip_level: 0,
                    origin: Origin3d {
                        x: 0,
                        y: 0,
                        z: used,
                    },
                    aspect: TextureAspect::All,
                },
                &data,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIDE * 4),
                    rows_per_image: Some(SIDE),
                },
                Extent3d {
                    width: SIDE,
                    height: SIDE,
                    depth_or_array_layers: 1,
                },
            );
            used
        });
        self.loaded.insert(path.to_owned(), layer);
        layer
    }

    /// Uploads the sprites far to near, so blending composes correctly.
    pub fn prepare(&mut self, q: &Queue, sprites: &[Sprite], vp: Mat4, eye: Vec3) {
        let distance = |s: &Sprite| Vec3::from_array(s.position).distance_squared(eye);
        let mut order: Vec<&Sprite> = sprites.iter().take(LIMIT).collect();
        order.sort_by(|a, b| distance(b).total_cmp(&distance(a)));
        let raw: Vec<Raw> = order
            .into_iter()
            .map(|s| {
                let layer = s.texture.as_deref().and_then(|p| self.layer(q, p));
                let [x, y, z] = s.position;
                Raw {
                    place: [x, y, z, s.radius],
                    color: s.color.map(|c| f32::from(c) / 255.),
                    look: [
                        s.rotation,
                        s.shape as f32,
                        layer.map_or(0., |l| (l + 1) as f32),
                        s.glow,
                    ],
                }
            })
            .collect();
        self.count = raw.len() as u32;
        if self.count == 0 {
            return;
        }
        // Right and up of the view, read back from the projection rows.
        let row = |i: usize| vp.row(i).truncate().normalize_or_zero();
        let mut camera = vp.to_cols_array().to_vec();
        camera.extend(row(0).extend(0.).to_array());
        camera.extend(row(1).extend(0.).to_array());
        q.write_buffer(&self.camera, 0, bytemuck::cast_slice(&camera));
        q.write_buffer(&self.instances, 0, bytemuck::cast_slice(&raw));
    }

    pub fn draw(&self, pass: &mut RenderPass<'_>) -> u32 {
        if self.count > 0 {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..6, 0..self.count);
        }
        self.count
    }
}

/// Premultiplied square pixels. Only project-relative files of a sane size are read.
fn load(path: &str) -> Option<Vec<u8>> {
    let file = std::path::Path::new(path);
    let local = file
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !local || std::fs::metadata(file).ok()?.len() > 32 << 20 {
        return None;
    }
    let image = image::load_from_memory(&std::fs::read(file).ok()?)
        .ok()?
        .into_rgba8();
    let mut small =
        image::imageops::resize(&image, SIDE, SIDE, image::imageops::FilterType::Triangle);
    for p in small.pixels_mut() {
        let a = u16::from(p[3]);
        for c in &mut p.0[..3] {
            *c = (u16::from(*c) * a / 255) as u8;
        }
    }
    Some(small.into_raw())
}
