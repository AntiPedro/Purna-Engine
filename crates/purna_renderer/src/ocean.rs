//! FFT ocean copied from AntiPedro/water `crate/src/sim.rs`, plus the surface pass.
use super::ocean_gpu::{self as gpu, B};
use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use purna_gfx::wgpu::*;

const N: u32 = 256;
const MIPS: u32 = 9;
const CASCADE_SIZES: [f64; 3] = [260.0, 47.0, 9.5];
const G: f64 = 9.81;
/// Most Water volumes drawn at once.
const MAX_VOLUMES: usize = 4;
/// Cells along each side of a surface grid.
const GRID: u32 = 192;

/* ---------- initial spectrum (JONSWAP), identical seeds to the original ---------- */

fn mulberry(mut seed: u32) -> impl FnMut() -> f64 {
    move || {
        seed = seed.wrapping_add(0x6d2b79f5);
        let mut t = (seed ^ (seed >> 15)).wrapping_mul(1 | seed);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

fn lgamma(x: f64) -> f64 {
    let c = [
        76.18009172947146,
        -86.50532032941677,
        24.01409824083091,
        -1.231739572450155,
        0.001208650973866179,
        -0.000005395239384953,
    ];
    let mut y = x;
    let mut tmp = x + 5.5;
    tmp -= (x + 0.5) * tmp.ln();
    let mut ser = 1.000000000190015;
    for k in c {
        y += 1.0;
        ser += k / y;
    }
    -tmp + (2.5066282746310005 * ser / x).ln()
}

fn spreading(theta: f64, s: f64) -> f64 {
    let q = (lgamma(s + 1.0) - lgamma(s + 0.5)).exp() / (2.0 * std::f64::consts::PI.sqrt());
    q * (theta / 2.0).cos().abs().powf(2.0 * s)
}

fn build_h0(cascade: usize, wind: f64, amplitude: f64, out: &mut [[f32; 4]]) {
    use std::f64::consts::PI;
    let n = N as i64;
    let l = CASCADE_SIZES[cascade];
    let b1 = 2.0 * PI * 6.0 / CASCADE_SIZES[1];
    let b2 = 2.0 * PI * 6.0 / CASCADE_SIZES[2];
    let (kmin, kmax) = [(0.0001, b1), (b1, b2), (b2, 9999.0)][cascade];
    let (wind_dir, swell) = (1.25f64, 0.35f64);
    let mut rand = mulberry(1337 + cascade as u32 * 977);
    let dk = 2.0 * PI / l;
    let fetch = 120000.0;
    let u = wind.max(0.5);
    let alpha = 0.076 * (u * u / (fetch * G)).powf(0.22);
    let wp = 22.0 * (G * G / (u * fetch)).powf(1.0 / 3.0);
    let mut h0 = vec![[0f32; 2]; (n * n) as usize];
    for y in 0..n {
        for x in 0..n {
            let u1 = rand().max(1e-9);
            let u2 = rand();
            let mag = (-2.0 * u1.ln()).sqrt();
            let gr = mag * (2.0 * PI * u2).cos();
            let gi = mag * (2.0 * PI * u2).sin();
            let nx = if x < n / 2 { x } else { x - n };
            let ny = if y < n / 2 { y } else { y - n };
            let (kx, kz) = (nx as f64 * dk, ny as f64 * dk);
            let k = kx.hypot(kz);
            if k < kmin || k >= kmax || nx == -n / 2 || ny == -n / 2 {
                continue;
            }
            let w = (G * k).sqrt();
            let sigma = if w <= wp { 0.07 } else { 0.09 };
            let r = (-((w - wp).powi(2)) / (2.0 * sigma * sigma * wp * wp)).exp();
            let s_j = alpha * G * G / w.powi(5) * (-1.25 * (wp / w).powi(4)).exp() * 3.3f64.powf(r);
            let mut theta = kz.atan2(kx) - wind_dir;
            theta = theta.sin().atan2(theta.cos());
            let ratio = w / wp;
            let s = (9.0 * ratio.powf(if ratio > 1.0 { -2.0 } else { 4.0 })).max(1.0)
                + 16.0 * (wp / w).tanh() * swell * swell;
            let d = spreading(theta, s) * 0.92 + 0.08 / (2.0 * PI);
            let short_fade = (-k * k * 0.0004).exp();
            let s2 = s_j * d * (G / (2.0 * w)) / k;
            let amp = 0.5 * s2.sqrt() * dk * amplitude * short_fade;
            h0[(y * n + x) as usize] = [(gr * amp) as f32, (gi * amp) as f32];
        }
    }
    for y in 0..n {
        for x in 0..n {
            let i = (y * n + x) as usize;
            let j = (((n - y) % n) * n + (n - x) % n) as usize;
            out[i] = [h0[i][0], h0[i][1], h0[j][0], -h0[j][1]];
        }
    }
}

/* ---------- FFT ocean ---------- */

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FftParams {
    time: f32,
    dt: f32,
    lambda: f32,
    foam: f32,
}

pub struct Ocean {
    params: Buffer,
    h0: Buffer,
    pub disp: [TextureView; 2],
    pub deriv: [TextureView; 2],
    bind: [BindGroup; 2],
    rows: ComputePipeline,
    cols: ComputePipeline,
    mip: ComputePipeline,
    mip_binds: [Vec<BindGroup>; 2],
    pub cur: usize,
}

impl Ocean {
    pub fn new(d: &Device) -> Self {
        let params = gpu::buffer(d, 16, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let cells = (N * N * 3) as u64;
        let h0 = gpu::buffer(
            d,
            cells * 16,
            BufferUsages::STORAGE | BufferUsages::COPY_DST,
        );
        let tmp = gpu::buffer(d, cells * 32, BufferUsages::STORAGE);
        let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING;
        let make = || gpu::texture(d, N, N, 3, MIPS, gpu::HDR, usage);
        let disp_t = [make(), make()];
        let deriv_t = [make(), make()];
        let level = |t: &Texture, m: u32| {
            t.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                base_mip_level: m,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let full = |t: &Texture| {
            t.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        let l = gpu::layout(
            d,
            ShaderStages::COMPUTE,
            &[
                B::Uniform,
                B::Read,
                B::Write,
                B::TexArray,
                B::StoreArray,
                B::StoreArray,
            ],
        );
        let bind = [0, 1].map(|i| {
            gpu::bind(
                d,
                &l,
                &[
                    params.as_entire_binding(),
                    h0.as_entire_binding(),
                    tmp.as_entire_binding(),
                    BindingResource::TextureView(&level(&disp_t[1 - i], 0)),
                    BindingResource::TextureView(&level(&disp_t[i], 0)),
                    BindingResource::TextureView(&level(&deriv_t[i], 0)),
                ],
            )
        });
        let pl = gpu::pipeline_layout(d, &[&l]);
        let m = gpu::shader(d, "fft", &[include_str!("ocean_fft.wgsl")]);
        let ml = gpu::layout(d, ShaderStages::COMPUTE, &[B::TexArray, B::StoreArray]);
        let mm = gpu::shader(d, "mip", &[include_str!("ocean_mip.wgsl")]);
        let mip = gpu::compute(d, &gpu::pipeline_layout(d, &[&ml]), &mm, "main");
        let mip_binds = [0, 1].map(|i| {
            let mut v = Vec::new();
            for m in 1..MIPS {
                for t in [&disp_t[i], &deriv_t[i]] {
                    v.push(gpu::bind(
                        d,
                        &ml,
                        &[
                            BindingResource::TextureView(&level(t, m - 1)),
                            BindingResource::TextureView(&level(t, m)),
                        ],
                    ));
                }
            }
            v
        });
        Self {
            rows: gpu::compute(d, &pl, &m, "rows"),
            cols: gpu::compute(d, &pl, &m, "cols"),
            disp: [full(&disp_t[0]), full(&disp_t[1])],
            deriv: [full(&deriv_t[0]), full(&deriv_t[1])],
            params,
            h0,
            bind,
            mip,
            mip_binds,
            cur: 0,
        }
    }

    fn upload_spectrum(&self, q: &Queue) {
        static SPECTRUM: std::sync::LazyLock<Vec<[f32; 4]>> = std::sync::LazyLock::new(|| {
            let (wind, amplitude) = (8., 1.);
            let n = (N * N) as usize;
            let mut data = vec![[0f32; 4]; n * 3];
            for (c, chunk) in data.chunks_mut(n).enumerate() {
                build_h0(c, wind, amplitude, chunk);
            }
            data
        });
        q.write_buffer(&self.h0, 0, bytemuck::cast_slice(SPECTRUM.as_slice()));
    }

    pub fn update(
        &mut self,
        q: &Queue,
        enc: &mut CommandEncoder,
        time: f32,
        dt: f32,
        lambda: f32,
        foam: f32,
    ) {
        self.cur ^= 1;
        q.write_buffer(
            &self.params,
            0,
            bytemuck::bytes_of(&FftParams {
                time,
                dt,
                lambda,
                foam,
            }),
        );
        let mut p = enc.begin_compute_pass(&Default::default());
        p.set_bind_group(0, &self.bind[self.cur], &[]);
        p.set_pipeline(&self.rows);
        p.dispatch_workgroups(N, 3, 1);
        p.set_pipeline(&self.cols);
        p.dispatch_workgroups(N, 3, 1);
        p.set_pipeline(&self.mip);
        for (i, b) in self.mip_binds[self.cur].iter().enumerate() {
            let size = N >> (i as u32 / 2 + 1);
            p.set_bind_group(0, b, &[]);
            p.dispatch_workgroups(size.div_ceil(8), size.div_ceil(8), 3);
        }
    }
}

/* ---------- surface ---------- */

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Surface {
    vp: [f32; 16],
    eye: [f32; 4],
    sun: [f32; 4],
    models: [[f32; 16]; MAX_VOLUMES],
    inv: [f32; 16],
    origin: [f32; 4],
    settings: [[f32; 4]; MAX_VOLUMES],
    swell: [purna_core::water::Swell; MAX_VOLUMES],
    flow: [[f32; 4]; MAX_VOLUMES],
    colors: [[f32; 4]; MAX_VOLUMES],
    optics: [[f32; 4]; MAX_VOLUMES],
    rings: [[f32; 4]; 32],
    travel: [[f32; 4]; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RippleParams {
    shift: [i32; 2],
    count: u32,
    pad: u32,
    origin: [f32; 4],
    drops: [[f32; 4]; 32],
    foam: [[f32; 4]; 32],
}
pub(super) struct Sea {
    ripple: ComputePipeline,
    waves: [BindGroup; 2],
    inputs: Buffer,
    origin: [f32; 2],
    previous: u64,
    clock: f32,
    ocean: Ocean,
    uniform: Buffer,
    bind: [BindGroup; 2],
    pipeline: RenderPipeline,
    started: std::time::Instant,
    last: f32,
    volumes: u32,
    color: TextureFormat,
    depth: TextureFormat,
    behind_layout: BindGroupLayout,
    behind: Option<Behind>,
}

/// Copies of the opaque scene, which the surface refracts.
struct Behind {
    color: Texture,
    depth: Texture,
    bind: BindGroup,
}

impl Sea {
    pub(super) fn new(
        d: &Device,
        q: &Queue,
        color: TextureFormat,
        depth: TextureFormat,
        samples: u32,
    ) -> Self {
        let ocean = Ocean::new(d);
        ocean.upload_spectrum(q);
        let uniform = gpu::buffer(
            d,
            std::mem::size_of::<Surface>() as u64,
            BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        );
        let layout = gpu::layout(
            d,
            ShaderStages::VERTEX_FRAGMENT,
            &[
                B::Uniform,
                B::TexArray,
                B::TexArray,
                B::Samp,
                B::Tex,
                B::Tex,
            ],
        );
        let sampler = d.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let foam = super::ocean_foam::foam_texture(d, q);
        let field = [0, 1].map(|_| {
            gpu::view(&gpu::texture(
                d,
                512,
                512,
                1,
                1,
                gpu::HDR,
                TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
            ))
        });
        let group = gpu::layout(d, ShaderStages::COMPUTE, &[B::Uniform, B::Tex, B::Store]);
        let inputs = gpu::buffer(
            d,
            std::mem::size_of::<RippleParams>() as u64,
            BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        );
        let waves = [0, 1].map(|i| {
            gpu::bind(
                d,
                &group,
                &[
                    inputs.as_entire_binding(),
                    BindingResource::TextureView(&field[1 - i]),
                    BindingResource::TextureView(&field[i]),
                ],
            )
        });
        let ripple = gpu::compute(
            d,
            &gpu::pipeline_layout(d, &[&group]),
            &gpu::shader(d, "Water ripples", &[include_str!("ocean_ripple.wgsl")]),
            "main",
        );
        let bind = [0, 1].map(|i| {
            gpu::bind(
                d,
                &layout,
                &[
                    uniform.as_entire_binding(),
                    BindingResource::TextureView(&ocean.disp[i]),
                    BindingResource::TextureView(&ocean.deriv[i]),
                    BindingResource::Sampler(&sampler),
                    BindingResource::TextureView(&foam),
                    BindingResource::TextureView(&field[i]),
                ],
            )
        });
        let entry = |binding, ty| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = |sample_type, multisampled| BindingType::Texture {
            sample_type,
            view_dimension: TextureViewDimension::D2,
            multisampled,
        };
        let behind_layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(
                    0,
                    texture(TextureSampleType::Float { filterable: true }, false),
                ),
                entry(1, texture(TextureSampleType::Depth, samples > 1)),
                entry(2, BindingType::Sampler(SamplerBindingType::Filtering)),
            ],
        });
        let source = shader_source(samples);
        let module = gpu::shader(d, "sea", &[&source]);
        let pipeline_layout = gpu::pipeline_layout(d, &[&layout, &behind_layout]);
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("sea"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: color,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: depth,
                depth_write_enabled: true,
                depth_compare: CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview: None,
            cache: None,
        });
        Self {
            ripple,
            waves,
            inputs,
            origin: [0.; 2],
            previous: 0,
            clock: 0.,
            ocean,
            uniform,
            bind,
            pipeline,
            started: std::time::Instant::now(),
            last: 0.0,
            volumes: 0,
            color,
            depth,
            behind_layout,
            behind: None,
        }
    }

    /// Advances the waves. Call before the scene pass.
    pub(super) fn update(
        &mut self,
        q: &Queue,
        enc: &mut CommandEncoder,
        vp: Mat4,
        eye: [f32; 3],
        (model, sun): (&purna_core::DataModel, [f32; 4]),
        volumes: &[(purna_core::InstanceId, Mat4)],
    ) {
        self.volumes = volumes.len().min(MAX_VOLUMES) as u32;
        if self.volumes == 0 {
            return;
        }
        let time = (self.started.elapsed().as_secs_f64() % 3600.0) as f32;
        let dt = (time - self.last).clamp(0.0, 0.1);
        self.last = time;
        let value = |id, key, default| purna_core::gui::number(model, id, key, default);
        self.clock += dt * value(volumes[0].0, "WaveSpeed", 1.).clamp(0., 5.);
        self.ocean.update(q, enc, self.clock, dt, 1.1, 1.);
        let mut settings = [[0.; 4]; MAX_VOLUMES];
        let mut models = [[0.0; 16]; MAX_VOLUMES];
        for ((slot, config), &(id, m)) in models.iter_mut().zip(&mut settings).zip(volumes) {
            *config = [
                value(id, "WaveHeight", 1.).clamp(0., 4.),
                value(id, "FoamAmount", 1.).clamp(0., 6.),
                value(id, "RippleSpeed", 12.).clamp(0., 60.),
                value(id, "RippleDamping", 1.5).clamp(0., 10.),
            ];
            *slot = m.to_cols_array();
        }
        let origin = [eye[0], eye[2]].map(|x| (x * 0.28 * 8.).round() / 8.);
        let mut params = RippleParams::zeroed();
        params.shift =
            std::array::from_fn(|i| ((origin[i] - self.origin[i]) * 8.).clamp(-512., 512.) as i32);
        params.origin[..2].copy_from_slice(&origin);
        self.origin = origin;
        let mut rings = [[0.; 4]; 32];
        let mut travel = [[0.; 4]; 32];
        let mut count = 0;
        for wave in &model.water.waves {
            let Some(index) = volumes
                .iter()
                .take(MAX_VOLUMES)
                .position(|(id, _)| *id == wave.water)
            else {
                continue;
            };
            if count == 32 {
                break;
            }
            let [x, z] = wave.center;
            let [_, foam, speed, decay] = settings[index];
            rings[count] = [x, z, wave.strength, wave.age];
            travel[count] = [index as f32, speed, decay, 0.];
            count += 1;
            if wave.serial > self.previous && wave.age < 0.16 {
                let slot = params.count as usize;
                params.drops[slot] = [x * 0.28, z * 0.28, 0.68, wave.strength * 0.065];
                params.foam[slot][0] = (wave.strength * foam).min(1.);
                params.count += 1;
            }
        }
        self.previous = model.water.waves.last().map_or(0, |w| w.serial);
        params.origin[2] = count as f32;
        params.origin[3] = dt;
        q.write_buffer(&self.inputs, 0, bytemuck::bytes_of(&params));
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.ripple);
            pass.set_bind_group(0, &self.waves[self.ocean.cur], &[]);
            pass.dispatch_workgroups(64, 64, 1);
        }
        let mut swell = [[[0.; 4]; 6]; MAX_VOLUMES];
        let mut flow = [[0.; 4]; MAX_VOLUMES];
        for (waves, &(id, _)) in swell.iter_mut().zip(volumes) {
            *waves = purna_core::water::swell(
                model,
                id,
                if model.water.seconds > 0. {
                    model.water.seconds
                } else {
                    f64::from(time)
                },
            );
        }
        let mut colors = [[0.; 4]; MAX_VOLUMES];
        let mut optics = [[0.; 4]; MAX_VOLUMES];
        let lighting = model.service(purna_core::ClassName::Lighting);
        let reflect = purna_core::gui::flag(model, lighting, "ReflectionsEnabled", true);
        for (i, &(id, _)) in volumes.iter().take(MAX_VOLUMES).enumerate() {
            let [r, g, b] = purna_core::gui::vector(model, id, "Color");
            let [x, _, z] = purna_core::water::current(model, id);
            let (sin, cos) = value(id, "WaveDirection", 25.).to_radians().sin_cos();
            flow[i] = [x * 0.28, z * 0.28, cos, sin];
            colors[i] = [r, g, b, 1. - value(id, "Transparency", 0.35).clamp(0., 1.)];
            optics[i] = [
                value(id, "Reflectance", 0.).clamp(0., 1.),
                value(id, "ReflectionRoughness", 0.).clamp(0., 1.),
                f32::from(u8::from(reflect)),
                0.,
            ];
        }
        let surface = Surface {
            flow,
            colors,
            optics,
            swell,
            origin: params.origin,
            settings,
            rings,
            travel,
            vp: vp.to_cols_array(),
            eye: [eye[0], eye[1], eye[2], time],
            sun,
            models,
            inv: vp.inverse().to_cols_array(),
        };
        q.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&surface));
    }

    /// Copies the opaque scene. Call between the opaque pass and `draw`.
    pub(super) fn capture(
        &mut self,
        d: &Device,
        enc: &mut CommandEncoder,
        color: &Texture,
        depth: &Texture,
    ) {
        let size = color.size();
        if self.behind.as_ref().is_none_or(|b| b.color.size() != size) {
            let usage = TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING;
            let c = gpu::texture(d, size.width, size.height, 1, 1, self.color, usage);
            // A multisampled copy target also has to be a render attachment.
            let z = d.create_texture(&TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: depth.sample_count(),
                dimension: TextureDimension::D2,
                format: self.depth,
                usage: usage | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let sampler = d.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            });
            let bind = gpu::bind(
                d,
                &self.behind_layout,
                &[
                    BindingResource::TextureView(&gpu::view(&c)),
                    BindingResource::TextureView(&gpu::view(&z)),
                    BindingResource::Sampler(&sampler),
                ],
            );
            self.behind = Some(Behind {
                color: c,
                depth: z,
                bind,
            });
        }
        if let Some(b) = &self.behind {
            enc.copy_texture_to_texture(color.as_image_copy(), b.color.as_image_copy(), size);
            enc.copy_texture_to_texture(depth.as_image_copy(), b.depth.as_image_copy(), size);
        }
    }

    pub(super) fn draw<'a>(&'a self, pass: &mut RenderPass<'a>) -> bool {
        let Some(behind) = self.behind.as_ref().filter(|_| self.volumes > 0) else {
            return false;
        };
        pass.set_bind_group(1, &behind.bind, &[]);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind[self.ocean.cur], &[]);
        pass.draw(0..GRID * GRID * 6, 0..self.volumes);
        true
    }
}

/// `ocean.wgsl` with the depth type that matches the scene's sample count.
pub(super) fn shader_source(samples: u32) -> String {
    let depth = if samples > 1 {
        "texture_depth_multisampled_2d"
    } else {
        "texture_depth_2d"
    };
    include_str!("ocean.wgsl").replace("@DEPTH@", depth)
}
