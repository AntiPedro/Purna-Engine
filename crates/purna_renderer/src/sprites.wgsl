struct Camera { vp: mat4x4f, right: vec4f, up: vec4f }
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var textures: texture_2d_array<f32>;
@group(0) @binding(2) var nearest: sampler;

struct Out {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) @interpolate(flat) look: vec4f,
}

@vertex fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec4f,
    @location(1) color: vec4f,
    @location(2) look: vec4f,
) -> Out {
    var corners = array<vec2f, 6>(
        vec2f(-1., -1.), vec2f(1., -1.), vec2f(1., 1.),
        vec2f(-1., -1.), vec2f(1., 1.), vec2f(-1., 1.),
    );
    let corner = corners[index];
    var extent = 1.;
    if look.z < 0.5 && look.y < 0.5 {
        extent = 1. + look.w;
    }
    let s = sin(look.x);
    let c = cos(look.x);
    let turned = vec2f(corner.x * c + corner.y * s, corner.y * c - corner.x * s);
    let offset = (camera.right.xyz * turned.x + camera.up.xyz * turned.y) * place.w * extent;
    var out: Out;
    out.position = camera.vp * vec4f(place.xyz + offset, 1.);
    out.uv = corner * extent;
    out.color = vec4f(pow(color.rgb, vec3f(2.2)), color.a);
    out.look = look;
    return out;
}

fn over(under: vec4f, color: vec4f, strength: f32) -> vec4f {
    let top = color * strength;
    return top + under * (1. - top.a);
}

@fragment fn fragment(v: Out) -> @location(0) vec4f {
    let texel = textureSample(
        textures, nearest, v.uv * vec2f(0.5, -0.5) + 0.5, i32(max(v.look.z - 1., 0.)));
    if v.look.z > 0.5 {
        return texel * v.color;
    }
    if v.look.y > 0.5 {
        if min(abs(v.uv.x), abs(v.uv.y)) > 0.08 {
            discard;
        }
        return v.color;
    }
    let distance = length(v.uv);
    var out = vec4f(0.);
    if distance < 1. + v.look.w {
        out = over(out, v.color, 0.15);
    }
    if distance < 0.72 {
        out = over(out, v.color, 0.42);
    }
    if distance < 0.42 {
        out = over(out, v.color, 1.);
    }
    if all(out == vec4f(0.)) {
        discard;
    }
    return out;
}
