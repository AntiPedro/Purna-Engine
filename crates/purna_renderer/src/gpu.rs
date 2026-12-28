// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
use purna_core::Value;
use purna_gfx::{cache::Cache, wgpu::*};
use std::sync::mpsc;
const COLOR: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub(super) struct Vertex {
    p: [f32; 3],
    n: [f32; 3],
    uv: [f32; 2],
    /// sRGB colour and alpha of the source material.
    color: [u8; 4],
    /// Texture layer (0: none), metallic, roughness, flags (1: own material, 2: overlay).
    extra: [u8; 4],
}
const LAYOUT: [VertexAttribute; 5] = vertex_attr_array![
    0=>Float32x3,
    1=>Float32x3,
    2=>Float32x2,
    3=>Unorm8x4,
    4=>Uint8x4
];
type PackedKey = (usize, u64, u8);
type PackedEntry = (Option<purna_core::Geometry>, std::sync::Arc<Packed>);
struct Packed {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}
mod clusters;
mod shadows;
use clusters::Cluster;
/// Planar coordinates for triangles that have none, chosen by the face normal.
fn box_uv(p: [f32; 3], n: [f32; 3]) -> [f32; 2] {
    let [x, y, z] = n.map(f32::abs);
    if x >= y && x >= z {
        [0.5 - p[2] * n[0].signum(), 0.5 - p[1]]
    } else if y >= z {
        [p[0] + 0.5, p[2] + 0.5]
    } else {
        [0.5 + p[0] * n[2].signum(), 0.5 - p[1]]
    }
}
impl Packed {
    fn from_mesh(mesh: &purna_render::Mesh) -> Self {
        Self::build(
            mesh.positions
                .iter()
                .zip(&mesh.normals)
                .map(|(&p, &n)| Vertex {
                    p,
                    n,
                    ..Default::default()
                }),
        )
    }
    /// A mesh with imported data and/or a `SurfaceAppearance` layer on top.
    fn styled(
        mesh: &purna_render::Mesh,
        asset: Option<&purna_core::asset::MeshAsset>,
        layers: &[([u8; 3], Option<u32>)],
        maps: &[(&SurfaceMap, u8)],
    ) -> Self {
        let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        let mut vertices: Vec<Vertex> = mesh
            .positions
            .iter()
            .zip(&mesh.normals)
            .enumerate()
            .map(|(i, (&p, &n))| Vertex {
                p,
                n,
                uv: asset
                    .and_then(|a| a.uvs.get(i).copied())
                    .unwrap_or_else(|| box_uv(p, n)),
                color: [255; 4],
                extra: [0; 4],
            })
            .collect();
        for (section, &([layer, normal, mr], record)) in
            asset.iter().flat_map(|a| &a.sections).zip(layers)
        {
            // Three 7-bit texture indices and two 5-bit factors fit alongside the
            // high marker bit without changing the static or skinned vertex stride.
            // Bit 30 without bit 31 names a material record; flags never reach it.
            let extra = if let Some(index) = record {
                (0x4000_0000u32 | index).to_le_bytes()
            } else if normal == 0 && mr == 0 {
                [layer, byte(section.metallic), byte(section.roughness), 1]
            } else {
                let factor = |v: f32| (v.clamp(0., 1.) * 31.).round() as u32;
                (0x8000_0000u32
                    | u32::from(layer)
                    | (u32::from(normal) << 7)
                    | (u32::from(mr) << 14)
                    | (factor(section.metallic) << 21)
                    | (factor(section.roughness) << 26))
                    .to_le_bytes()
            };
            let end = (section.start + section.count) as usize;
            for v in vertices
                .get_mut(section.start as usize..end)
                .into_iter()
                .flatten()
            {
                v.color = section.color.map(byte);
                v.extra = extra;
            }
        }
        if maps.is_empty() {
            return Self::build(vertices.into_iter());
        }
        for v in &mut vertices {
            let axis = Vec3::from(v.n).abs().max_element();
            let side = v.n.iter().position(|n| n.abs() == axis).unwrap_or(0);
            let face = side + 3 * usize::from(v.n[side] < 0.);
            if let Some(&(map, layer)) = maps
                .iter()
                .rev()
                .find(|(map, layer)| *layer > 0 && map.face.is_none_or(|f| f == face))
            {
                let uv = if map.face.is_some() {
                    box_uv(v.p, v.n)
                } else {
                    v.uv
                };
                let uv = if let Some([x, y, z]) = map.tiles {
                    let span = match side {
                        0 => [z, y],
                        1 => [x, z],
                        _ => [x, y],
                    };
                    let uv = box_uv(v.p, v.n);
                    [uv[0] * span[0], uv[1] * span[1]]
                } else {
                    uv
                };
                let [s, c] = map.rotation;
                let [x, y] = uv.map(|v| v - 0.5);
                let turned = [x * c - y * s + 0.5, x * s + y * c + 0.5];
                v.uv = std::array::from_fn(|i| turned[i] * map.repeat[i] + map.offset[i]);
                v.color = map.tint.map(byte);
                v.extra = [
                    layer,
                    0,
                    204,
                    if map.face.is_some() {
                        7
                    } else if map.overlay {
                        3
                    } else {
                        1
                    },
                ];
            }
        }
        Self::build(vertices.into_iter())
    }
    fn build(source: impl Iterator<Item = Vertex>) -> Self {
        let mut vertices = Vec::new();
        let mut unique = std::collections::HashMap::new();
        let indices = source
            .map(|v| {
                let key: [u32; 10] = bytemuck::cast(v);
                *unique.entry(key).or_insert_with(|| {
                    let id = vertices.len() as u32;
                    vertices.push(v);
                    id
                })
            })
            .collect();
        Self { vertices, indices }
    }
}
static PACKED: std::sync::LazyLock<[Packed; 5]> =
    std::sync::LazyLock::new(|| std::array::from_fn(|i| Packed::from_mesh(&mesh::PRIMITIVES[i])));
