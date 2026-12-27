//! Images of imported models and `SurfaceAppearance`, resized into one texture array so that
//! batching does not depend on which texture a vertex uses. Materials with more maps than a
//! vertex can name are listed in a storage buffer.
use purna_core::asset::Section;
use purna_gfx::wgpu::*;
use std::collections::HashMap;
use std::sync::Arc;

const SIDE: u32 = 512;
const LEVELS: u32 = SIDE.ilog2() + 1;
const MAX_LAYERS: u32 = 64;

/// Encoded image bytes.
pub(super) type Image = Arc<Vec<u8>>;

/// Most distinct materials that need more than the data packed into their vertices.
const MAX_MATERIALS: usize = 1024;

/// How an image's channels are read.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    /// sRGB colour with coverage in alpha.
    Color,
    /// sRGB colour whose alpha is ignored.
    Opaque,
    /// Linear values.
    Data,
}

/// Mirrors `MaterialRecord` in `scene.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Record {
    /// Colour, normal, metallic-roughness and occlusion layers (0: none).
    layers: [u32; 4],
    /// Metallic, roughness, normal scale, occlusion strength.
    factors: [f32; 4],
    /// Linear emissive RGB and its layer.
    emissive: [f32; 4],
    /// Two rows per map, in the order of `UvTransforms::maps`.
    uv: [[f32; 4]; 10],
}

/// Whether a section uses anything the packed vertex data cannot express.
fn needs_record(s: &Section) -> bool {
    s.emissive != [0.; 3]
        || (s.occlusion_texture.is_some() && s.occlusion_strength > 0.)
        || (s.normal_texture.is_some() && s.normal_scale != 1.)
        || s.uv_transforms.is_some()
}

type Levels = Vec<image::RgbaImage>;
struct Stream {
    jobs: std::sync::mpsc::Sender<(Image, Kind, u32)>,
    ready: std::sync::mpsc::Receiver<(u32, Option<Levels>)>,
}

fn decode(bytes: &Image, kind: Kind) -> Option<Levels> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let mut level = image::imageops::resize(
        &decoded.into_rgba8(),
        SIDE,
        SIDE,
        image::imageops::FilterType::Triangle,
    );
    if kind == Kind::Opaque {
        for pixel in level.pixels_mut() {
            pixel.0[3] = 255;
        }
    }
    if kind == Kind::Data {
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

    let mut levels = Vec::with_capacity(LEVELS as usize);
    for _ in 1..LEVELS {
        let next = half_size(&level);
        levels.push(level);
        level = next;
    }
    levels.push(level);
    Some(levels)
}

