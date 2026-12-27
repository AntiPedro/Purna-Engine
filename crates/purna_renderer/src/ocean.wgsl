// Surface shading adapted from AntiPedro/water `water.wgsl`: same cascades, foam, scattering and glitter.
struct Surface { vp: mat4x4f, eye: vec4f, sun: vec4f, models: array<mat4x4f, 4>, inv: mat4x4f, origin: vec4f, settings:array<vec4f,4>, swell:array<array<vec4f,6>,4>, flow:array<vec4f,4>, colors:array<vec4f,4>, optics:array<vec4f,4>, rings:array<vec4f,32>, travel:array<vec4f,32> }
@group(0) @binding(0) var<uniform> G: Surface;
@group(0) @binding(1) var t_disp: texture_2d_array<f32>;
@group(0) @binding(2) var t_deriv: texture_2d_array<f32>;
@group(0) @binding(3) var s_repeat: sampler;
@group(1) @binding(0) var t_scene: texture_2d<f32>;
@group(1) @binding(1) var t_depth: @DEPTH@;
@group(1) @binding(2) var s_clamp: sampler;
@group(0) @binding(4) var t_foam: texture_2d<f32>;
@group(0) @binding(5) var waves: texture_2d<f32>;
const RIPPLE_SIZE=64.0;
fn ripple(p:vec2f)->vec4f{
 let uv=(p-G.origin.xy)/RIPPLE_SIZE+0.5;
 if any(abs(uv-0.5)>vec2f(0.5)){return vec4f(0.);}
 return textureSampleLevel(waves,s_repeat,uv,0.);
}
const CASCADE: vec3f = vec3f(260.0, 47.0, 9.5);
// The original works in metres; one stud is 0.28 m.
const METRES: f32 = 0.28;
const GRID: u32 = 192u;

struct V { @builtin(position) pos: vec4f, @location(0) world: vec3f, @location(1) q: vec2f, @location(2) crest: f32, @location(3) @interpolate(flat) config: vec4f, @location(4) wake:f32, @location(5) @interpolate(flat) volume:u32 }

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
  let size=vec3f(length(G.models[volume][0].xyz),length(G.models[volume][1].xyz),length(G.models[volume][2].xyz));
  let gain=min(1.0,min(size.x,size.z)/90.0);
  let config=G.settings[volume];
 d*=config.x;
 var wake=0.;
 for(var j=0u;j<u32(G.origin.z);j++){
 let motion=G.travel[j];
 if u32(motion.x)!=volume {continue;}
 let wave=G.rings[j];
 let r=distance(w.xz,wave.xy);
 let x=r-wave.w*motion.y;
 if abs(x)<4.0 {
 let amp=wave.z*exp(-0.5*x*x-wave.w*motion.z)/(1.+r*0.22);
 wake-=amp*cos(x*2.8);
 }
 }
 d.y+=ripple(p).r;
  d *= smoothstep(0.0, 0.06, rim) * gain / METRES;
  // Match the fixed-step field at the displaced world coordinates.
  var surface=0.;
  for(var component=0u;component<6u;component++){
    let mode=G.swell[volume][component];
    surface+=mode.w*sin(dot(mode.xy,w.xz)-mode.z);
  }
  d.y=clamp(d.y*0.09+(surface+clamp(wake,-1.5,1.5))*smoothstep(0.,0.06,rim),-size.y*0.42,size.y*0.42);
  d.x=clamp(d.x,-rim*size.x*0.9,rim*size.x*0.9);
  d.z=clamp(d.z,-rim*size.z*0.9,rim*size.z*0.9);
  w += d;
  let local_settings=vec4f(config.x*sqrt(gain),config.y*sqrt(gain),config.zw);
  return V(G.vp * vec4f(w, 1.0), w, p, d.y * METRES, local_settings,(surface+wake)*smoothstep(0.,0.06,rim),volume);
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

