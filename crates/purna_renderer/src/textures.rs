//! Images of imported models and `SurfaceAppearance`, resized into one texture array so that
//! batching does not depend on which texture a vertex uses.
use purna_gfx::wgpu::*;
use std::collections::HashMap;
use std::sync::Arc;

const SIDE: u32 = 512;
const LEVELS: u32 = SIDE.ilog2() + 1;
const MAX_LAYERS: u32 = 64;

/// Encoded image bytes.
pub(super) type Image = Arc<Vec<u8>>;

pub(super) struct Textures {
    layout: BindGroupLayout,
    sampler: Sampler,
    texture: Texture,
    pub group: BindGroup,
    /// Byte buffer address to layer (1-based; 0 means untextured). The Arc keeps the key unique.
    layers: HashMap<(usize, bool), (Image, u8)>,
    used: u32,
    /// Project files referenced by `SurfaceAppearance.ColorMap`.
    root: std::path::PathBuf,
    files: HashMap<String, Option<Image>>,
}

/// Box-filter in linear light, weighting RGB by coverage to avoid dark halos.
fn half_size(src: &image::RgbaImage) -> image::RgbaImage {
    use std::sync::LazyLock;
    static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
        std::array::from_fn(|i| {
            let v = i as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    static SRGB: LazyLock<[u8; 4097]> = LazyLock::new(|| {
        std::array::from_fn(|i| {
            let v = i as f32 / 4096.;
            let s = if v <= 0.0031308 {
                v * 12.92
            } else {
                1.055 * v.powf(1. / 2.4) - 0.055
            };
            (s * 255.).round() as u8
        })
    });
    image::RgbaImage::from_fn(src.width() / 2, src.height() / 2, |x, y| {
        let mut sum = [0.; 3];
        let mut alpha = 0u32;
        for j in 0..2 {
            for i in 0..2 {
                let pixel = src.get_pixel(x * 2 + i, y * 2 + j);
                alpha += u32::from(pixel[3]);
                for c in 0..3 {
                    sum[c] += LINEAR[pixel[c] as usize] * f32::from(pixel[3]);
                }
            }
        }
        let [r, g, b] = sum.map(|v| SRGB[(v * 4096. / alpha.max(1) as f32).round() as usize]);
        image::Rgba([r, g, b, ((alpha + 2) / 4) as u8])
    })
}
fn array(d: &Device, layers: u32) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: Some("model textures"),
        size: Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: layers,
        },
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage: TextureUsages::COPY_DST | TextureUsages::COPY_SRC | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn level_of(texture: &Texture, mip: u32) -> TexelCopyTextureInfo<'_> {
    TexelCopyTextureInfo {
        texture,
        mip_level: mip,
        origin: Origin3d::ZERO,
        aspect: TextureAspect::All,
    }
}

fn bind(d: &Device, layout: &BindGroupLayout, texture: &Texture, sampler: &Sampler) -> BindGroup {
    let view = texture.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    });
    d.create_bind_group(&BindGroupDescriptor {
        label: Some("model textures"),
        layout,
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&view),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::Sampler(sampler),
            },
        ],
    })
}

impl Textures {
    /// `layout` is group 2 of the scene pipeline.
    pub fn new(d: &Device, layout: BindGroupLayout) -> Self {
        let sampler = d.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let texture = array(d, 1);
        let group = bind(d, &layout, &texture, &sampler);
        Self {
            layout,
            sampler,
            texture,
            group,
            layers: HashMap::new(),
            used: 0,
            root: ".".into(),
            files: HashMap::new(),
        }
    }

    pub fn set_root(&mut self, path: &std::path::Path) -> bool {
        if self.root == path {
            return false;
        }
        self.root = path.to_owned();
        self.files.clear();
        true
    }
    /// Reads a project-relative image once.
    pub fn file(&mut self, path: &str) -> Option<Image> {
        self.files
            .entry(path.to_owned())
            .or_insert_with(|| {
                let file = std::path::Path::new(path);
                let local = file
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)));
                let file = self.root.join(file);
                if !local || !file.is_file() {
                    return None;
                }
                std::fs::read(file).ok().map(Arc::new)
            })
            .clone()
    }

    /// Layer of an image, uploading it on first use. 0 when it cannot be decoded or the array
    /// is full.
    pub fn layer(&mut self, d: &Device, q: &Queue, bytes: &Image) -> u8 {
        self.upload(d, q, bytes, false)
    }

    pub fn upload(&mut self, d: &Device, q: &Queue, bytes: &Image, data: bool) -> u8 {
        let key = (Arc::as_ptr(bytes) as usize, data);
        if let Some((_, layer)) = self.layers.get(&key) {
            return *layer;
        }
        if self.used >= MAX_LAYERS {
            return 0;
        }
        let Ok(decoded) = image::load_from_memory(bytes) else {
            self.layers.insert(key, (bytes.clone(), 0));
            return 0;
        };
        if self.used >= self.texture.depth_or_array_layers() {
            self.grow(d, q, (self.used * 2).min(MAX_LAYERS));
        }
        let mut level = image::imageops::resize(
            &decoded.into_rgba8(),
            SIDE,
            SIDE,
            image::imageops::FilterType::Triangle,
        );
        if data {
            // Encode linear channels for the shared sRGB array before mip filtering.
            static ENCODE: std::sync::LazyLock<[u8; 256]> = std::sync::LazyLock::new(|| {
                std::array::from_fn(|i| {
                    let v = i as f32 / 255.;
                    let s = if v <= 0.0031308 {
                        12.92 * v
                    } else {
                        1.055 * v.powf(1. / 2.4) - 0.055
                    };
                    (s * 255.).round() as u8
                })
            });
            for pixel in level.pixels_mut() {
                for c in &mut pixel.0[..3] {
                    *c = ENCODE[usize::from(*c)];
                }
                pixel.0[3] = 255;
            }
        }
        for mip in 0..LEVELS {
            let side = (SIDE >> mip).max(1);
            if mip > 0 {
                level = half_size(&level);
            }
            q.write_texture(
                TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: mip,
                    origin: Origin3d {
                        x: 0,
                        y: 0,
                        z: self.used,
                    },
                    aspect: TextureAspect::All,
                },
                level.as_raw(),
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: Some(side),
                },
                Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.used += 1;
        let layer = self.used as u8;
        self.layers.insert(key, (bytes.clone(), layer));
        layer
    }

    fn grow(&mut self, d: &Device, q: &Queue, layers: u32) {
        let next = array(d, layers);
        let mut encoder = d.create_command_encoder(&Default::default());
        for mip in 0..LEVELS {
            let side = (SIDE >> mip).max(1);
            encoder.copy_texture_to_texture(
                level_of(&self.texture, mip),
                level_of(&next, mip),
                Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: self.used,
                },
            );
        }
        q.submit([encoder.finish()]);
        self.texture = next;
        self.group = bind(d, &self.layout, &self.texture, &self.sampler);
    }
}

#[test]
fn project_texture_mips_keep_linear_brightness_and_transparent_edges() {
    let mut src = image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 0, 255]));
    for x in 0..2 {
        src.put_pixel(x, 0, image::Rgba([255; 4]));
    }
    assert_eq!(half_size(&src).get_pixel(0, 0).0, [188, 188, 188, 255]);
    for x in 0..2 {
        src.put_pixel(x, 1, image::Rgba([255, 0, 0, 0]));
    }
    assert_eq!(half_size(&src).get_pixel(0, 0).0, [255, 255, 255, 128]);
}
