struct Params { time: f32, dt: f32, lambda: f32, foam: f32 }
struct Pair { a: vec4f, b: vec4f }
@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read> h0: array<vec4f>;
@group(0) @binding(2) var<storage, read_write> tmp: array<Pair>;
@group(0) @binding(3) var t_prev: texture_2d_array<f32>;
@group(0) @binding(4) var o_disp: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(5) var o_deriv: texture_storage_2d_array<rgba16float, write>;

const N: u32 = 256u;
const TAU: f32 = 6.28318530718;
var<workgroup> line: array<array<Pair, 256>, 2>;

fn cmul(a: vec2f, b: vec2f) -> vec2f { return vec2f(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
fn imul_i(a: vec2f) -> vec2f { return vec2f(-a.y, a.x); }

// 256 point inverse FFT of one row/column entirely in workgroup memory.
// Radix-4 (two radix-2 stages fused): half the barriers, 64 threads per line.
fn twiddle(p: u32, size: u32) -> vec2f {
  let arg = TAU * f32(p % size) / f32(size);
  return vec2f(cos(arg), sin(arg));
}
fn rot(w: vec2f, v: Pair) -> Pair { return Pair(vec4f(cmul(w, v.a.xy), cmul(w, v.a.zw)), vec4f(cmul(w, v.b.xy), cmul(w, v.b.zw))); }
fn add(x: Pair, y: Pair) -> Pair { return Pair(x.a + y.a, x.b + y.b); }
fn fft(j: u32) {
  for (var stage = 0u; stage < 4u; stage++) {
    workgroupBarrier();
    let R = 4u << (2u * stage);
    let src = stage & 1u;
    for (var n = 0u; n < 4u; n++) {
      let i = j + n * 64u;
      let k = (i / R) * (R >> 2u) + (i % (R >> 2u));
      let w1 = twiddle(i, R >> 1u);
      let lo = add(line[src][k], rot(w1, line[src][k + 128u]));
      let hi = add(line[src][k + 64u], rot(w1, line[src][k + 192u]));
      line[1u - src][i] = add(lo, rot(twiddle(i, R), hi));
    }
  }
  workgroupBarrier();
}

// time evolution of the spectrum + horizontal FFT
fn evolve(x: u32, y: u32, c: u32) {
  let idx = c * N * N + y * N + x;
  var n = vec2f(f32(x), f32(y));
  if (n.x >= 128.0) { n.x -= 256.0; }
  if (n.y >= 128.0) { n.y -= 256.0; }
  var L = 260.0;
  if (c == 1u) { L = 47.0; }
  if (c == 2u) { L = 9.5; }
  let k = n * TAU / L;
  let len = max(length(k), 1e-5);
  let w = sqrt(9.81 * len);
  let ph = (w * P.time) % TAU;
  let e = vec2f(cos(ph), sin(ph));
  let s = h0[idx];
  let h = cmul(s.xy, e) + cmul(s.zw, vec2f(e.x, -e.y));
  let ih = imul_i(h);
  let dx = ih * (k.x / len);
  let dz = ih * (k.y / len);
  let dzdx = -h * (k.x * k.y / len);
  let dyx = ih * k.x;
  let dyz = ih * k.y;
  let dxx = -h * (k.x * k.x / len);
  let dzz = -h * (k.y * k.y / len);
  line[0][x] = Pair(vec4f(dx + imul_i(dz), h + imul_i(dzdx)), vec4f(dyx + imul_i(dyz), dxx + imul_i(dzz)));
}

@compute @workgroup_size(64)
fn rows(@builtin(local_invocation_index) j: u32, @builtin(workgroup_id) wg: vec3u) {
  let y = wg.x;
  let c = wg.y;
  for (var n = 0u; n < 4u; n++) { evolve(j + n * 64u, y, c); }
  fft(j);
  for (var n = 0u; n < 4u; n++) {
    let x = j + n * 64u;
    tmp[c * N * N + y * N + x] = line[0][x];
  }
}

// vertical FFT + assembly of displacement / derivatives / foam
fn assemble(x: u32, y: u32, c: u32) {
  let a = line[0][y].a; // dx, dz, dy, dzdx
  let b = line[0][y].b; // dyx, dyz, dxx, dzz
  let Jxx = 1.0 + P.lambda * b.z;
  let Jzz = 1.0 + P.lambda * b.w;
  let Jxz = P.lambda * a.w;
  let J = Jxx * Jzz - Jxz * Jxz;
  var bias = 0.72;
  var decay = 0.24;
  if (c == 1u) { bias = 0.64; decay = 0.4; }
  if (c == 2u) { bias = 0.5; decay = 0.85; }
  bias += (P.foam - 1.0) * 0.3;
  let px = vec2i(i32(x), i32(y));
  let prev = textureLoad(t_prev, px, i32(c), 0).a;
  let fresh = clamp((bias - J) * 2.2, 0.0, 1.0);
  let foam = max(prev * exp(-P.dt * decay), fresh);
  textureStore(o_disp, px, i32(c), vec4f(P.lambda * a.x, a.z, P.lambda * a.y, foam));
  textureStore(o_deriv, px, i32(c), vec4f(b.x, b.y, P.lambda * b.z, P.lambda * b.w));
}

@compute @workgroup_size(64)
fn cols(@builtin(local_invocation_index) j: u32, @builtin(workgroup_id) wg: vec3u) {
  let x = wg.x;
  let c = wg.y;
  for (var n = 0u; n < 4u; n++) {
    let y = j + n * 64u;
    line[0][y] = tmp[c * N * N + y * N + x];
  }
  fft(j);
  for (var n = 0u; n < 4u; n++) { assemble(x, j + n * 64u, c); }
}
