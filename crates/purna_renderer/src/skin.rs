use purna_core::Geometry;
use purna_gfx::wgpu::{util::DeviceExt, *};
use purna_render::animation::Animation;

pub(super) struct Skin {
    pub geometry: Geometry,
    /// Bound over the whole clip, so culling never depends on the current pose.
    pub half: glam::Vec3,
    pipeline: ComputePipeline,
    group: BindGroup,
    palette: Buffer,
    output: Buffer,
}
impl Skin {
    pub fn new(d: &Device, geometry: Geometry, clip: &Animation) -> purna_gfx::Result<Self> {
        if geometry.is_empty()
            || geometry.len() != clip.influences.len()
            || !geometry.len().is_multiple_of(3)
            || geometry.len() as u64 * 40 > u64::from(d.limits().max_storage_buffer_binding_size)
            || std::mem::size_of_val(clip.influences.as_slice()) as u64
                > u64::from(d.limits().max_storage_buffer_binding_size)
            || (geometry.len() / 3).div_ceil(64)
                > d.limits().max_compute_workgroups_per_dimension as usize
        {
            return Err("Mismatched skin geometry".into());
        }
        let half = clip.half_extent()?;
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Linear blend skin"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let pipeline = d.create_compute_pipeline(&ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("skin"),
            compilation_options: Default::default(),
            cache: None,
        });
        let corners = d.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&clip.influences),
            usage: BufferUsages::STORAGE,
        });
        let alloc = |size, usage| {
            d.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage: BufferUsages::STORAGE | usage,
                mapped_at_creation: false,
            })
        };
        let palette = alloc(256 * 64, BufferUsages::COPY_DST);
        let output = alloc(
            geometry.len() as u64 * 40,
            BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
        );
        let entries = [&corners, &palette, &output]
            .into_iter()
            .enumerate()
            .map(|(i, b)| BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>();
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        Ok(Self {
            geometry,
            half,
            pipeline,
            group,
            palette,
            output,
        })
    }
    /// Fills the output with the full vertices; the shader overwrites positions and normals.
    pub fn prime(&self, q: &Queue, vertices: &[u8]) {
        if vertices.len() as u64 == self.output.size() {
            q.write_buffer(&self.output, 0, vertices);
        }
    }
    pub fn sample(&self, q: &Queue, clip: &Animation, t: f32) -> purna_gfx::Result<()> {
        let matrices = clip
            .palette(t)?
            .into_iter()
            .map(|m| m.to_cols_array())
            .collect::<Vec<_>>();
        q.write_buffer(&self.palette, 0, bytemuck::cast_slice(&matrices));
        Ok(())
    }
    pub fn encode(&self, enc: &mut CommandEncoder, buffer: &Buffer, offset: u64) {
        {
            let mut pass = enc.begin_compute_pass(&ComputePassDescriptor::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.dispatch_workgroups((self.geometry.len() as u32 / 3).div_ceil(64), 1, 1);
        }
        enc.copy_buffer_to_buffer(&self.output, 0, buffer, offset, self.output.size());
    }
}