fn ss(a: f32, b: f32, x: f32) -> f32 {
  let t = clamp((x - a) / (b - a), 0.0, 1.0);
  return t * t * (3.0 - 2.0 * t);
}
fn fmodf(x: f32, y: f32) -> f32 { return x - y * floor(x / y); }
fn hash12(p: vec2f) -> f32 {
  var p3 = fract(vec3f(p.x, p.y, p.x) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
fn vnoise(p: vec2f) -> f32 {
  let i = floor(p);
  var f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash12(i), hash12(i + vec2f(1.0, 0.0)), f.x), mix(hash12(i + vec2f(0.0, 1.0)), hash12(i + vec2f(1.0, 1.0)), f.x), f.y);
}
fn fbm(q: vec2f) -> f32 {
  var p = q;
  var a = 0.5;
  var s = 0.0;
  for (var i = 0; i < 5; i++) {
    s += a * vnoise(p);
    p = mat2x2f(1.6, 1.2, -1.2, 1.6) * p;
    a *= 0.5;
  }
  return s;
}
fn sky_color(d:vec3f,sun_amount:f32)->vec3f{
 let clouds=ss(0.51,0.76,fbm(d.xz*2.2/(abs(d.y)+0.2)+G.eye.w*0.006));
 return mix(sky(d),vec3f(0.87,0.92,0.98),clouds*0.65)*clamp(G.sun.w,0.12,1.3)
 +vec3f(ss(0.99955,0.99975,dot(d,normalize(G.sun.xyz)))*sun_amount*G.sun.w);
}
fn water_fog_color(d:vec3f,amount:f32)->vec3f{
 return mix(vec3f(0.004,0.036,0.058),vec3f(0.015,0.2,0.23),amount*(1.0+d.y)*0.7);
}
@fragment
fn fs(input:V,@builtin(front_facing) front:bool)->@location(0) vec4f{
 var i=input;
 i.world*=METRES;
 let time=G.eye.w;
 let sun_dir=normalize(G.sun.xyz);
 let sun_col=vec3f(1.0,0.93,0.8)*G.sun.w;
 let daylight=clamp(G.sun.w,0.12,1.25);
 let tint=G.colors[i.volume];
 let optics=G.optics[i.volume];
 let clarity=0.65/max(tint.a,0.04);
 let cam_pos=G.eye.xyz*METRES;
  let to_cam = cam_pos - i.world;
  let dist = length(to_cam);
  let V_ = to_cam / dist;

  let d0 = textureSample(t_deriv, s_repeat, i.q / CASCADE.x, 0);
  let d1 = textureSample(t_deriv, s_repeat, i.q / CASCADE.y, 1);
  let d2 = textureSample(t_deriv, s_repeat, i.q / CASCADE.z, 2);
  let detail = 1.0 - ss(40.0, 260.0, dist);
  let D = d0 + d1 + d2 * detail;
  var slope = vec2f(D.x / max(1.0 + D.z, 0.2), D.y / max(1.0 + D.w, 0.2));

  slope*=i.config.x;
 let dx=dpdx(i.world.xz);
 let dz=dpdy(i.world.xz);
 let det=dx.x*dz.y-dx.y*dz.x;
 let grad=vec2f(dz.y,-dz.x)*dpdx(i.wake)+vec2f(-dx.y,dx.x)*dpdy(i.wake);
 slope+=grad*METRES*sign(det)/max(abs(det),0.000001);
 // interactive ripple normals (only near the viewer, where they are visible)
  let rip = ripple(i.world.xz);
  if (dist < 70.0 && all(abs(i.world.xz - G.origin.xy) < vec2f(RIPPLE_SIZE * 0.5))) {
    let e = 0.125;
    let rl = ripple(i.world.xz - vec2f(e, 0.0)).r;
    let rr = ripple(i.world.xz + vec2f(e, 0.0)).r;
    let rd = ripple(i.world.xz - vec2f(0.0, e)).r;
    let ru = ripple(i.world.xz + vec2f(0.0, e)).r;
    slope += vec2f(rr - rl, ru - rd) / (2.0 * e);
  }

  // capillary micro-detail
  let micro = min(1.0,i.config.x) * (1.0 - ss(4.0, 30.0, dist));
  if (micro > 0.0) {
    let mp = i.world.xz * 5.0 + vec2f(time * 0.9, time * 0.6);
    let n0 = vnoise(mp);
    slope += vec2f(vnoise(mp + vec2f(0.3, 0.0)) - n0, vnoise(mp + vec2f(0.0, 0.3)) - n0) * 0.22 * micro;
  }
  let N = normalize(vec3f(-slope.x, 1.0, -slope.y));
  // geometric specular anti-aliasing: widen the sun lobe where normals vary inside a pixel
  let ndx = dpdx(N);
  let ndy = dpdy(N);
  let variance = min(0.25 * (dot(ndx, ndx) + dot(ndy, ndy)), 0.02);

  // foam coverage
  let f0 = textureSample(t_disp, s_repeat, i.q / CASCADE.x, 0).a;
  let f1 = textureSample(t_disp, s_repeat, i.q / CASCADE.y, 1).a;
  let f2 = textureSample(t_disp, s_repeat, i.q / CASCADE.z, 2).a;
  // Compression and impacts produce foam. Absolute height would mark every trough.
  let drift=G.flow[i.volume];
  let advected=i.world.xz-(drift.xy+drift.zw*0.065)*time;
  let shear=vec2f(vnoise(advected*0.42+time*0.041),vnoise(advected.yx*0.29-time*0.053))-0.5;
  let fuv=advected+shear*0.75+slope*0.21;
  let breaking=ss(0.12,0.78,f0*0.56+f1*0.52+f2*0.27*detail);
  let slip=ss(0.16,0.58,length(slope))*ss(0.008,0.12,i.crest);
  let cover=clamp(((breaking*0.44+slip*0.23)*i.config.x+min(1.,rip.b)*0.89)*i.config.y,0.,0.92);
  let ta = textureSample(t_foam, s_repeat, fuv * 0.11 + vec2f(time * 0.004, 0.0));
  let tb = textureSample(t_foam, s_repeat, mat2x2f(0.8,0.6,-0.6,0.8)*fuv * 0.37 - vec2f(0.0, time * 0.012));
  let pattern = ta.r * 0.45 + tb.r * 0.3 + ta.g * 0.25 + (tb.g - 0.5) * 0.3;
  let foam = ss(0.95 - cover, 1.28 - cover, pattern + cover * 0.28) * ss(0.02, 0.2, cover);
  let foam_detail = 0.75 + 0.35 * tb.b;

  let suv = i.pos.xy / vec2f(textureDimensions(t_scene));
  let sun_up = ss(-0.02, 0.15, sun_dir.y);
  let amb = vec3f(0.25,0.34,0.42)*daylight;

  if (front) {
    let NdV = max(dot(N, V_), 0.0);
    let rough = mix(0.06, 0.32, ss(10.0, 1500.0, dist))+0.42*optics.y;
    let F = 0.02 + 0.98 * pow(1.0 - max(NdV, rough * 0.7), 5.0);
    var R = reflect(-V_, N);
    R.y = abs(R.y) * 0.95 + 0.02 + rough * 0.12;
    R = normalize(R);
    var refl = sky_color(R, 0.0);
    // March in metres, using the opaque pass as the hit buffer. Fade out at the viewport edges.
    if optics.z>0. && optics.y<0.8 && dist<70. {
      for(var step=1;step<=10;step++){
        let travel=0.12*f32(step*step);
        let probe=i.world+R*travel;
        let clip=G.vp*vec4f(probe/METRES,1.);
        if clip.w<=0. {break;}
        let uv=clip.xy/clip.w*vec2f(0.5,-0.5)+0.5;
        let edge=min(uv,1.-uv);
        if min(edge.x,edge.y)<0.0 {break;}
        let surface_hit=behind_at(uv)*METRES;
        let delta=distance(cam_pos,probe)-distance(cam_pos,surface_hit);
        if delta>=0. && delta<0.1+0.22*travel && surface_hit.y>i.world.y+0.02 {
          let fade=ss(0.,0.09,min(edge.x,edge.y))*(1.-optics.y);
          refl=mix(refl,textureSampleLevel(t_scene,s_clamp,uv,0.).rgb,fade);
          break;
        }
      }
    }

    // refraction with absorption
    var ruv = suv + vec2f(N.x, -N.z) * 0.045 / max(1.0, dist * 0.12);
    var hit=behind_at(ruv)*METRES;
    if hit.y>i.world.y+0.05 || distance(cam_pos,hit)<dist {
      ruv=suv; hit=behind_at(suv)*METRES;
    }
    let thick=min(distance(i.world,hit),80.0);
    let behind=textureSampleLevel(t_scene,s_clamp,ruv,0.0).rgb;
    let trans = exp(-thick * vec3f(0.38, 0.11, 0.075) / clarity);
    let body = (0.32*tint.rgb*tint.rgb+vec3f(0.002,0.007,0.008)) * (0.5 + 0.9 * max(dot(N, sun_dir), 0.0) * sun_up + 0.3) * daylight;
    var refr = behind * trans + body * (1.0 - trans);

    // subsurface scattering in wave crests
    let sun_h = normalize(vec3f(sun_dir.x, 0.0001, sun_dir.z));
    let crest = clamp(i.crest * 0.55 + 0.25, 0.0, 1.6);
    let back = pow(max(dot(-V_, normalize(sun_h + vec3f(0.0, 0.15, 0.0))), 0.0), 3.0);
    let steep = clamp(length(slope) * 1.4, 0.0, 1.0);
    let sss = vec3f(0.015, 0.22, 0.17) * crest * (back * 1.3 * (0.3 + steep) + NdV * NdV * 0.12) * (sun_col * sun_up + 0.15);
    refr += sss * daylight;

    var col = mix(refr, refl, mix(F,1.,optics.x)*optics.z);

    // sun glitter (GGX)
    let H = normalize(V_ + sun_dir);
    let NdH = max(dot(N, H), 0.0);
    var a2 = pow(max(rough * rough, 0.006), 2.0);
    a2 = max(a2, 0.00025) + variance * 0.25;
    let den = NdH * NdH * (a2 - 1.0) + 1.0;
    let spec = a2 / (3.14159 * den * den);
    let Fs = 0.02 + 0.98 * pow(1.0 - max(dot(V_, H), 0.0), 5.0);
    col += sun_col * min(spec * Fs / (4.0 * max(NdV, 0.2)), 60.0) * sun_up;

    // foam shading + soft milky water around it
    let foam_col = (amb * 1.25 + sun_col * (0.25 + 0.6 * max(dot(N, sun_dir), 0.0)) * sun_up) * foam_detail * 0.8;
    col += vec3f(0.02, 0.11, 0.11) * ss(0.05, 0.8, cover) * (0.3 + daylight * 0.7) * (1.0 - foam);
    col = mix(col, foam_col, foam * 0.95);

    // soft edge against objects
    col = mix(behind, col, clamp(thick * 9.0 + foam, 0.0, 1.0));
    let shore = (1.0 - ss(0.02, 0.35, thick)) * ss(0.35, 0.7, tb.r + tb.g * 0.4);
    col = mix(col, foam_col, shore * 0.7 * min(1.,i.config.y));

    let hz = normalize(vec3f(-V_.x, 0.008, -V_.z));
    col = mix(col, sky_color(hz, 0.0), 1.0 - exp(-dist * dist * 0.00000009));
    return vec4f(mix(behind,col,saturate(tint.a*1.54)), 1.0);
  }
  // seen from below: Snell's window + total internal reflection
  let I = -V_;
  let Nd = -N;
  let T = refract(I, Nd, 1.333);
  let R = reflect(I, Nd);
  let refl_col = water_fog_color(normalize(vec3f(R.x, -abs(R.y), R.z)), 1.0) * 1.15;
  var col = refl_col;
  if (dot(T, T) > 0.0) {
    let cos_t = max(dot(T, N), 0.0);
    let F = 0.02 + 0.98 * pow(max(1.0 - cos_t, 0.0), 5.0);
    let refracted_uv=clamp(suv+N.xz*0.035,vec2f(0.),vec2f(1.));
    let outside=textureSampleLevel(t_scene,s_clamp,refracted_uv,0.).rgb;
    let sky=mix(outside,sky_color(normalize(vec3f(T.x,abs(T.y),T.z)),0.5),0.18)*vec3f(0.65,0.9,1.);
    col = mix(sky, refl_col, F);
  }
  let sun_in = refract(-sun_dir, vec3f(0.0, 1.0, 0.0), 0.75);
  col += sun_col * pow(max(dot(I, -sun_in), 0.0), 180.0) * 2.5 * sun_up * max(N.y, 0.0);
  let foam_col = (amb * 0.5 + sun_col * 0.35 * sun_up) * vec3f(0.6, 0.85, 0.9) * foam_detail;
  col = mix(col, foam_col, foam * 0.8);
  return vec4f(col, 1.0);
}
