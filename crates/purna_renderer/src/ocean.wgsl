// Surface shading adapted from AntiPedro/water `water.wgsl`: same cascades, foam, scattering and glitter.
struct Surface { vp: mat4x4f, eye: vec4f, sun: vec4f, models: array<mat4x4f, 4>, inv: mat4x4f }
@group(0) @binding(0) var<uniform> G: Surface;
@group(0) @binding(1) var t_disp: texture_2d_array<f32>;
@group(0) @binding(2) var t_deriv: texture_2d_array<f32>;
@group(0) @binding(3) var s_repeat: sampler;
@group(1) @binding(0) var t_scene: texture_2d<f32>;
@group(1) @binding(1) var t_depth: @DEPTH@;
@group(1) @binding(2) var s_clamp: sampler;
const CASCADE: vec3f = vec3f(260.0, 47.0, 9.5);
// The original works in metres; one stud is 0.28 m.
const METRES: f32 = 0.28;
const GRID: u32 = 192u;

struct V { @builtin(position) pos: vec4f, @location(0) world: vec3f, @location(1) q: vec2f, @location(2) crest: f32 }

@vertex
fn vs(@builtin(vertex_index) index: u32, @builtin(instance_index) volume: u32) -> V {
  var corners = array<vec2u, 6>(vec2u(0u, 0u), vec2u(0u, 1u), vec2u(1u, 0u), vec2u(1u, 0u), vec2u(0u, 1u), vec2u(1u, 1u));
  let cell = index / 6u;
  let grid = vec2f(vec2u(cell % GRID, cell / GRID) + corners[index % 6u]) / f32(GRID);
  var w = (G.models[volume] * vec4f(grid.x - 0.5, 0.5, grid.y - 0.5, 1.0)).xyz;
  let p = w.xz * METRES;
  var d = vec3f(0.0);
  d += textureSampleLevel(t_disp, s_repeat, p / CASCADE.x, 0, 0.0).xyz;
  d += textureSampleLevel(t_disp, s_repeat, p / CASCADE.y, 1, 0.0).xyz;
  d += textureSampleLevel(t_disp, s_repeat, p / CASCADE.z, 2, 0.0).xyz;
  // Keep the rim on the volume's edge so no gaps open at the sides.
  let rim = min(min(grid.x, 1.0 - grid.x), min(grid.y, 1.0 - grid.y));
  d *= smoothstep(0.0, 0.04, rim) / METRES;
  w += d;
  return V(G.vp * vec4f(w, 1.0), w, p, d.y * METRES);
}

fn sky(d: vec3f) -> vec3f {
  return mix(vec3f(0.55, 0.68, 0.8), vec3f(0.09, 0.25, 0.55), pow(clamp(d.y, 0.0, 1.0), 0.5));
}

// World position of the opaque scene behind `uv`.
fn behind_at(uv: vec2f) -> vec3f {
  let dim = vec2i(textureDimensions(t_depth));
  let px = clamp(vec2i(uv * vec2f(dim)), vec2i(0), dim - 1);
  let z = textureLoad(t_depth, px, 0);
  let h = G.inv * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z, 1.0);
  return h.xyz / h.w;
}

@fragment
fn fs(i: V) -> @location(0) vec4f {
  let to_cam = G.eye.xyz - i.world;
  let dist = length(to_cam) * METRES;
  let view = normalize(to_cam);
  let d0 = textureSample(t_deriv, s_repeat, i.q / CASCADE.x, 0);
  let d1 = textureSample(t_deriv, s_repeat, i.q / CASCADE.y, 1);
  let d2 = textureSample(t_deriv, s_repeat, i.q / CASCADE.z, 2);
  let detail = 1.0 - smoothstep(40.0, 260.0, dist);
  let D = d0 + d1 + d2 * detail;
  let slope = vec2f(D.x / max(1.0 + D.z, 0.2), D.y / max(1.0 + D.w, 0.2));
  let N = normalize(vec3f(-slope.x, 1.0, -slope.y));
  let f0 = textureSample(t_disp, s_repeat, i.q / CASCADE.x, 0).a;
  let f1 = textureSample(t_disp, s_repeat, i.q / CASCADE.y, 1).a;
  let f2 = textureSample(t_disp, s_repeat, i.q / CASCADE.z, 2).a;
  let foam = smoothstep(0.15, 0.9, f0 + f1 * 0.75 + f2 * 0.3 * detail);
  let sun = normalize(G.sun.xyz);
  let light = G.sun.w;
  let below = G.eye.y < i.world.y;
  if (below) {
    let glow = pow(max(dot(-view, sun), 0.0), 40.0);
    return vec4f(vec3f(0.006, 0.085, 0.13) + vec3f(0.3, 0.6, 0.6) * (max(dot(-view, N), 0.0) * 0.35 + glow), 0.75);
  }
  let NdV = max(dot(N, view), 0.0);
  let F = 0.02 + 0.98 * pow(1.0 - max(NdV, 0.05), 5.0);
  var R = reflect(-view, N);
  R.y = abs(R.y) * 0.95 + 0.02;
  // Refraction with per-channel absorption, constants from the original.
  let suv = i.pos.xy / vec2f(textureDimensions(t_scene));
  var ruv = suv + vec2f(N.x, -N.z) * 0.045 / max(1.0, dist * 0.12);
  var hit = behind_at(ruv);
  // Never refract something that is in front of the surface.
  if (length(hit - G.eye.xyz) < length(to_cam)) { ruv = suv; hit = behind_at(ruv); }
  let thick = max(length(hit - G.eye.xyz) - length(to_cam), 0.0) * METRES;
  let behind = textureSampleLevel(t_scene, s_clamp, ruv, 0.0).rgb;
  let trans = exp(-thick * vec3f(0.38, 0.11, 0.075));
  let deep = vec3f(0.004, 0.036, 0.058) * (0.8 + 0.9 * max(dot(N, sun), 0.0) * light);
  var body = behind * trans + deep * (1.0 - trans);
  let sun_h = normalize(vec3f(sun.x, 0.0001, sun.z));
  let crest = clamp(i.crest * 0.55 + 0.25, 0.0, 1.6);
  let back = pow(max(dot(-view, normalize(sun_h + vec3f(0.0, 0.15, 0.0))), 0.0), 3.0);
  let steep = clamp(length(slope) * 1.4, 0.0, 1.0);
  body += vec3f(0.015, 0.22, 0.17) * crest * (back * 1.3 * (0.3 + steep) + NdV * NdV * 0.12) * (light + 0.15);
  var col = mix(body, sky(normalize(R)), F);
  let H = normalize(view + sun);
  let NdH = max(dot(N, H), 0.0);
  let a2 = 0.0004;
  let den = NdH * NdH * (a2 - 1.0) + 1.0;
  col += vec3f(1.0, 0.92, 0.8) * min(a2 / (3.14159 * den * den) * F / (4.0 * max(NdV, 0.2)), 8.0) * light;
  col = mix(col, vec3f(0.75, 0.8, 0.82) * (0.4 + 0.6 * light), foam * 0.9);
  // soft edge against objects
  col = mix(behind, col, clamp(thick * 9.0 + foam, 0.0, 1.0));
  // Linear output: the sRGB scene target encodes it.
  return vec4f(col, 1.0);
}
