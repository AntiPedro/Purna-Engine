struct Corner { p:vec4f, joints:vec4f, weights:vec4f }
@group(0) @binding(0) var<storage,read> corners:array<Corner>;
@group(0) @binding(1) var<storage,read> palette:array<mat4x4f>;
@group(0) @binding(2) var<storage,read_write> output:array<f32>;
fn deform(i:u32)->vec3f {
    let c=corners[i];
    var p=vec3f(0.);
    for(var k=0u;k<4u;k++) {p+=(palette[u32(c.joints[k])]*c.p).xyz*c.weights[k];}
    return p;
}
@compute @workgroup_size(64)
fn skin(@builtin(global_invocation_id) id:vec3u) {
    let i=id.x*3u;
    if i+2u>=arrayLength(&corners){return;}
    let p=array<vec3f,3>(deform(i),deform(i+1u),deform(i+2u));
    let cross_n=cross(p[1]-p[0],p[2]-p[0]);
    let n=cross_n/max(length(cross_n),.00000001);
    for(var j=0u;j<3u;j++) {
        let base=(i+j)*10u;
        for(var k=0u;k<3u;k++){output[base+k]=p[j][k];output[base+3u+k]=n[k];}
    }
}
