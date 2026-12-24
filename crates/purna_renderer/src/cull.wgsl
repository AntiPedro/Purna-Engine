struct ObjectData { model:mat4x4f, normal:mat4x4f, tint:vec4f, material:vec4f }
// First five words follow DrawIndexedIndirectArgs. Last word bounds the source range.
struct Draw { indices:u32, count:atomic<u32>, start:u32, base:i32, first:u32, capacity:u32 }
@group(0) @binding(0) var<uniform> vp:mat4x4f;
@group(0) @binding(1) var<storage,read> objects:array<ObjectData>;
@group(0) @binding(2) var<storage,read_write> compact:array<ObjectData>;
@group(0) @binding(3) var<storage,read_write> draws:array<Draw>;
// material.yzw holds the local half extents of the mesh.
fn inside(p:vec4f, half:vec3f)->bool {
    return p.w+dot(abs(p.xyz),half)>=0.;
}
@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id:vec3u, @builtin(num_workgroups) groups:vec3u) {
    let first=draws[id.y].first;
    for(var i=id.x; i<draws[id.y].capacity; i+=groups.x*64u) {
        let slot=first+i;
        let rows=transpose(vp*objects[slot].model);
        let w=rows[3];
        let h=objects[slot].material.yzw;
        if inside(w+rows[0],h) && inside(w-rows[0],h) && inside(w+rows[1],h) && inside(w-rows[1],h) && inside(rows[2],h) && inside(w-rows[2],h) {
            let dst=first+atomicAdd(&draws[id.y].count,1u);
            compact[dst]=objects[slot];
        }
    }
}