/// Keep the fast water surface animated even if a driver is still compiling FFT.
static PREVIEW_WATER: std::sync::LazyLock<Packed> = std::sync::LazyLock::new(|| {
    let cube = &PACKED[0];
    let mut corners: Vec<_> = cube
        .indices
        .iter()
        .map(|&idx| cube.vertices[idx as usize])
        .filter(|v| v.n[1] < 0.9)
        .collect();
    const N: u32 = 24;
    for z in 0..N {
        for x in 0..N {
            for (dx, dz) in [(0, 0), (0, 1), (1, 0), (1, 0), (0, 1), (1, 1)] {
                corners.push(Vertex {
                    p: [
                        (x + dx) as f32 / N as f32 - 0.5,
                        0.5,
                        (z + dz) as f32 / N as f32 - 0.5,
                    ],
                    n: [0., 1., 0.],
                    ..Default::default()
                });
            }
        }
    }
    Packed::build(corners.into_iter())
});
/// Share shoreline heights across adjoining wet cells. Dry columns have no lid.
fn flow_mesh(
    g: &purna_core::water::FlowGrid,
    inv: Mat4,
    model: &purna_core::DataModel,
    id: purna_core::InstanceId,
) -> Packed {
    let waves = purna_core::water::swell(model, id, model.water.seconds);
    let speed = purna_core::gui::number(model, id, "RippleSpeed", 12.).clamp(0., 60.);
    let decay = purna_core::gui::number(model, id, "RippleDamping", 1.5).clamp(0., 10.);
    let [vx, _, vz] = purna_core::water::current(model, id);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let rows = g.depth.len() / g.width;
    let [dx, dz] = g.step;
    let wet = |x: usize, z: usize| x < g.width && z < rows && g.depth[z * g.width + x] > 0.002;
    let mut heights = vec![0.; (g.width + 1) * (rows + 1)];
    for z in 0..=rows {
        for x in 0..=g.width {
            let (mut sum, mut count, mut water_depth) = (0., 0., 0.);
            for a in [x.wrapping_sub(1), x] {
                for b in [z.wrapping_sub(1), z] {
                    if wet(a, b) {
                        let k = b * g.width + a;
                        sum += g.bed[k] + g.depth[k];
                        water_depth += g.depth[k];
                        count += 1.;
                    }
                }
            }
            if count > 0. {
                let wx = g.origin[0] + x as f32 * dx;
                let wz = g.origin[1] + z as f32 * dz;
                let limit = 0.42 * water_depth / count;
                let offset = purna_core::water::sample_swell(waves, wx, wz)
                    + model.water.height(id, [wx, wz], speed, decay);
                heights[z * (g.width + 1) + x] = sum / count + offset.clamp(-limit, limit);
            }
        }
    }
    for i in 0..g.depth.len() {
        let (x, z) = (i % g.width, i / g.width);
        if !wet(x, z) {
            continue;
        }
        let corners = [(x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)].map(|(a, b)| {
            Vec3::new(
                g.origin[0] + a as f32 * dx,
                heights[b * (g.width + 1) + a],
                g.origin[1] + b as f32 * dz,
            )
        });
        let mut quad = |points: [Vec3; 4], normal: Vec3| {
            let start = vertices.len() as u32;
            vertices.extend(points.map(|p| Vertex {
                p: inv.transform_point3(p).to_array(),
                n: normal.to_array(),
                uv: [g.velocity[i][0] + vx, g.velocity[i][1] + vz],
                color: [(g.foam[i] * 255.) as u8, 0, 0, 0],
                extra: [1, 0, 0, 0],
            }));
            indices.extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        };
        let normal = (corners[2] - corners[0])
            .cross(corners[3] - corners[1])
            .normalize_or_zero();
        quad(corners, normal);
        for (edge, (a, b, n)) in [
            (x.wrapping_sub(1), z, -Vec3::X),
            (x, z + 1, Vec3::Z),
            (x + 1, z, Vec3::X),
            (x, z.wrapping_sub(1), -Vec3::Z),
        ]
        .into_iter()
        .enumerate()
        {
            if wet(a, b) {
                continue;
            }
            let u = corners[edge];
            let v = corners[(edge + 1) % 4];
            let bottom = g.bed[i] - dx.max(dz) * 0.35;
            quad(
                [
                    v,
                    u,
                    Vec3::new(u.x, bottom, u.z),
                    Vec3::new(v.x, bottom, v.z),
                ],
                n,
            );
        }
    }
    for f in &g.falls {
        let center = |i: usize| {
            Vec3::new(
                g.origin[0] + (i % g.width) as f32 * dx,
                0.,
                g.origin[1] + (i / g.width) as f32 * dz,
            )
        };
        let travel = center(f.to) - center(f.from);
        let n = travel.normalize();
        let across = Vec3::Y.cross(n) * 0.5 * (n.x.abs() * dz + n.z.abs() * dx);
        let point = |age: f32| {
            center(f.from) + travel * (0.5 + 0.4 * (age * 3.).min(1.)) + Vec3::Y * f.y(age)
        };
        let upper = point(f.age);
        let lower = point(f.age + 1. / 30.);
        let start = vertices.len() as u32;
        vertices.extend(
            [
                upper - across,
                upper + across,
                lower + across,
                lower - across,
            ]
            .map(|p| Vertex {
                p: inv.transform_point3(p).to_array(),
                n: n.to_array(),
                uv: [n.x * 3., n.z * 3.],
                extra: [1, 0, 0, 0],
                color: [150, 0, 0, 0],
            }),
        );
        indices.extend([start, start + 1, start + 2, start, start + 2, start + 3]);
    }
    Packed { vertices, indices }
}
/// Coarser spheres and cylinders, indexed by `[shape - 1][level - 1]`.
static PACKED_COARSE: std::sync::LazyLock<[[Packed; 2]; 2]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|shape| {
        std::array::from_fn(|level| Packed::from_mesh(&mesh::detail(shape + 1, level as u8 + 1)))
    })
});
#[test]
fn packed_primitives_preserve_order() {
    for (packed, original) in PACKED.iter().zip(mesh::PRIMITIVES.iter()) {
        assert_eq!(packed.indices.len(), original.positions.len());
        for (i, &index) in packed.indices.iter().enumerate() {
            let v = packed.vertices[index as usize];
            assert_eq!(v.p, original.positions[i]);
            assert_eq!(v.n, original.normals[i]);
        }
    }
}
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Instance {
    model: [f32; 16],
    normal: [f32; 16],
    color: [f32; 4],
    material: [f32; 4],
}
struct Timer {
    set: QuerySet,
    resolve: Buffer,
    read: Buffer,
    pending: Option<mpsc::Receiver<bool>>,
}
impl Timer {
    fn new(d: &Device) -> Self {
        let buffer = |usage| {
            d.create_buffer(&BufferDescriptor {
                label: None,
                size: 32,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            set: d.create_query_set(&QuerySetDescriptor {
                label: None,
                ty: QueryType::Timestamp,
                count: 4,
            }),
            resolve: buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
            read: buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST),
            pending: None,
        }
    }
    fn poll(&mut self, q: &Queue) -> Option<[f64; 2]> {
        let ok = self.pending.as_ref()?.try_recv().ok()?;
        self.pending = None;
        if !ok {
            return None;
        }
        let range = self.read.slice(..).get_mapped_range();
        let v: &[u64] = bytemuck::cast_slice(&range);
        let elapsed = [v[1].saturating_sub(v[0]), v[3].saturating_sub(v[2])];
        drop(range);
        self.read.unmap();
        Some(elapsed.map(|x| x as f64 * q.get_timestamp_period() as f64 / 1e6))
    }
    fn map(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.read.slice(..).map_async(MapMode::Read, move |r| {
            let _ = tx.send(r.is_ok());
        });
    }
}
/// One independently resizable offscreen viewport per device.
#[derive(Clone, Copy)]
struct StaticSpan {
    key: PackedKey,
    vertices: usize,
    indices: usize,
}
struct Prepared {
    static_spans: Vec<StaticSpan>,
    skin_offset: Option<u64>,
    indirect: Option<cull::Commands>,
    key: (u64, Mat4, bool, bool, bool, u64),
    vertices: Buffer,
    indices: Buffer,
    index_data: Vec<u32>,
    object_groups: [BindGroup; 2],
    bytes: Vec<u8>,
    mesh_vertices: Vec<Vertex>,
    batches: Vec<(std::ops::Range<u32>, std::ops::Range<u32>)>,
    shadow_ranges: [std::ops::Range<usize>; 4],
    scene_end: usize,
    /// The shadow maps must be redrawn for this preparation.
    shadows_dirty: [bool; 4],
    transparent: Option<usize>,
}
/// GPU scene and persistent draw input cache.
pub struct Renderer {
    skin: Option<skin::Skin>,
    culler: Option<cull::Culler>,
    cache: Cache,
    size: [u32; 2],
    color: TextureView,
    depth: TextureView,
    msaa: Option<TextureView>,
    msaa_depth: Option<Texture>,
    pipeline: RenderPipeline,
    shadow_pipeline: RenderPipeline,
    shadow: [TextureView; 4],
    light_matrix: [Buffer; 4],
    light_group: [BindGroup; 4],
    uniform: Buffer,
    pending_atlas: Option<Texture>,
    group: BindGroup,
    vertices: Vec<Vertex>,
    timer: Option<Timer>,
    /// Last completed shadow + scene GPU interval, in milliseconds.
    pub gpu_ms: Option<f64>,
    /// Shadow and scene intervals from the same frame.
    pub passes: Option<[f64; 2]>,
    /// Draw calls and triangle candidates before GPU rejection, including shadows.
    pub submitted: [u64; 2],
    /// Enable shadow casters.
    pub shadows: bool,
    /// Honour `Workspace.StreamingEnabled`. Off while editing, so no part is hidden.
    pub streaming: bool,
    /// Bright-pass halo after tone mapping.
    pub bloom: bool,
    /// Apply a mild saturation and contrast adjustment.
    pub grade: bool,
    post: Option<post::Post>,
    particles: Option<sprites::Sprites>,
    /// World-space particles drawn by the next frames.
    pub sprites: Vec<Sprite>,
    world: World,
    /// CPU milliseconds for sync, culling, shadow lists + encoding, and scene encoding.
    pub cpu_ms: [f64; 4],
    display: Vec<Option<(Mat4, Mat4)>>,
    /// Model revision, cascades and shadow toggle that the shadow maps currently hold.
    shadow_key: Option<shadows::State>,
    /// Packed imported meshes, keyed by geometry pointer. Packing hashes every vertex.
    clusters: std::collections::HashMap<PackedKey, Cluster>,
    #[cfg(test)]
    pub(super) reused_static_geometry: bool,
    pub cluster_triangles: [usize; 2],
    packed: std::collections::HashMap<PackedKey, PackedEntry>,
    textures: textures::Textures,
    prepared: Option<Prepared>,
    // Retain capacity across interpolated frames, including all four cascades.
    instance_scratch: Vec<Instance>,
    sea: Option<crate::ocean::Sea>,
    // Offline draws require the final image immediately. Interactive clients may preview.
    interactive: Option<bool>,
    ocean_task: Option<std::thread::JoinHandle<crate::ocean::Sea>>,
    ocean_failed: bool,
    ocean_started: Option<std::time::Instant>,
    volumes: Vec<(purna_core::InstanceId, Mat4)>,
    preview_time: std::time::Instant,
    preview_offset: u64,
    samples: u32,
}
fn views(d: &Device, cache: &mut Cache, [width, height]: [u32; 2]) -> (TextureView, TextureView) {
    let size = Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let mut view = |name, format| {
        cache
            .target(d, name, size, format)
            .create_view(&Default::default())
    };
    (view("color", COLOR), view("depth", DEPTH))
}
impl Renderer {
    /// Allow the normal scene shader to draw water before the FFT resources are ready.
    pub fn interactive_water(&mut self, detail: bool) {
        self.interactive = Some(detail);
    }
    pub fn water_loading(&self) -> bool {
        self.interactive != Some(false) && self.water_visible() && self.ocean_task.is_some()
    }
    pub fn ocean_ready(&self) -> bool {
        self.sea.is_some()
    }
    pub fn water_visible(&self) -> bool {
        !self.volumes.is_empty()
    }
    pub fn water_failed(&self) -> bool {
        self.interactive != Some(false) && self.ocean_failed
    }
    pub fn water_slow(&self) -> bool {
        self.water_loading()
            && self
                .ocean_started
                .is_some_and(|t| t.elapsed().as_secs() >= 8)
    }
    fn prepare_water(&mut self, d: &Device, q: &Queue) -> bool {
        if self.ocean_task.as_ref().is_some_and(|t| t.is_finished()) {
            if let Some(task) = self.ocean_task.take() {
                self.sea = task.join().ok();
                self.ocean_failed = self.sea.is_none();
            }
        }
        if self.volumes.is_empty() || self.interactive == Some(false) || self.ocean_failed {
            return false;
        }
        if self.sea.is_none() && self.ocean_task.is_none() {
            let samples = self.samples;
            if self.interactive.is_none() {
                self.sea = Some(crate::ocean::Sea::new(d, q, COLOR, DEPTH, samples));
            } else {
                self.ocean_started = Some(std::time::Instant::now());
                let (device, queue) = (d.clone(), q.clone());
                let task = std::thread::Builder::new()
                    .name("purna-ocean".into())
                    .spawn(move || crate::ocean::Sea::new(&device, &queue, COLOR, DEPTH, samples));
                match task {
                    Ok(job) => self.ocean_task = Some(job),
                    Err(_) => self.ocean_failed = true,
                }
            }
        }
        self.sea.is_some()
    }

