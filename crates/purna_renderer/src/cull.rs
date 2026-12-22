use purna_gfx::{cache::Cache, wgpu::*};
use std::ops::Range;

pub(super) struct Culler {
    pipeline: ComputePipeline,
}
pub(super) struct Commands {
    pub args: Buffer,
    pub visible: BindGroup,
    inputs: BindGroup,
    groups: [u32; 2],
}
impl Culler {
    pub fn new(d: &Device, cache: &mut Cache) -> Option<Self> {
        if !d.features().contains(Features::INDIRECT_FIRST_INSTANCE) {
            return None;
        }
        let module = cache.shader(d, include_str!("cull.wgsl"));
        Some(Self {
            pipeline: d.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some("Opaque culling"),
                layout: None,
                module: &module,
                entry_point: Some("cull"),
                compilation_options: Default::default(),
                cache: None,
            }),
        })
    }
    pub fn prepare(
        &self,
        device: (&Device, &Queue),
        cache: &mut Cache,
        scene: &RenderPipeline,
        buffers: (&Buffer, &Buffer),
        solid: &[(Range<u32>, Range<u32>)],
    ) -> Option<Commands> {
        let (d, q) = device;
        let (camera, objects) = buffers;
        if solid.is_empty()
            || solid.len() > d.limits().max_compute_workgroups_per_dimension as usize
        {
            return None;
        }
        let mut groups = 1;
        let commands: Vec<_> = solid
            .iter()
            .map(|(v, i)| {
                groups = groups.max((i.len() as u32).div_ceil(64).min(64));
                [v.len() as u32, 0, v.start, 0, i.start, i.len() as u32]
            })
            .collect();
        let bytes = bytemuck::cast_slice(&commands);
        let args = cache.buffer(
            d,
            "draw commands",
            bytes.len() as u64,
            BufferUsages::INDIRECT | BufferUsages::STORAGE,
        );
        q.write_buffer(&args, 0, bytes);
        let output = cache.buffer(
            d,
            "visible instances",
            objects.size(),
            BufferUsages::STORAGE,
        );
        let entries = [camera, objects, &output, &args]
            .into_iter()
            .enumerate()
            .map(|(binding, b)| BindGroupEntry {
                binding: binding as u32,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>();
        let inputs = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let visible = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &scene.get_bind_group_layout(1),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: output.as_entire_binding(),
            }],
        });
        Some(Commands {
            args,
            visible,
            inputs,
            groups: [groups, solid.len() as u32],
        })
    }
    pub fn encode(&self, enc: &mut CommandEncoder, cmd: &Commands) {
        let mut pass = enc.begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &cmd.inputs, &[]);
        pass.dispatch_workgroups(cmd.groups[0], cmd.groups[1], 1);
    }
}
