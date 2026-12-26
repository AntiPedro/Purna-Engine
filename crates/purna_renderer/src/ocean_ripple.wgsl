// AntiPedro/Water crate/src/shaders/ripple.wgsl
struct R {
  shift: vec2i, count: u32, pad: u32,
  origin: vec4f,
  drops: array<vec4f, 32>,
  drop_foam: array<vec4f, 32>,
}
@group(0) @binding(0) var<uniform> U: R;
@group(0) @binding(1) var t_prev: texture_2d<f32>;
@group(0) @binding(2) var o_next: texture_storage_2d<rgba16float, write>;
const RES: i32 = 512;
const SIZE: f32 = 64.0;
fn fetch_cell(p: vec2i) -> vec4f {
  if (p.x < 0 || p.y < 0 || p.x >= RES || p.y >= RES) { return vec4f(0.0); }
  return textureLoad(t_prev, p, 0);
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let px = vec2i(id.xy);
  let frag = vec2f(id.xy) + 0.5;
  let s = px + U.shift;
  let c = fetch_cell(s);
  let a = fetch_cell(s + vec2i(-1, 0));
  let b = fetch_cell(s + vec2i(1, 0));
  let d = fetch_cell(s + vec2i(0, -1));
  let e = fetch_cell(s + vec2i(0, 1));
  let avg = (a.r + b.r + d.r + e.r) * 0.25;
  var v = c.g + (avg - c.r) * 1.5;
  v *= 0.992;
  var h = (c.r + v) * 0.996;
  var foam = (c.b * 0.7 + (a.b + b.b + d.b + e.b) * 0.075) * 0.995;
  let world = U.origin.xy + (frag / f32(RES) - 0.5) * SIZE;
  for (var i = 0u; i < U.count; i++) {
    let dr = U.drops[i];
    let q = length(world - dr.xy) / dr.z;
    if (q < 1.0) {
      let f = 0.5 + 0.5 * cos(q * 3.14159);
      h -= f * dr.w;
      foam = min(1.0, foam + f * U.drop_foam[i].x);
    }
  }
  let ed = abs(frag / f32(RES) - 0.5) * 2.0;
  let edge = 1.0 - smoothstep(0.86, 1.0, max(ed.x, ed.y));
  textureStore(o_next, px, vec4f(h * mix(0.9, 1.0, edge), v * mix(0.9, 1.0, edge), foam * edge, 1.0));
}