pub(super) struct Textures {
    stream: Option<Stream>,
    resident: [u32; 4],
    layout: BindGroupLayout,
    sampler: Sampler,
    texture: Texture,
    pub group: BindGroup,
    /// Byte buffer address to layer (1-based; 0 means untextured). The Arc keeps the key unique.
    layers: HashMap<(usize, Kind), (Image, u8)>,
    materials: Buffer,
    records: HashMap<[u8; std::mem::size_of::<Record>()], u32>,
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

fn bind(
    d: &Device,
    layout: &BindGroupLayout,
    texture: &Texture,
    sampler: &Sampler,
    materials: &Buffer,
) -> BindGroup {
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
            BindGroupEntry {
                binding: 2,
                resource: materials.as_entire_binding(),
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
        let materials = d.create_buffer(&BufferDescriptor {
            label: Some("materials"),
            size: 16 + (MAX_MATERIALS * std::mem::size_of::<Record>()) as u64,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = bind(d, &layout, &texture, &sampler, &materials);
        Self {
            materials,
            records: HashMap::new(),
            stream: None,
            resident: [0; 4],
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
        self.upload(d, q, bytes, Kind::Color)
    }

    /// Uploads the maps of an imported section. Returns its colour, normal and
    /// metallic-roughness layers, and a material record when those are not enough.
    pub fn section(
        &mut self,
        d: &Device,
        q: &Queue,
        images: &[Image],
        section: &Section,
    ) -> ([u8; 3], Option<u32>) {
        let mut load = |index: Option<u32>, kind| {
            index
                .and_then(|i| images.get(i as usize))
                .map_or(0, |t| self.upload(d, q, t, kind))
        };
        let layers = [
            load(section.texture, Kind::Color),
            load(section.normal_texture, Kind::Data),
            load(section.metallic_roughness_texture, Kind::Data),
        ];
        if !needs_record(section) {
            return (layers, None);
        }
        let glow = load(section.emissive_texture, Kind::Opaque);
        let occlusion = load(section.occlusion_texture, Kind::Data);
        // A glow map that could not be uploaded must not light the whole surface.
        let emissive = if section.emissive_texture.is_some() && glow == 0 {
            [0.; 3]
        } else {
            section.emissive
        };
        let [r, g, b] = emissive;
        let transforms = section.uv_transforms.unwrap_or_default().maps();
        let record = Record {
            layers: [layers[0], layers[1], layers[2], occlusion].map(u32::from),
            factors: [
                section.metallic.clamp(0., 1.),
                section.roughness.clamp(0., 1.),
                section.normal_scale,
                section.occlusion_strength.clamp(0., 1.),
            ],
            emissive: [r, g, b, f32::from(glow)],
            uv: std::array::from_fn(|i| {
                let [x, y, z] = transforms[i / 2][i % 2];
                [x, y, z, 0.]
            }),
        };
        (layers, self.material(q, &record))
    }

    /// Index of a record, writing it on first use. `None` when the table is full.
    fn material(&mut self, q: &Queue, record: &Record) -> Option<u32> {
        let key = bytemuck::cast(*record);
        if let Some(&index) = self.records.get(&key) {
            return Some(index);
        }
        let index = self.records.len();
        if index >= MAX_MATERIALS {
            return None;
        }
        let offset = 16 + (index * std::mem::size_of::<Record>()) as u64;
        q.write_buffer(&self.materials, offset, bytemuck::bytes_of(record));
        self.records.insert(key, index as u32);
        Some(index as u32)
    }

    pub fn upload(&mut self, d: &Device, q: &Queue, bytes: &Image, kind: Kind) -> u8 {
        let key = (Arc::as_ptr(bytes) as usize, kind);
        if let Some((_, layer)) = self.layers.get(&key) {
            return *layer;
        }
        if self.used >= MAX_LAYERS {
            return 0;
        }
        let slot = self.used;
        let queued = self
            .stream
            .as_ref()
            .is_some_and(|s| s.jobs.send((bytes.clone(), kind, slot)).is_ok());
        if !queued {
            let Some(levels) = decode(bytes, kind) else {
                self.layers.insert(key, (bytes.clone(), 0));
                return 0;
            };
            self.install(d, q, slot, levels);
        }
        self.used += 1;
        let layer = self.used as u8;
        self.layers.insert(key, (bytes.clone(), layer));
        layer
    }

    pub fn stream(&mut self) {
        if self.stream.is_some() {
            return;
        }
        // Each slot is requested once, so the input queue cannot exceed MAX_LAYERS.
        let (jobs, rx) = std::sync::mpsc::channel::<(Image, Kind, u32)>();
        let (tx, ready) = std::sync::mpsc::sync_channel(2);
        if std::thread::Builder::new()
            .name("texture-decode".into())
            .spawn(move || {
                while let Ok((bytes, kind, slot)) = rx.recv() {
                    let levels = decode(&bytes, kind);
                    if tx.send((slot, levels)).is_err() {
                        break;
                    }
                }
            })
            .is_ok()
        {
            self.stream = Some(Stream { jobs, ready });
        }
    }

    pub fn poll(&mut self, d: &Device, q: &Queue) {
        if let Some((slot, Some(levels))) =
            self.stream.as_ref().and_then(|s| s.ready.try_recv().ok())
        {
            self.install(d, q, slot, levels);
        }
    }

    fn install(&mut self, d: &Device, q: &Queue, slot: u32, levels: Levels) {
        if slot >= self.texture.depth_or_array_layers() {
            self.grow(d, q, (slot + 1).next_power_of_two());
        }
        for (mip, level) in (0..LEVELS).zip(levels) {
            let side = level.width();
            q.write_texture(
                TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: mip,
                    origin: Origin3d {
                        x: 0,
                        y: 0,
                        z: slot,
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

        // Publish only after all mip uploads. Cached vertices keep their slot IDs.
        self.resident[(slot / 32) as usize] |= 1 << (slot % 32);
        q.write_buffer(&self.materials, 0, bytemuck::bytes_of(&self.resident));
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
                    depth_or_array_layers: self.texture.depth_or_array_layers(),
                },
            );
        }
        q.submit([encoder.finish()]);
        self.texture = next;
        self.group = bind(
            d,
            &self.layout,
            &self.texture,
            &self.sampler,
            &self.materials,
        );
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
