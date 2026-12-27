use purna_gfx::{cache::Cache, wgpu::*};

pub(super) struct Post {
    pub input: TextureView,
    pipeline: RenderPipeline,
    group: BindGroup,
    uniform: Buffer,
}
impl Post {
    pub fn new(
        d: &Device,
        cache: &mut Cache,
        [width, height]: [u32; 2],
        format: TextureFormat,
        depth: &TextureView,
        multisampled: bool,
    ) -> Self {
        let input = cache
            .target(
                d,
                "post input",
                Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                format,
            )
            .create_view(&Default::default());
        // Same source for both sample counts: `textureLoad(.., 0)` means mip 0 or sample 0.
        let module = if multisampled {
            static MULTI: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
                include_str!("post.wgsl")
                    .replace("texture_depth_2d", "texture_depth_multisampled_2d")
            });
            cache.shader(d, &MULTI)
        } else {
            cache.shader(d, include_str!("post.wgsl"))
        };
        let pipeline = cache.pipeline(if multisampled { "post x4" } else { "post" }, || {
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Bloom and grade"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some("fragment"),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        });
        let uniform = d.create_buffer(&BufferDescriptor {
            label: Some("post effects"),
            size: std::mem::size_of::<[f32; 68]>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&input),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(depth),
                },
            ],
        });
        Self {
            input,
            pipeline,
            group,
            uniform,
        }
    }
    pub fn set(&self, q: &Queue, effects: &[f32; 20], water: Option<&[f32; 48]>) {
        if let Some(data) = water {
            q.write_buffer(&self.uniform, 80, bytemuck::cast_slice(data));
        }
        q.write_buffer(&self.uniform, 0, bytemuck::cast_slice(effects));
    }
    pub fn encode(&self, enc: &mut CommandEncoder, out: &TextureView, mode: u32) {
        let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: out,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, mode..mode + 1);
    }
}

/// Water is bounded. Never attenuate the entire ray once it has left the volume.
pub(super) fn immersion(
    model: &purna_core::DataModel,
    volumes: &[(purna_core::InstanceId, glam::Mat4)],
    eye: glam::Vec3,
    vp: glam::Mat4,
    sun: [f32; 4],
    seconds: f64,
) -> Option<[f32; 48]> {
    let local = model.water.flows.iter().filter_map(|(&id, g)| {
        let (floor, top, _) = g.sample(eye.x, eye.z)?;
        if eye.y < floor
            || eye.y > top
            || purna_core::gui::number(model, id, "Transparency", 0.35) >= 1.
        {
            return None;
        }
        let w = g.width as f32 * g.step[0];
        let l = (g.depth.len() / g.width) as f32 * g.step[1];
        let center = glam::Vec3::new(
            g.origin[0] + w * 0.5,
            (floor + top) * 0.5,
            g.origin[1] + l * 0.5,
        );
        Some((
            id,
            glam::Mat4::from_translation(center)
                * glam::Mat4::from_scale(glam::Vec3::new(w, top - floor, l)),
        ))
    });
    for (id, transform) in local.chain(volumes.iter().copied()) {
        let inv = transform.inverse();
        let p = inv.transform_point3(eye);
        if !p.is_finite() || p.x.abs() > 0.5 || p.z.abs() > 0.5 || p.y < -0.5 {
            continue;
        }
        let h = transform.y_axis.truncate().length();
        let n = |name, default| purna_core::gui::number(model, id, name, default);
        let wake = model.water.height(
            id,
            [eye.x, eye.z],
            n("RippleSpeed", 12.).clamp(0., 60.),
            n("RippleDamping", 1.5).clamp(0., 10.),
        );
        let swell = purna_core::water::sample_swell(
            purna_core::water::swell(model, id, seconds),
            eye.x,
            eye.z,
        );
        let rim = ((0.5 - p.x.abs().max(p.z.abs())) / 0.06).clamp(0., 1.);
        let depth = if model.water.flows.contains_key(&id) {
            (0.5 - p.y) * h
        } else {
            (0.5 - p.y) * h
                + ((swell + wake) * rim * rim * (3. - 2. * rim)).clamp(-0.42 * h, 0.42 * h)
        };
        if depth <= 0. {
            continue;
        }
        let mut data = [0.; 48];
        data[..16].copy_from_slice(&vp.inverse().to_cols_array());
        data[16..32].copy_from_slice(&inv.to_cols_array());
        data[32..36].copy_from_slice(&eye.extend((seconds % 3600.) as f32).to_array());
        data[36..40].copy_from_slice(&[
            depth,
            n("UnderwaterVisibility", 22.).clamp(1., 250.),
            h,
            0.,
        ]);
        data[40..43].copy_from_slice(&purna_core::gui::vector(model, id, "Color"));
        data[44..].copy_from_slice(&sun);
        return Some(data);
    }
    None
}