    /// Create pipelines for an sRGB output sampled by egui.
    pub fn new(d: &Device) -> Self {
        Self::quality(d, false)
    }
    /// Build pipelines for one or four samples per pixel.
    pub fn quality(d: &Device, x4: bool) -> Self {
        let mut cache = Cache::default();
        let module = cache.shader(d, include_str!("scene.wgsl"));
        let pipeline = cache.pipeline("viewport", || {
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("scene"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vertex>() as u64,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &LAYOUT,
                    }],
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format: COLOR,
                        blend: Some(BlendState::ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: true,
                    depth_compare: CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                primitive: Default::default(),
                multisample: MultisampleState {
                    count: if x4 { 4 } else { 1 },
                    ..Default::default()
                },
                multiview: None,
                cache: None,
            })
        });
        let depth_array = cache.target(
            d,
            "sun",
            Extent3d {
                width: 2048,
                height: 2048,
                depth_or_array_layers: 4,
            },
            DEPTH,
        );
        let shadow = std::array::from_fn(|i| {
            depth_array.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let all = depth_array.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let shadow_pipeline = cache.pipeline("sun", || {
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("directional shadow"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("shadow_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vertex>() as u64,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &LAYOUT,
                    }],
                },
                fragment: None,
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: true,
                    depth_compare: CompareFunction::Less,
                    stencil: Default::default(),
                    bias: DepthBiasState {
                        constant: 2,
                        slope_scale: 2.,
                        clamp: 0.,
                    },
                }),
                primitive: Default::default(),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::LessEqual),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let uniform = cache.buffer(d, "camera", 912 + 32 + 32 * 80, BufferUsages::UNIFORM);
        let light_matrix = ["near", "mid", "far", "horizon"]
            .map(|key| cache.buffer(d, key, 64, BufferUsages::UNIFORM));
        let light_group = std::array::from_fn(|i| {
            d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &shadow_pipeline.get_bind_group_layout(0),
                entries: &[BindGroupEntry {
                    binding: 3,
                    resource: light_matrix[i].as_entire_binding(),
                }],
            })
        });
        let atlas = d.create_texture(&TextureDescriptor {
            label: Some("PBR"),
            size: Extent3d {
                width: 128,
                height: 128,
                depth_or_array_layers: purna_core::MATERIALS.len() as u32 * 2,
            },
            mip_level_count: materials::LEVELS,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let atlas_view = atlas.create_view(&Default::default());
        let repeat = d.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&all),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&sampler),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::TextureView(&atlas_view),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: BindingResource::Sampler(&repeat),
                },
            ],
        });
        let textures = textures::Textures::new(d, pipeline.get_bind_group_layout(2));
        let size = [1, 1];
        let (color, depth) = views(d, &mut cache, size);
        let mut renderer = Self {
            skin: None,
            culler: cull::Culler::new(d, &mut cache),
            msaa: None,
            msaa_depth: None,
            cache,
            size,
            color,
            depth,
            pipeline,
            shadow,
            shadow_pipeline,
            light_group,
            light_matrix,
            uniform,
            pending_atlas: Some(atlas),
            group,
            vertices: vec![],
            timer: d
                .features()
                .contains(Features::TIMESTAMP_QUERY)
                .then(|| Timer::new(d)),
            gpu_ms: None,
            passes: None,
            submitted: [0; 2],
            shadows: true,
            streaming: true,
            bloom: false,
            grade: false,
            post: None,
            particles: None,
            sprites: vec![],
            world: World::default(),
            cpu_ms: [0.; 4],
            display: Vec::new(),
            shadow_key: None,
            clusters: Default::default(),
            #[cfg(test)]
            reused_static_geometry: false,
            cluster_triangles: [0; 2],
            packed: Default::default(),
            textures,
            sea: None,
            interactive: None,
            ocean_task: None,
            ocean_failed: false,
            ocean_started: None,
            volumes: Vec::new(),
            preview_time: std::time::Instant::now(),
            preview_offset: 0,
            samples: if x4 { 4 } else { 1 },
            prepared: None,
            instance_scratch: Vec::new(),
        };
        if x4 {
            renderer.multisample(d);
        }
        renderer
    }
    fn multisample(&mut self, d: &Device) {
        let texture = |format, extra| {
            d.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d {
                    width: self.size[0],
                    height: self.size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 4,
                dimension: TextureDimension::D2,
                format,
                // The depth buffer is also read by DepthOfFieldEffect.
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | extra,
                view_formats: &[],
            })
        };
        let color = texture(COLOR, TextureUsages::empty());
        // Water copies the depth buffer to refract what is behind it.
        let depth = texture(DEPTH, TextureUsages::COPY_SRC);
        self.msaa = Some(color.create_view(&Default::default()));
        self.depth = depth.create_view(&Default::default());
        self.msaa_depth = Some(depth);
    }
    /// Whether the last prepared scene has indirect opaque batches.
    /// Triangles of the last prepared scene pass, before GPU occlusion culling.
    pub fn triangles(&self) -> u64 {
        self.prepared.as_ref().map_or(0, |p| {
            p.batches[1..p.scene_end]
                .iter()
                .map(|(i, n)| i.len() as u64 / 3 * n.len() as u64)
                .sum()
        })
    }
    pub fn uses_indirect(&self) -> bool {
        self.prepared.as_ref().is_some_and(|p| p.indirect.is_some())
    }
    /// Whether four-sample resolve is active.
    pub fn x4(&self) -> bool {
        self.msaa.is_some()
    }
    /// The texture behind [`Self::view`], for readback in tests and captures.
    #[cfg(test)]
    pub(super) fn color_texture(&mut self, d: &Device) -> Texture {
        let [width, height] = self.size;
        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        self.cache.target(d, "color", size, COLOR)
    }
    /// Current color attachment for external compositing.
    pub fn view(&self) -> &TextureView {
        &self.color
    }
    /// Return true when the consumer must refresh its texture binding.
    pub fn resize(&mut self, d: &Device, size: [u32; 2]) -> bool {
        let size = size.map(|v| v.clamp(1, d.limits().max_texture_dimension_2d));
        if self.size == size {
            return false;
        }
        self.size = size;
        self.post = None;
        (self.color, self.depth) = views(d, &mut self.cache, size);
        if self.x4() {
            self.multisample(d);
        }
        true
    }
    /// Query the retained Workspace triangles, refreshing stale leaves if needed.
    pub fn pick(&mut self, m: &DataModel, eye: Vec3, dir: Vec3) -> Option<(InstanceId, f32)> {
        self.world.sync(m);
        self.world.pick(eye, dir, None)
    }
    /// Query an effect center against the last submitted scene, without resynchronizing it.
    pub fn occludes(&self, eye: Vec3, point: Vec3) -> bool {
        self.world.occludes(eye, point)
    }
    /// Override only submitted object matrices, not model state or picking.
    pub fn presentation(
        &mut self,
        model: &DataModel,
        poses: impl Iterator<Item = (InstanceId, [f32; 3], [f32; 4])>,
    ) {
        if !self.display.is_empty() {
            self.prepared = None;
            let mut batch = spatial::Refit::default();
            for (slot, shown) in self.display.drain(..).enumerate() {
                if shown.is_some() && slot < self.world.ids.len() {
                    let b = self.world.slot_bounds(slot);
                    batch.set(&mut self.world.tree, slot, b);
                }
            }
            batch.finish(&mut self.world.tree);
        }
        let mut poses = poses.peekable();
        if poses.peek().is_none() {
            return;
        }
        self.world.sync(model);
        self.prepared = None;
        self.display.resize(self.world.ids.len(), None);
        let mut batch = spatial::Refit::default();
        for (id, pos, rot) in poses {
            let Some(&slot) = self.world.slots.get(&id) else {
                continue;
            };
            let m = self.world.transforms[slot];
            let scale = Vec3::new(m.x_axis.length(), m.y_axis.length(), m.z_axis.length());
            let q = Quat::from_array(rot);
            let offset = super::visual_mesh(model, id).map_or(Vec3::ZERO, |child| {
                Vec3::from(purna_core::gui::vector(model, child, "Offset"))
            });
            let transform =
                Mat4::from_scale_rotation_translation(scale, q, Vec3::from(pos) + q * offset);
            let normal = Mat4::from_scale_rotation_translation(scale.recip(), q, Vec3::ZERO);
            self.display[slot] = Some((transform, normal));
            // The broad phase must hold both the committed and the drawn pose.
            let (a, ah) = self.world.slot_bounds(slot);
            let (b, bh) = self.world.bounds_under(slot, transform);
            let (lo, hi) = ((a - ah).min(b - bh), (a + ah).max(b + bh));
            batch.set(
                &mut self.world.tree,
                slot,
                ((lo + hi) * 0.5, (hi - lo) * 0.5),
            );
        }
        batch.finish(&mut self.world.tree);
    }
    /// Drive a single editor-preview geometry, including its shadow passes.
    pub fn animate(
        &mut self,
        d: &Device,
        q: &Queue,
        active: Option<(&Geometry, &purna_render::animation::Animation, f32)>,
    ) -> purna_gfx::Result<()> {
        if let Some((geometry, clip, t)) = active {
            if self
                .skin
                .as_ref()
                .is_none_or(|s| !std::sync::Arc::ptr_eq(&s.geometry, geometry))
            {
                self.skin = Some(skin::Skin::new(d, geometry.clone(), clip)?);
                self.prepared = None;
            }
            if let Some(s) = &self.skin {
                s.sample(q, clip, t)?;
            }
        } else if self.skin.take().is_some() {
            self.prepared = None;
        }
        Ok(())
    }
    /// Decode model textures off the draw thread in interactive applications.
    pub fn stream_textures(&mut self) {
        self.textures.stream();
    }

    /// Resolve relative texture references against this project.
    pub fn set_project_dir(&mut self, root: &std::path::Path) {
        if self.textures.set_root(root) {
            self.prepared = None;
            self.packed.clear();
            self.clusters.clear();
        }
    }
    pub fn draw(
        &mut self,
        d: &Device,
        q: &Queue,
        model: &DataModel,
        camera: Camera,
        grid: bool,
        measure: bool,
    ) -> purna_gfx::Result<()> {
        self.textures.poll(d, q);
        if let Some(texture) = &self.pending_atlas {
            materials::upload(q, texture)?;
            self.pending_atlas = None;
        }
        let vp = camera.matrix(self.size[0] as f32 / self.size[1] as f32);
        use std::time::Instant;
        self.cpu_ms = [0.; 4];
        let lighting_node = model.service(C::Lighting);
        let shadow_quality = match model.property(lighting_node, "ShadowQuality") {
            Some(Value::Enum(n)) => *n,
            _ => 2,
        };
        let lighting_on = |key| model.property(lighting_node, key) == Some(&Value::Bool(true));
        let shadows = self.shadows && shadow_quality != 0;
        let key = (
            model.revision(),
            vp,
            grid,
            shadows,
            self.streaming,
            model.water.flow_revision,
        );
        let reuse = self.prepared.as_ref().is_some_and(|p| p.key == key);
        if !reuse {
            let start = Instant::now();
            self.world.sync(model);
            let posed = self.skin.as_ref().map(|s| (s.geometry.clone(), s.half));
            let changed = match (&posed, &self.world.posed) {
                (Some(a), Some(b)) => !std::sync::Arc::ptr_eq(&a.0, &b.0) || a.1 != b.1,
                (None, None) => false,
                _ => true,
            };
            if changed {
                self.world.pose(posed);
            }
            self.cpu_ms[0] = start.elapsed().as_secs_f64() * 1000.;
            let world = &self.world;
            let mut cascades = [Mat4::IDENTITY; 4];
            let mut params = vp.to_cols_array().to_vec();
            params.extend(vp.inverse().to_cols_array());
            params.extend(camera.eye.extend(u8::from(grid) as f32).to_array());
            params.extend(world.light);
            let sun = glam::Vec4::from(world.light).truncate().normalize();
            let basis = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, -sun, Vec3::Y);
            for (i, radius) in [22., 55., 125., 260.].into_iter().enumerate() {
                // Snap the focus to steps of 1/16 radius (a whole number of texels) and widen
                // the box by the same amount, so small camera motion reuses the shadow map.
                let extent: f32 = radius * 1.0625;
                let texel = 2. * extent / 2048.;
                let step = (radius / 16. / texel).floor().max(1.) * texel;
                let focus = basis.inverse().transform_point3(
                    (basis.transform_point3(camera.eye + camera.forward() * radius * 0.35) / step)
                        .round()
                        * step,
                );
                let mat =
                    glam::camera::rh::proj::directx::orthographic(
                        -extent, extent, -extent, extent, 0.1, 800.,
                    ) * glam::camera::rh::view::look_to_mat4(focus + sun * 400., -sun, Vec3::Y);
                cascades[i] = mat;
                let cols = mat.to_cols_array();
                q.write_buffer(&self.light_matrix[i], 0, bytemuck::cast_slice(&cols));
                params.extend(cols);
            }
            for light in &world.local {
                params.extend(light);
            }
            params.resize(200, 0.);
            let lighting = model.service(C::Lighting);
            params.extend(match model.property(lighting, "Ambient") {
                Some(Color3(rgb)) => *rgb,
                _ => [0.27; 3],
            });
            params.push(match model.property(lighting, "ShadowSoftness") {
                Some(Number(x)) => x.clamp(0., 2.) as f32,
                _ => 0.6,
            });
            params.extend(world.fog);
            // The last two cloud lanes carry the scene tone curve and exposure multiplier.
            let mut sky = world.sky;
            // The fourth cloud colour component selects the preview and carries its time.
            self.preview_offset = ((params.len() + 11) * std::mem::size_of::<f32>()) as u64;
            self.volumes.clear();
            self.volumes.extend(
                world
                    .materials
                    .iter()
                    .enumerate()
                    .filter(|&(i, m)| {
                        *m == 100.
                            && !model.water.flows.contains_key(&world.ids[i])
                            && world.enabled[i]
                            && world.colors[i][3] > 0.
                    })
                    .map(|(i, _)| (world.ids[i], world.transforms[i])),
            );
            sky[14] = 0.;
            sky[15] = 1.;
            if let Some(&effect) = model.children(lighting).iter().find(|&&id| {
                model.class(id) == Some(C::ColorGradingEffect)
                    && purna_core::gui::flag(model, id, "Enabled", true)
            }) {
                sky[14] = purna_core::gui::choice(model, effect, "TonemapperPreset", 0) as f32;
                sky[15] = purna_core::gui::number(model, effect, "Exposure", 0.)
                    .clamp(-8., 8.)
                    .exp2();
            }
            params.extend(sky);
            // The reflection set includes geometry outside the camera frustum.
            let specular = match model.property(lighting, "EnvironmentSpecularScale") {
                Some(Number(v)) => v.clamp(0., 1.) as f32,
                _ => 1.,
            };
            let specular =
                if model.property(lighting, "ReflectionsEnabled") == Some(&Value::Bool(false)) {
                    0.
                } else {
                    specular
                };
            let mut candidates = Vec::new();
            if lighting_on("IndirectLighting")
                || (specular > 0. && world.reflection.iter().any(|r| r[0] > 0.))
            {
                for (i, &id) in world.ids.iter().enumerate() {
                    if !world.enabled[i]
                        || world.colors[i][3] < 0.99
                        || model.class(id) == Some(C::Terrain)
                    {
                        continue;
                    }
                    let transform = self
                        .display
                        .get(i)
                        .copied()
                        .flatten()
                        .map_or(world.transforms[i], |pose| pose.0);
                    // Rank by the closest point on the oriented bounds, including off-screen walls.
                    let local = transform.inverse().transform_point3(camera.eye);
                    let half = world.local_half(i);
                    let closest = transform.transform_point3(local.clamp(-half, half));
                    let dist = closest.distance_squared(camera.eye);
                    candidates.push((dist, i, transform));
                }
                if candidates.len() > 32 {
                    candidates
                        .select_nth_unstable_by(32, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                    candidates.truncate(32);
                }
            }
            let samples = match model.property(lighting, "ReflectionSamples") {
                Some(Number(n)) => n.round().clamp(1., 9.) as f32,
                _ => 1.,
            };
            let flags =
                u32::from(shadow_quality == 1) | (u32::from(lighting_on("IndirectLighting")) << 1);
            params.extend([candidates.len() as f32, specular, samples, flags as f32]);
            let indirect = |key, default| purna_core::gui::number(model, lighting, key, default);
            params.extend([
                indirect("IndirectSamples", 1.).round().clamp(1., 9.),
                indirect("IndirectRadius", 32.).clamp(1., 256.),
                indirect("IndirectIntensity", 1.).clamp(0., 4.),
                0.,
            ]);
            for (_, i, m) in candidates {
                let bounds =
                    m * Mat4::from_scale((world.local_half(i) * 2.).max(Vec3::splat(0.001)));
                params.extend(bounds.inverse().to_cols_array());
                let [r, g, b, _] = world.colors[i];
                let shape = match world.shapes[i] {
                    1 => 1.,
                    2 => 2.,
                    _ => 0.,
                };
                params.extend([
                    r,
                    g,
                    b,
                    shape + if world.materials[i] == 6. { 4. } else { 0. },
                ]);
            }
            q.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&params));
            self.vertices.clear();
            for p in [[-1., -1., 1.], [3., -1., 1.], [-1., 3., 1.]] {
                self.vertices.push(Vertex {
                    p,
                    ..Default::default()
                });
            }
            let start = Instant::now();
            let number = |id, key: &str, default: f32| match model.property(id, key) {
                Some(Number(n)) if n.is_finite() => *n as f32,
                _ => default,
            };
            let workspace = model.service(C::Workspace);
            let streaming = (self.streaming
                && model.property(workspace, "StreamingEnabled") == Some(&Value::Bool(true)))
            .then(|| number(workspace, "StreamingTargetRadius", 1024.).max(64.));
            let detail =
                model.property(lighting_node, "LevelOfDetail") != Some(&Value::Bool(false));
            let height = self.size[1];
            // Projected radius in pixels, or `None` outside the streamed region.
            let on_screen = |i: usize| {
                // LOD and streaming use world studs, not the unit primitive's mesh bounds.
                let transform = self
                    .display
                    .get(i)
                    .copied()
                    .flatten()
                    .map_or(world.transforms[i], |p| p.0);
                let local = world.local_half(i);
                let half = (transform.x_axis.truncate().length() * local.x)
                    .max(transform.y_axis.truncate().length() * local.y)
                    .max(transform.z_axis.truncate().length() * local.z);
                let distance = transform.w_axis.truncate().distance(camera.eye);
                if streaming.is_some_and(|radius| distance - half > radius) {
                    return None;
                }
                Some(lod::pixels(half, distance, camera.fov, height))
            };
            let mut order = if self.culler.is_some() {
                let mut candidates = world.tree.visible(vp);
                candidates.retain(|&i| {
                    let model = self
                        .display
                        .get(i)
                        .copied()
                        .flatten()
                        .map_or(world.transforms[i], |d| d.0);
                    world.enabled[i]
                        && world.colors[i][3] > 0.
                        && (world.colors[i][3] >= 1. || visible(vp * model, world.local_half(i)))
                });
                candidates
            } else {
                world.visible(vp, &self.display)
            };
            order.retain(|&i| on_screen(i).is_some_and(|size| !detail || size >= lod::INVISIBLE));
            // The wet front may be visible even when the source box is behind the camera.
            if !model.water.flows.is_empty() {
                order.retain(|&i| !model.water.flows.contains_key(&world.ids[i]));
                order.extend(world.ids.iter().enumerate().filter_map(|(i, id)| {
                    (model.water.flows.contains_key(id)
                        && world.enabled[i]
                        && world.colors[i][3] > 0.)
                        .then_some(i)
                }));
            }
            self.cpu_ms[1] = start.elapsed().as_secs_f64() * 1000.;
            // Once per slot: the sorts below ask for the key many times.
            let levels: Vec<u8> = (0..world.ids.len())
                .map(|i| {
                    if detail
                        && world.geometry[i].as_ref().is_some_and(|g| {
                            g.len() >= 1536
                                && !self
                                    .skin
                                    .as_ref()
                                    .is_some_and(|s| std::sync::Arc::ptr_eq(g, &s.geometry))
                        })
                        && model.class(world.ids[i]) == Some(C::MeshPart)
                        && !world.looks[i]
                            .asset
                            .as_ref()
                            .is_some_and(|a| a.rig.is_some())
                    {
                        return on_screen(i).map_or(0, |radius| {
                            lod::mesh_level(world.geometry[i].as_ref().unwrap().len() / 3, radius)
                        });
                    }
                    let round = matches!(world.shapes[i], 1 | 2);
                    if !detail
                        || !round
                        || world.geometry[i].is_some()
                        || !world.looks[i].is_plain()
                    {
                        return 0;
                    }
                    on_screen(i).map_or(0, |size| lod::level(world.shapes[i], size))
                })
                .collect();
            let enabled = purna_core::gui::flag(model, lighting_node, "ClusterCulling", true);
            let clustered = |i: usize| {
                enabled
                    && world.colors[i][3] >= 1.
                    && world.geometry[i].as_ref().is_some_and(|g| {
                        g.len() >= 1536
                            && !self
                                .skin
                                .as_ref()
                                .is_some_and(|s| std::sync::Arc::ptr_eq(g, &s.geometry))
                    })
                    && model.class(world.ids[i]) == Some(C::MeshPart)
                    && !world.looks[i]
                        .asset
                        .as_ref()
                        .is_some_and(|a| a.rig.is_some())
            };
            let batch_keys: Vec<_> = (0..world.ids.len())
                .map(|i| {
                    (
                        if model.water.flows.contains_key(&world.ids[i]) {
                            usize::MAX - 1 - i
                        } else if world.materials[i] == 100. {
                            usize::MAX
                        } else {
                            world.shapes[i]
                        },
                        levels[i],
                        world.looks[i].key(),
                        world.geometry[i]
                            .as_ref()
                            .map_or(0, |g| std::sync::Arc::as_ptr(g) as usize),
                        (clustered(i)
                            && !lod::inside_view(
                                vp * self
                                    .display
                                    .get(i)
                                    .copied()
                                    .flatten()
                                    .map_or(world.transforms[i], |p| p.0),
                                world.local_half(i),
                            ))
                        .then_some(i),
                    )
                })
                .collect();
            let batch_key = |i: usize| batch_keys[i];
            let distance = |i: usize| {
                world.transforms[i]
                    .w_axis
                    .truncate()
                    .distance_squared(camera.eye)
            };
            order.sort_unstable_by(|&a, &b| {
                match (world.colors[a][3] < 1., world.colors[b][3] < 1.) {
                    (true, true) => distance(b).total_cmp(&distance(a)),
                    (false, false) => batch_key(a).cmp(&batch_key(b)),
                    (x, y) => x.cmp(&y),
                }
            });
            let mut instances = std::mem::take(&mut self.instance_scratch);
            instances.clear();
            instances.push(Instance {
                model: Mat4::IDENTITY.to_cols_array(),
                normal: Mat4::IDENTITY.to_cols_array(),
                color: [-1.; 4],
                material: [0.; 4],
            });
            let mut batches = vec![(0..3u32, 0..1u32)];
            let mut transparent = None;
            let mut indices = vec![0u32, 1, 2];
            let mut skin_offset = None;
            let mut mesh_spans = std::collections::HashMap::new();
            // While draw order matches the previous static prefix, reference existing
            // GPU ranges directly. Materialize on the first changed or dynamic batch.
            let mut static_spans = Vec::new();
            let mut matching = self.prepared.as_ref().filter(|p| {
                p.key.0 == key.0 && self.skin.is_none() && model.water.flows.is_empty()
            });
            let (mut vertex_end, mut index_end) = (3usize, 3usize);
            let mut fixed = self.skin.is_none() && model.water.flows.is_empty();
            let mut remaps = std::collections::HashMap::new();
            let mut selected = Vec::new();
            let mut mask = Vec::new();
            self.cluster_triangles = [0; 2];
            let mut append = |list: Vec<usize>, scene: bool, clip: Mat4, pass: usize| {
                let begin = batches.len();
                let mut previous = None;

                for i in list {
                    let (m, normal) = self
                        .display
                        .get(i)
                        .copied()
                        .flatten()
                        .unwrap_or((world.transforms[i], world.normals[i]));
                    let current = batch_key(i);
                    if scene && transparent.is_none() && world.colors[i][3] < 1. {
                        transparent = Some(batches.len());
                        previous = None;
                    }
                    if previous != Some(current) {
                        let verts = mesh_spans
                            .entry((current, if current.4.is_some() { pass } else { 0 }))
                            .or_insert_with(|| {
                                let geometry = world.geometry[i].as_ref();
                                let look = &world.looks[i];
                                let key = (
                                    geometry.map_or(world.shapes[i], |g| {
                                        std::sync::Arc::as_ptr(g) as usize
                                    }),
                                    current.2,
                                    current.1,
                                );
                                fixed &= current.4.is_none() && world.materials[i] != 100.;
                                if let Some(old) = matching {
                                    if let Some(&span) = old
                                        .static_spans
                                        .get(static_spans.len())
                                        .filter(|span| fixed && span.key == key)
                                    {
                                        let start = index_end;
                                        vertex_end = span.vertices;
                                        index_end = span.indices;
                                        static_spans.push(span);
                                        return start as u32..index_end as u32;
                                    }
                                    self.vertices
                                        .extend_from_slice(&old.mesh_vertices[3..vertex_end]);
                                    indices.extend_from_slice(&old.index_data[3..index_end]);
                                    matching = None;
                                }
                                let cached = self.packed.get(&key).map(|e| e.1.clone());
                                let custom;
                                let packed: &Packed = if let Some(flow) =
                                    model.water.flows.get(&world.ids[i])
                                {
                                    custom = std::sync::Arc::new(flow_mesh(
                                        flow,
                                        world.transforms[i].inverse(),
                                        model,
                                        world.ids[i],
                                    ));
                                    &custom
                                } else if world.materials[i] == 100. {
                                    &PREVIEW_WATER
                                } else if let Some(found) = cached {
                                    custom = found;
                                    &custom
                                } else if look.is_plain() {
                                    match geometry {
                                        Some(g) => {
                                            let mesh = mesh::flat(g.to_vec());
                                            custom = std::sync::Arc::new(
                                                Packed::from_mesh(&mesh).coarse(current.1),
                                            );
                                            self.packed
                                                .insert(key, (Some(g.clone()), custom.clone()));
                                            &custom
                                        }
                                        None if current.1 == 0 => &PACKED[world.shapes[i]],
                                        None => {
                                            &PACKED_COARSE[world.shapes[i] - 1]
                                                [usize::from(current.1) - 1]
                                        }
                                    }
                                } else {
                                    let mut layers = Vec::new();
                                    if let Some(asset) = look.asset.as_deref() {
                                        for section in &asset.sections {
                                            layers.push(self.textures.section(
                                                d,
                                                q,
                                                &asset.textures,
                                                section,
                                            ));
                                        }
                                    }
                                    let maps: Vec<_> = look
                                        .maps
                                        .iter()
                                        .map(|map| {
                                            let image = map
                                                .image
                                                .clone()
                                                .or_else(|| self.textures.file(&map.file));
                                            let layer = image.map_or(0, |bytes| {
                                                self.textures.layer(d, q, &bytes)
                                            });
                                            (map, layer)
                                        })
                                        .collect();
                                    let flat;
                                    let mesh = match geometry {
                                        Some(g) => {
                                            flat = mesh::flat(g.to_vec());
                                            &flat
                                        }
                                        None => &mesh::PRIMITIVES[world.shapes[i]],
                                    };
                                    custom = std::sync::Arc::new(
                                        Packed::styled(mesh, look.asset.as_deref(), &layers, &maps)
                                            .coarse(current.1),
                                    );
                                    self.packed.insert(key, (geometry.cloned(), custom.clone()));
                                    &custom
                                };
                                let start = indices.len() as u32;
                                let base = self.vertices.len() as u32;
                                if let (Some(g), Some(s)) = (geometry, &self.skin) {
                                    if std::sync::Arc::ptr_eq(g, &s.geometry) {
                                        // Unindexed, in the compute shader's corner order.
                                        skin_offset = Some(
                                            u64::from(base) * std::mem::size_of::<Vertex>() as u64,
                                        );
                                        let corners: Vec<Vertex> = packed
                                            .indices
                                            .iter()
                                            .map(|&index| packed.vertices[index as usize])
                                            .collect();
                                        s.prime(q, bytemuck::cast_slice(&corners));
                                        indices.extend(base..base + corners.len() as u32);
                                        self.vertices.extend(corners);
                                        return start..indices.len() as u32;
                                    }
                                }
                                if current.4.is_some() && packed.indices.len() >= 1536 {
                                    let count = packed.indices.len() / 3;
                                    let tree = self.clusters.entry(key).or_insert_with(|| {
                                        Cluster::build(packed, (0..count).collect())
                                    });
                                    selected.clear();
                                    tree.gather(clip * m, &mut selected);
                                    if scene {
                                        self.cluster_triangles[0] += selected.len();
                                        self.cluster_triangles[1] += count;
                                    }
                                    // Restore source order for coplanar faces. Upload each used vertex
                                    // only once across the camera and all four shadow cascades.
                                    if selected.len() == count {
                                        selected.clear();
                                        selected.extend(0..count);
                                    } else if selected.len() > count / 8 {
                                        // Dense views: a linear scan avoids sorting many thousands
                                        // of triangle IDs per shadow cascade and camera move.
                                        mask.clear();
                                        mask.resize(count, false);
                                        for &tri in &selected {
                                            mask[tri] = true;
                                        }
                                        selected.clear();
                                        selected.extend(
                                            mask.iter()
                                                .enumerate()
                                                .filter_map(|(i, &keep)| keep.then_some(i)),
                                        );
                                    } else {
                                        selected.sort_unstable();
                                    }
                                    let remap = remaps
                                        .entry(key)
                                        .or_insert_with(|| vec![u32::MAX; packed.vertices.len()]);
                                    for &tri in &selected {
                                        for &idx in &packed.indices[tri * 3..tri * 3 + 3] {
                                            let slot = &mut remap[idx as usize];
                                            if *slot == u32::MAX {
                                                *slot = self.vertices.len() as u32;
                                                self.vertices.push(packed.vertices[idx as usize]);
                                            }
                                            indices.push(*slot);
                                        }
                                    }
                                    return start..indices.len() as u32;
                                }
                                self.vertices.extend_from_slice(&packed.vertices);
                                indices.extend(packed.indices.iter().map(|index| base + index));
                                if fixed {
                                    static_spans.push(StaticSpan {
                                        key,
                                        vertices: self.vertices.len(),
                                        indices: indices.len(),
                                    });
                                }
                                start..indices.len() as u32
                            });
                        let at = instances.len() as u32;
                        batches.push((verts.clone(), at..at));
                        previous = Some(current);
                    }
                    instances.push(Instance {
                        model: m.to_cols_array(),
                        // Normals use w=0, leaving the fourth column for surface settings.
                        normal: {
                            let mut cols = normal.to_cols_array();
                            cols[12..14].copy_from_slice(&world.reflection[i]);
                            if world.materials[i] == 100. {
                                let prop =
                                    |name| purna_core::gui::number(model, world.ids[i], name, 1.);
                                cols[3] = prop("WaveDirection").to_radians();
                                cols[12] = prop("WaveHeight").clamp(0., 4.);
                                cols[13] = prop("WaveSpeed").clamp(0., 5.);
                                cols[14] = prop("FoamAmount").clamp(0., 6.);
                                cols[15] = f32::from(u8::from(
                                    self.volumes
                                        .iter()
                                        .take(4)
                                        .any(|(id, _)| *id == world.ids[i]),
                                ));
                            }
                            cols
                        },
                        color: world.colors[i],
                        material: {
                            let h = world.local_half(i);
                            [world.materials[i], h.x, h.y, h.z]
                        },
                    });
                    if let Some((_, r)) = batches.last_mut() {
                        r.end += 1;
                    }
                }
                begin..batches.len()
            };
            let scene_end = append(order, true, vp, 0).end;
            self.cpu_ms[1] = start.elapsed().as_secs_f64() * 1000.;
            let start = Instant::now();
            // Interpolated and skinned poses change without a new model revision.
            let shadow_key = shadows::State {
                revision: model.revision(),
                cascades,
                enabled: shadows,
                streaming: self.streaming,
                levels,
            };
            let posed = !self.display.is_empty() || self.skin.is_some();
            let shadows_dirty = shadow_key.dirty(self.shadow_key.as_ref(), posed);
            let mut lists = shadows::visibility(
                world.enabled.len(),
                shadows_dirty.map(|dirty| shadows && dirty),
                |i| {
                    let matrix = cascades[i];
                    // The hierarchy's world boxes are tight enough for casters.
                    let mut list = world.tree.visible(matrix);
                    list.retain(|&i| {
                        world.enabled[i]
                            && world.colors[i][3] > 0.
                            && world.casts[i]
                            && on_screen(i).is_some()
                    });
                    list.sort_unstable_by_key(|&i| batch_key(i));
                    list
                },
            );
            let shadow_ranges = std::array::from_fn(|i| {
                lists[i]
                    .take()
                    .map_or(0..0, |list| append(list, false, cascades[i], i + 1))
            });
            self.cpu_ms[2] = start.elapsed().as_secs_f64() * 1000.;
            let same_mesh = matching.is_some();
            #[cfg(test)]
            {
                self.reused_static_geometry = same_mesh && !static_spans.is_empty();
            }
            if same_mesh {
                let old = self.prepared.as_mut().expect("matched prepared frame");
                std::mem::swap(&mut old.mesh_vertices, &mut self.vertices);
                std::mem::swap(&mut old.index_data, &mut indices);
                self.vertices.truncate(vertex_end);
                indices.truncate(index_end);
            }
            let data = bytemuck::cast_slice(&self.vertices);
            let inst = bytemuck::cast_slice(&instances);
            if data.len().max(inst.len()) as u64 > d.limits().max_buffer_size {
                return Err("Scene exceeds GPU buffer limit".into());
            }
            let buffer =
                self.cache
                    .buffer(d, "static mesh", data.len() as u64, BufferUsages::VERTEX);
            if inst.len().next_power_of_two() > d.limits().max_storage_buffer_binding_size as usize
                || indices.len() * 4 > d.limits().max_buffer_size as usize
            {
                return Err("Scene exceeds device binding limits".into());
            }
            let index_buffer = self.cache.buffer(
                d,
                "mesh indices",
                (indices.len() * 4) as u64,
                BufferUsages::INDEX,
            );
            let instance_buffer =
                self.cache
                    .buffer(d, "instances", inst.len() as u64, BufferUsages::STORAGE);
            let old = self.prepared.as_ref();
            if !same_mesh && old.is_none_or(|p| p.index_data != indices) {
                q.write_buffer(&index_buffer, 0, bytemuck::cast_slice(&indices));
            }
            let object_groups = if let Some(p) = old.filter(|p| p.bytes.len() == inst.len()) {
                p.object_groups.clone()
            } else {
                [&self.pipeline, &self.shadow_pipeline].map(|pipeline| {
                    d.create_bind_group(&BindGroupDescriptor {
                        label: Some("Instance storage"),
                        layout: &pipeline.get_bind_group_layout(1),
                        entries: &[BindGroupEntry {
                            binding: 0,
                            resource: instance_buffer.as_entire_binding(),
                        }],
                    })
                })
            };
            if !same_mesh
                && old.is_none_or(|p| bytemuck::cast_slice::<Vertex, u8>(&p.mesh_vertices) != data)
            {
                q.write_buffer(&buffer, 0, data);
            }
            if let Some(p) = old.filter(|p| p.bytes.len() == inst.len()) {
                let stride = std::mem::size_of::<Instance>();
                let mut start = None;
                for (i, (a, b)) in p
                    .bytes
                    .chunks_exact(stride)
                    .zip(inst.chunks_exact(stride))
                    .enumerate()
                {
                    if a != b {
                        start.get_or_insert(i * stride);
                    } else if let Some(offset) = start.take() {
                        q.write_buffer(&instance_buffer, offset as u64, &inst[offset..i * stride]);
                    }
                }
                if let Some(offset) = start {
                    q.write_buffer(&instance_buffer, offset as u64, &inst[offset..]);
                }
            } else {
                q.write_buffer(&instance_buffer, 0, inst);
            }
            let indirect = self.culler.as_ref().and_then(|c| {
                c.prepare(
                    (d, q),
                    &mut self.cache,
                    &self.pipeline,
                    (&self.uniform, &instance_buffer),
                    &batches[1..transparent.unwrap_or(scene_end)],
                )
            });
            // A map drawn from a transient pose must not be reused once the pose is gone.
            self.shadow_key = (!posed).then_some(shadow_key);
            // Retain active versions plus a bounded allowance for alternate mesh
            // detail levels. Crossing a distance threshold should not rebuild
            // the same high-poly asset on every return trip.
            // The original geometry stays in the project, including for collision.
            let resident: std::collections::HashSet<_> = mesh_spans
                .keys()
                .map(|&((shape, level, look, geometry, _), _)| {
                    (if geometry == 0 { shape } else { geometry }, look, level)
                })
                .collect();
            self.clusters.retain(|key, _| resident.contains(key));
            let active: std::collections::HashSet<_> =
                resident.iter().map(|&(ptr, look, _)| (ptr, look)).collect();
            let mut spare = 64_usize << 20;
            self.packed.retain(|key, (g, mesh)| {
                if (streaming.is_none() && g.is_none()) || resident.contains(key) {
                    return true;
                }
                if g.is_none() || !active.contains(&(key.0, key.1)) {
                    return false;
                }
                let bytes = mesh.vertices.capacity() * std::mem::size_of::<Vertex>()
                    + mesh.indices.capacity() * std::mem::size_of::<u32>();
                if bytes > spare {
                    return false;
                }
                spare -= bytes;
                true
            });
            let previous = self
                .prepared
                .take()
                .map(|p| p.mesh_vertices)
                .unwrap_or_default();
            let mesh_vertices = std::mem::replace(&mut self.vertices, previous);
            self.prepared = Some(Prepared {
                static_spans,
                skin_offset,
                indirect,
                key,
                vertices: buffer,
                indices: index_buffer,
                index_data: indices,
                object_groups,
                // presentation() invalidates the cache before the next interpolated frame.
                bytes: if self.display.is_empty() {
                    inst.to_vec()
                } else {
                    Vec::new()
                },
                shadow_ranges,
                scene_end,
                shadows_dirty,
                mesh_vertices,
                batches,
                transparent,
            });
            self.instance_scratch = instances;
        }
        // After `world.sync`, so the sun matches this frame's ClockTime.
        let sun = glam::Vec4::from(self.world.light).truncate().normalize();
        let (effects, active) = effects::post_effects(model, vp, camera.eye, sun);
        let seconds = if model.water.seconds > 0. {
            model.water.seconds
        } else {
            self.preview_time.elapsed().as_secs_f64()
        };
        let water_view = post::immersion(
            model,
            &self.volumes,
            camera.eye,
            vp,
            self.world.light,
            seconds,
        );
        let mode = (u32::from(water_view.is_some()) << 4)
            | u32::from(self.bloom)
            | (u32::from(self.grade) << 1)
            | (u32::from(active) << 2)
            | (u32::from(lighting_on("AmbientOcclusion")) << 3);
        if mode != 0 && self.post.is_none() {
            self.post = Some(post::Post::new(
                d,
                &mut self.cache,
                self.size,
                COLOR,
                &self.depth,
                self.msaa.is_some(),
            ));
        }
        if let Some(p) = &self.post {
            p.set(q, &effects, water_view.as_ref());
        }
        if !self.sprites.is_empty() && self.particles.is_none() {
            let samples = if self.msaa.is_some() { 4 } else { 1 };
            self.particles = Some(sprites::Sprites::new(d, COLOR, DEPTH, samples));
        }
        if let Some(p) = &mut self.particles {
            p.prepare(q, &self.sprites, vp, camera.eye);
        }
        let water = self.prepare_water(d, q);
        let prepared = self.prepared.as_ref().ok_or("Missing scene buffers")?;
        let (buffer, batches, transparent) =
            (&prepared.vertices, &prepared.batches, prepared.transparent);
        self.submitted = [0; 2];
        let mut enc = d.create_command_encoder(&Default::default());
        if !reuse {
            if let (Some(c), Some(cmd)) = (&self.culler, &prepared.indirect) {
                c.encode(&mut enc, cmd);
            }
        }
        let mut redraw = prepared.shadows_dirty.map(|dirty| dirty && !reuse);
        if let (Some(s), Some(offset)) = (&self.skin, prepared.skin_offset) {
            s.encode(&mut enc, buffer, offset);
            redraw = [true; 4];
        }
        if let Some(ms) = self.timer.as_mut().and_then(|t| t.poll(q)) {
            self.passes = Some(ms);
            self.gpu_ms = Some(ms.iter().sum());
        }
        let mut timer = self
            .timer
            .as_mut()
            .filter(|t| measure && t.pending.is_none());
        let start = Instant::now();
        // Keep one empty timing pass when every cascade is cached.
        let first = redraw.iter().position(|&v| v).unwrap_or(0);
        let last = redraw.iter().rposition(|&v| v).unwrap_or(0);
        for (layer, &dirty) in redraw.iter().enumerate() {
            if !dirty && layer != first {
                continue;
            }
            let reuse_shadows = !dirty;
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("sun depth"),
                timestamp_writes: timer
                    .as_ref()
                    .filter(|_| layer == first || layer == last)
                    .map(|t| RenderPassTimestampWrites {
                        query_set: &t.set,
                        beginning_of_pass_write_index: (layer == first).then_some(0),
                        end_of_pass_write_index: (layer == last).then_some(1),
                    }),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.shadow[layer],
                    depth_ops: Some(Operations {
                        load: if reuse_shadows {
                            LoadOp::Load
                        } else {
                            LoadOp::Clear(1.)
                        },
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.light_group[layer], &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.set_bind_group(1, &prepared.object_groups[1], &[]);
            pass.set_index_buffer(prepared.indices.slice(..), IndexFormat::Uint32);
            for (v, i) in &batches[if reuse_shadows {
                0..0
            } else {
                prepared.shadow_ranges[layer].clone()
            }] {
                pass.draw_indexed(v.clone(), 0, i.clone());
                self.submitted[0] += 1;
                self.submitted[1] += (v.len() / 3) as u64 * i.len() as u64;
            }
        }
        if !self.volumes.is_empty() || !model.water.flows.is_empty() {
            let seconds = if model.water.seconds > 0. {
                model.water.seconds
            } else {
                self.preview_time.elapsed().as_secs_f64()
            };
            let phase = (seconds % 3600.) as f32 + 1.;
            let phase = if water { -phase } else { phase };
            q.write_buffer(
                &self.uniform,
                self.preview_offset,
                bytemuck::bytes_of(&phase),
            );
        }
        if water {
            if let Some(sea) = self.sea.as_mut() {
                sea.update(
                    q,
                    &mut enc,
                    vp,
                    camera.eye.to_array(),
                    (model, self.world.light),
                    &self.volumes,
                );
            }
        }
        let post = self.post.as_ref().filter(|_| mode != 0);
        let output = post.map_or(&self.color, |p| &p.input);
        self.cpu_ms[2] += start.elapsed().as_secs_f64() * 1000.;
        let start = Instant::now();

        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: self.msaa.as_ref().unwrap_or(output),
                    resolve_target: self.msaa.as_ref().map(|_| output),
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: timer.as_ref().map(|t| RenderPassTimestampWrites {
                    query_set: &t.set,
                    beginning_of_pass_write_index: Some(2),
                    end_of_pass_write_index: Some(3),
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_bind_group(2, &self.textures.group, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.set_bind_group(1, &prepared.object_groups[0], &[]);
            pass.set_index_buffer(prepared.indices.slice(..), IndexFormat::Uint32);
            // Sky at far depth: opaque fragments can reject expensive cloud shading.
            let batches = &batches[..prepared.scene_end];
            let (solid, glass) = batches.split_at(transparent.unwrap_or(batches.len()));
            if let Some(cmd) = &prepared.indirect {
                pass.set_bind_group(1, &cmd.visible, &[]);
            }
            for (batch, (v, i)) in solid[1..].iter().enumerate() {
                if let Some(cmd) = &prepared.indirect {
                    pass.draw_indexed_indirect(&cmd.args, batch as u64 * 24);
                } else {
                    pass.draw_indexed(v.clone(), 0, i.clone());
                }
                self.submitted[0] += 1;
                self.submitted[1] += (v.len() / 3) as u64 * i.len() as u64;
            }
            pass.set_bind_group(1, &prepared.object_groups[0], &[]);
            for (v, i) in &solid[..1] {
                pass.draw_indexed(v.clone(), 0, i.clone());
                self.submitted[0] += 1;
                self.submitted[1] += (v.len() / 3) as u64 * i.len() as u64;
            }
            // After the sky, which would otherwise paint over them, and before glass so
            // that panes tint particles behind them.
            if let Some(p) = &self.particles {
                let drawn = p.draw(&mut pass);
                if drawn > 0 {
                    self.submitted[0] += 1;
                    self.submitted[1] += 2 * u64::from(drawn);
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, &self.group, &[]);
                    pass.set_bind_group(1, &prepared.object_groups[0], &[]);
                    pass.set_bind_group(2, &self.textures.group, &[]);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                }
            }
            // Waves refract the opaque scene, so end the pass and copy it first.
            if water {
                drop(pass);
                let size = Extent3d {
                    width: self.size[0],
                    height: self.size[1],
                    depth_or_array_layers: 1,
                };
                // With MSAA the resolved output is what gets sampled.
                let name = if post.is_some() {
                    "post input"
                } else {
                    "color"
                };
                let color = self.cache.target(d, name, size, COLOR);
                let depth = match &self.msaa_depth {
                    Some(depth) => depth.clone(),
                    None => self.cache.target(d, "depth", size, DEPTH),
                };
                if let Some(sea) = self.sea.as_mut() {
                    sea.capture(d, &mut enc, &color, &depth);
                }
                pass = enc.begin_render_pass(&RenderPassDescriptor {
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: self.msaa.as_ref().unwrap_or(output),
                        resolve_target: self.msaa.as_ref().map(|_| output),
                        ops: Operations {
                            load: LoadOp::Load,
                            store: StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: &self.depth,
                        depth_ops: Some(Operations {
                            load: LoadOp::Load,
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.group, &[]);
                pass.set_bind_group(1, &prepared.object_groups[0], &[]);
                pass.set_bind_group(2, &self.textures.group, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.set_index_buffer(prepared.indices.slice(..), IndexFormat::Uint32);
            }
            // Waves go before glass; drawing them replaces the bound pipeline.
            if water && self.sea.as_ref().is_some_and(|sea| sea.draw(&mut pass)) {
                self.submitted[0] += 1;
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.group, &[]);
                pass.set_bind_group(1, &prepared.object_groups[0], &[]);
                pass.set_bind_group(2, &self.textures.group, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
            }
            for (v, i) in glass {
                pass.draw_indexed(v.clone(), 0, i.clone());
                self.submitted[0] += 1;
                self.submitted[1] += (v.len() / 3) as u64 * i.len() as u64;
            }
        }
        if let Some(p) = post {
            p.encode(&mut enc, &self.color, mode);
            self.submitted[0] += 1;
            self.submitted[1] += 1;
        }
        if let Some(t) = timer.as_mut() {
            enc.resolve_query_set(&t.set, 0..4, &t.resolve, 0);
            enc.copy_buffer_to_buffer(&t.resolve, 0, &t.read, 0, 32);
        }
        self.cpu_ms[3] = start.elapsed().as_secs_f64() * 1000.;
        q.submit([enc.finish()]);
        if let Some(t) = timer {
            t.map();
        }
        Ok(())
    }
}

#[test]
fn mesh_lod_reduces_dense_grids_without_changing_materials() {
    let mut corners = Vec::new();
    for y in 0..48 {
        for x in 0..48 {
            for (u, v) in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)] {
                corners.push(Vertex {
                    p: [(x + u) as f32, (y + v) as f32, 0.],
                    color: [10, 20, 30, 255],
                    extra: [2, 0, 0, 1],
                    ..Default::default()
                });
            }
        }
    }
    let count = corners.len();
    let reduced = Packed::build(corners.into_iter()).coarse(2);
    assert!(!reduced.indices.is_empty() && reduced.indices.len() < count / 4);
    assert!(reduced
        .vertices
        .iter()
        .all(|v| v.extra[0] == 2 && v.color[1] == 20));
    assert_eq!(reduced.indices.len() % 3, 0);
}
