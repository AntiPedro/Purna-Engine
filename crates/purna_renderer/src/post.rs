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
        let module = cache.shader(d, include_str!("post.wgsl"));
        let pipeline = cache.pipeline("post", || {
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
            size: std::mem::size_of::<[f32; 16]>() as u64,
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
            ],
        });
        Self {
            input,
            pipeline,
            group,
            uniform,
        }
    }
    pub fn set(&self, q: &Queue, effects: &[f32; 16]) {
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
