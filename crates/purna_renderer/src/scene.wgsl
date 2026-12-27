// Adapted from yuxbie/engine (Sentez Engine), owner's permission
@group(0) @binding(4) var atlas:texture_2d_array<f32>;
@group(0) @binding(5) var repeat_uv:sampler;
struct Light { pos:vec4f, tint:vec4f, cone:vec4f }
@group(0) @binding(3) var<uniform> cascade:mat4x4f;
struct Reflector { inverse_model:mat4x4f, tint_shape:vec4f }
struct Scene { vp:mat4x4f, inv:mat4x4f, eye:vec4f, light:vec4f, light_vp:array<mat4x4f,4>, lights:array<Light,8>, ambient:vec4f, fog_color:vec4f, fog:vec4f, horizon:vec4f, zenith:vec4f, cloud_color:vec4f, cloud:vec4f, reflection:vec4f, indirect:vec4f, reflectors:array<Reflector,32> }
@group(0) @binding(0) var<uniform> s:Scene;
@group(0) @binding(1) var shadow_map:texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler:sampler_comparison;
struct ObjectData { model:mat4x4f, normal:mat4x4f, tint:vec4f, material:vec4f }
@group(1) @binding(0) var<storage,read> objects:array<ObjectData>;
struct Input { @location(0) p:vec3f,@location(1) n:vec3f,@location(2) uv:vec2f,@location(3) color:vec4f,@location(4) extra:vec4u,@builtin(instance_index) slot:u32 }
@group(2) @binding(0) var user_maps:texture_2d_array<f32>;
@group(2) @binding(1) var user_sampler:sampler;
// Materials whose maps do not fit in the vertex data; mirrors `Record` in textures.rs.
struct MaterialRecord { layers:vec4u, factors:vec4f, emissive:vec4f, uv:array<vec4f,10> }
struct MaterialTable { resident:vec4u, records:array<MaterialRecord> }
@group(2) @binding(2) var<storage,read> table:MaterialTable;
fn available(layer:u32)->bool {
    let slot=max(layer,1u)-1u;
    return layer>0u && (table.resident[slot/32u] & (1u<<(slot%32u)))!=0u;
}
struct Coords { at:vec2f, du:vec2f, dv:vec2f }
fn record_coords(id:u32,map:u32,c:Coords)->Coords {
    let a=table.records[id].uv[map*2u];
    let b=table.records[id].uv[map*2u+1u];
    return Coords(vec2f(dot(a.xy,c.at),dot(b.xy,c.at))+vec2f(a.z,b.z),
                  vec2f(dot(a.xy,c.du),dot(b.xy,c.du)),
                  vec2f(dot(a.xy,c.dv),dot(b.xy,c.dv)));
}
fn user_sample(layer:u32,c:Coords)->vec4f {
    return textureSampleGrad(user_maps,user_sampler,c.at,i32(layer)-1,c.du,c.dv);
}
@vertex fn shadow_vertex(i:Input)->@builtin(position) vec4f {return cascade*(objects[i.slot].model*vec4f(i.p,1.));}
struct Out { @builtin(position) pos:vec4f, @location(0) world:vec3f, @location(1) normal:vec3f, @location(2) tint:vec4f, @location(3) @interpolate(flat) material:f32, @location(4) uv:vec2f, @location(5) color:vec4f, @location(6) @interpolate(flat) extra:vec4u, @location(7) @interpolate(flat) mirror:vec2f }
@vertex fn vertex(i:Input)->Out {
 let obj=objects[i.slot];var p=obj.model*vec4f(i.p,1.);
 if obj.material.x>99. {
    let params=obj.normal[3];
    let clock=s.cloud_color.w;
    let t=(abs(clock)-1.)*params.y;
    var n=normalize((obj.normal*vec4f(i.n,0.)).xyz);
    if i.extra.x==1u {
        return Out(s.vp*p,p.xyz,i.n,obj.tint,102.,i.uv,vec4f(i.color.r,params.z,0.,0.),i.extra,params.xy);
    }
    let detailed=clock<0. && params.w>0.5;
    var crest=0.;
    if i.n.y>0.9 && !detailed {
        let h=obj.normal[0].w;
        let ka=vec2f(cos(h),sin(h))*0.226;
        let kb=vec2f(cos(h+0.43),sin(h+0.43))*0.337;
        let kc=vec2f(cos(h-0.51),sin(h-0.51))*0.472;
        let a=dot(p.xz,ka)-t*2.11-0.7;
        let b=dot(p.xz,kb)-t*2.71-2.4;
        let c=dot(p.xz,kc)-t*3.27-4.2;
        let rim=0.5-max(abs(i.p.x),abs(i.p.z));
        let gain=params.x*smoothstep(0.,0.06,rim);
        let limit=length(obj.model[1].xyz)*0.42;
        crest=clamp(gain*(0.251*sin(a)+0.166*sin(b)+0.119*sin(c)),-limit,limit);
        p.y+=crest;
        let slope=gain*(ka*0.251*cos(a)+kb*0.166*cos(b)+kc*0.119*cos(c));
        n=normalize(n-vec3f(slope.x,0.,slope.y));
    }
    return Out(s.vp*p,p.xyz,n,obj.tint,select(100.,101.,detailed),vec2f(i.p.y+0.5,i.n.y),vec4f(crest,params.z,0.,0.),i.extra,params.xy);
 }
 if obj.tint.a<0. {return Out(p,(s.inv*p).xyz,i.n,obj.tint,obj.material.x,i.uv,i.color,i.extra,vec2f(0.));}
 return Out(s.vp*p,p.xyz,normalize((obj.normal*vec4f(i.n,0.)).xyz),obj.tint,obj.material.x,i.uv,i.color,i.extra,obj.normal[3].xy);
}
fn occlusion(world:vec3f,n:vec3f,level:i32)->f32 {
 let light_pos=(s.light_vp[level]*vec4f(world+n*(0.018*exp2(f32(level))),1.)).xyz;
 let uv=light_pos.xy*vec2f(0.5,-0.5)+0.5;
 let radius=s.ambient.w*(0.45+0.12*f32(level))/2048.;
 let depth=light_pos.z-0.000015;
 // Low quality: one hardware-filtered tap instead of nine.
 if (u32(s.reflection.w)&1u)!=0u {
    let lit=textureSampleCompareLevel(shadow_map,shadow_sampler,uv,level,depth);
    return mix(lit,1.,smoothstep(0.9,1.,max(abs(light_pos.x),abs(light_pos.y))));
 }
 var value=0.;
 for(var j=0;j<9;j++){
    let offset=vec2f(f32(j%3)-1.,f32(j/3)-1.)*radius;
    value+=textureSampleCompareLevel(shadow_map,shadow_sampler,uv+offset,level,depth);
 }
 return mix(value/9.,1.,smoothstep(0.9,1.,max(abs(light_pos.x),abs(light_pos.y))));
}
// fog = (start, end, atmosphere density, 0). An Atmosphere replaces the linear Lighting fog.
fn fog_amount(dist:f32)->f32 {
    if s.fog.z>=0. { return 1.-exp(-dist*s.fog.z*0.006); }
    return saturate((dist-s.fog.x)/max(s.fog.y-s.fog.x,0.001));
}
fn linear(c:vec3f)->vec3f {return select(pow((c+0.055)/1.055,vec3f(2.4)),c/12.92,c<=vec3f(0.04045));}
fn aces(x:vec3f)->vec3f {return saturate((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14));}
fn tone_map(color:vec3f)->vec3f{
    let x=max(color,vec3f(0.))*s.cloud.w;
    if s.cloud.z==1. {return x/(1.+x);}
    if s.cloud.z==2. {return saturate(x);}
    return aces(x);
}
fn hash(p:vec2f)->f32 {let v=fract(vec3f(p.xyx)*0.1031);let w=v+dot(v,v.yzx+33.33);return fract((w.x+w.y)*w.z);}
fn noise(p:vec2f)->f32 {let i=floor(p);let t=smoothstep(vec2f(0.),vec2f(1.),fract(p));return mix(mix(hash(i),hash(i+vec2f(1.,0.)),t.x),mix(hash(i+vec2f(0.,1.)),hash(i+1.),t.x),t.y);}
fn sky_light(ray:vec3f)->vec3f {
    let sun=normalize(s.light.xyz);
    let sky=mix(s.horizon.rgb,s.zenith.rgb,pow(saturate(ray.y),0.78));
    let p=ray.xz*2.4/max(0.05,ray.y);
    let clouds=smoothstep(s.cloud.x,s.cloud.x+0.39,noise(p)*0.55+noise(2.4*p)*0.3+noise(6.*p)*0.15)*smoothstep(0.,0.15,ray.y);
    let star_cell=floor(ray.xz/(max(ray.y,0.)+0.35)*240.);
    let stars=select(0.,1.,hash(star_cell)>1.-s.horizon.w*0.004)*smoothstep(0.02,0.25,ray.y)*(1.-clouds);
    let disc=select(0.,smoothstep(s.zenith.w,s.zenith.w+(1.-s.zenith.w)*0.4,dot(ray,sun)),s.zenith.w<1.);
    let clear=linear(mix(mix(mix(sky,s.cloud_color.rgb,clouds*s.cloud.y),vec3f(1.),disc),vec3f(1.),stars));
    return mix(clear,linear(s.fog_color.rgb),fog_amount(600./(1.+10.*max(ray.y,0.))));
}
fn lamps_at(pos:vec3f,n:vec3f)->vec3f {
    var radiance=vec3f(0.);
    for(var j=0;j<8;j++){
        let lamp=s.lights[j];if lamp.pos.w<=0. { break; }
        let delta=lamp.pos.xyz-pos;let len=max(0.001,length(delta));let l=delta/len;
        let cone=smoothstep(lamp.cone.w,lamp.cone.w+0.05,dot(lamp.cone.xyz,-l));
        let fall=saturate(1.-len/lamp.pos.w);
        radiance+=lamp.tint.rgb*lamp.tint.a*fall*fall*cone*max(dot(n,l),0.);
    }
    return radiance;
}
// One reflected ray per polished surface. Work in object space so rotated
// parts and non-uniformly scaled spheres retain their silhouettes.
fn trace_light(pos:vec3f,dir:vec3f,blur:f32,bounce:bool)->vec3f {
    let sky=sky_light(dir);
    let environment=mix(s.ambient.rgb*0.42,sky,smoothstep(-0.35,0.05,dir.y));
    var best=32u;
    var normal=vec3f(0.);
    var nearest=select(1e6,s.indirect.y,bounce);
    for(var j=0u;j<u32(s.reflection.x);j++){
        let item=s.reflectors[j];
        let origin=(item.inverse_model*vec4f(pos,1.)).xyz;
        let ray=(item.inverse_model*vec4f(dir,0.)).xyz;
        var hit=-1.;
        let shape=u32(item.tint_shape.w)&3u;
        var local=vec3f(0.);
        if shape==2u {
            let a=dot(ray.xz,ray.xz);
            let b=dot(origin.xz,ray.xz);
            let disc=b*b-a*(dot(origin.xz,origin.xz)-0.25);
            if a>1e-12 && disc>=0. {
                let t=(-b-sqrt(disc))/a;
                let h=origin+ray*t;
                if abs(h.y)<=0.5 {hit=t;local=vec3f(h.x,0.,h.z);}
            }
            if abs(ray.y)>1e-8 {
                let side=-sign(ray.y);
                let t=(side*0.5-origin.y)/ray.y;
                let h=origin.xz+ray.xz*t;
                if t>0. && dot(h,h)<=0.25 && (hit<0. || t<hit) {hit=t;local=vec3f(0.,side,0.);}
            }
        }else if shape==1u {
            let a=max(dot(ray,ray),1e-12);
            let b=dot(origin,ray);
            let disc=b*b-a*(dot(origin,origin)-0.25);
            if disc>=0. { hit=(-b-sqrt(disc))/a;local=origin+ray*hit; }
        }else{
            let inv=select(vec3f(-1.),vec3f(1.),ray>=vec3f(0.))/max(abs(ray),vec3f(1e-8));
            let a=(-0.5-origin)*inv;
            let b=(0.5-origin)*inv;
            let near=min(a,b);
            let far=max(a,b);
            let entry=max(near.x,max(near.y,near.z));
            if entry<=min(far.x,min(far.y,far.z)){
                hit=entry;
                local=select(vec3f(0.),-sign(ray),near==vec3f(entry));
            }
        }
        if hit>0.001 && hit<nearest {
            nearest=hit;
            best=j;
            normal=local;
        }
    }
    if best==32u {return select(environment,vec3f(0.),bounce);}
    let obj=s.reflectors[best];
    let n=normalize((transpose(obj.inverse_model)*vec4f(normal,0.)).xyz);
    let at=pos+dir*nearest;
    let range=distance(at,s.eye.xyz);
    let level=i32(range>18.)+i32(range>46.)+i32(range>105.);
    let diffuse=max(dot(n,normalize(s.light.xyz)),0.)*s.light.w*occlusion(at,n,level);
    let light=s.ambient.rgb+vec3f(0.12+0.07*n.y+0.64*diffuse)+lamps_at(pos+dir*nearest,n);
    let surface=linear(obj.tint_shape.rgb)*select(light,vec3f(2.5),obj.tint_shape.w>=4.);
    if bounce {
        return surface*(0.24*max(dot(n,-dir),0.)*(1.-smoothstep(0.,s.indirect.y,nearest)));
    }
    return mix(mix(surface,linear(s.fog_color.rgb),fog_amount(nearest)),environment,blur*blur);
}
fn reflected_light(pos:vec3f,dir:vec3f,blur:f32)->vec3f {
    return trace_light(pos,dir,blur,false);
}
@fragment fn fragment(v:Out)->@location(0) vec4f {
    let sun=normalize(s.light.xyz);
    let ray=normalize(v.world-s.eye.xyz*(s.inv*vec4f(0.,0.,1.,1.)).w);
    let plane_t=-s.eye.y/min(ray.y,-0.0001);
    let plane=s.eye.xyz+ray*plane_t;
    let grid_pos=select(v.world,plane,v.tint.a<0.);
    let uv=grid_pos.xz*0.5;
    let width=max(fwidth(uv),vec2f(0.0001));
    let line=abs(fract(uv+0.5)-0.5)/width;
    let mask=(1.-smoothstep(0.,0.8,min(line.x,line.y)))*(1.-smoothstep(24.,85.,distance(grid_pos,s.eye.xyz)))*s.eye.w;
    let footprint=max(length(dpdx(v.world)),length(dpdy(v.world)));
    let dx=dpdx(v.world)/8.;
    let dy=dpdy(v.world)/8.;
    // Derivatives must be taken in uniform control flow.
    let du=dpdx(v.uv);
    let dv=dpdy(v.uv);
    if v.tint.a<0. {
        let grid=select(0.,mask,ray.y<0. && plane_t>0.);
        return vec4f(saturate(sky_light(ray)*s.cloud.w)*(1.-0.05*grid),1.);
    }
    // Instant edit preview, without FFT pipelines, depth copies or a generated foam map.
    if v.material>99. {
        let t=(abs(s.cloud_color.w)-1.)*v.mirror.y;
        // FFT replaces only the lid. Keep the sides and bed at the same depth as the physics volume.
        let view=normalize(s.eye.xyz-v.world);
        if v.material>101.5 {
            let speed=length(v.uv);
            let drift=v.uv/max(1.,speed);
            let q=v.world.xz*1.45-drift*t*1.7;
            let ripple=vec2f(sin(q.x+sin(q.y+t)),cos(q.y+cos(q.x-t*0.7)));
            let normal=normalize(v.normal+vec3f(ripple.x,0.,ripple.y)*min(0.12,v.mirror.x*0.38));
            let reflected=reflect(-view,normal);
            let fresnel=pow(1.-saturate(abs(dot(normal,view))),4.);
            let env=sky_light(normalize(vec3f(reflected.x,abs(reflected.y),reflected.z)));
            let white=max(v.color.x,smoothstep(0.6,3.5,speed))*smoothstep(0.42,0.8,noise(q*1.63))*v.color.y;
            let spec=pow(saturate(dot(normal,normalize(view+sun))),84.);
            let col=mix(linear(v.tint.rgb),env,0.17+0.7*fresnel)+vec3f(spec*0.6);
            return vec4f(mix(col,vec3f(0.82,0.95,1.),saturate(white)),saturate(v.tint.a+fresnel*0.3));
        }
        if v.uv.y<0.9 {
            if dot(view,v.normal)<0. {discard;}
            let depth=clamp(1.-v.uv.x,0.,1.);
            let time=abs(t);
            let band=sin(dot(v.world.xz,vec2f(1.8,1.2))+0.8*time)*0.012;
            let deep=linear(v.tint.rgb)*vec3f(0.24,0.44,0.64);
            let shallow=mix(linear(v.tint.rgb),vec3f(0.05,0.55,0.60),0.45);
            let edge=1.-smoothstep(0.,max(0.008,footprint*0.18),depth);
            let color=mix(shallow,deep,smoothstep(0.,1.,depth))+vec3f(band+0.12*edge);
            return vec4f(max(color,vec3f(0.)),saturate(v.tint.a*(0.65+0.55*depth)+0.15*edge));
        }
        if v.material>100.5 { discard; }
        let wave=vec2f(sin(dot(v.world.xz,vec2f(0.9,0.43))+t*1.6),
                       cos(dot(v.world.xz,vec2f(-0.58,1.28))-t*1.2));
        let normal=normalize(v.normal+vec3f(wave.x,0.,wave.y)*0.065*min(v.mirror.x,1.));
        let fresnel=pow(1.-saturate(dot(normal,view)),4.);
        let spec=pow(saturate(dot(normal,normalize(view+sun))),96.);
        let reflected=reflect(-view,normal);
        let env=sky_light(normalize(vec3f(reflected.x,abs(reflected.y),reflected.z)));
        let tint=mix(linear(v.tint.rgb),env,0.12+0.72*fresnel);
        let foam=saturate((v.color.x-0.52)*v.color.y)*smoothstep(0.53,0.86,noise(v.world.xz*3.+t*0.2));
        return vec4f(mix(tint+vec3f(0.68*spec),vec3f(0.8,0.95,1.),foam),saturate(v.tint.a+fresnel*0.3));
    }
    let face=normalize(v.normal);
    let axis=select(vec3f(0.,1.,0.),vec3f(0.,0.,1.),abs(face.y)>0.7);
    let tangent=normalize(cross(axis,face));
    let bitangent=cross(face,tangent);
    let material_uv=vec2f(dot(v.world,tangent),dot(v.world,bitangent))/8.;
    let layer=i32(v.material)*2;
    var base:vec4f;
    var surface:vec4f;
    // Plastic, Glass and Neon have a single value across each atlas slice.
    if layer==0 || layer==10 || layer==12 {
        base=textureLoad(atlas,vec2i(0),layer,0);
        surface=textureLoad(atlas,vec2i(0),layer+1,0);
    } else {
        let gx=vec2f(dot(dx,tangent),dot(dx,bitangent));
        let gy=vec2f(dot(dy,tangent),dot(dy,bitangent));
        base=textureSampleGrad(atlas,repeat_uv,material_uv,layer,gx,gy);
        surface=textureSampleGrad(atlas,repeat_uv,material_uv,layer+1,gx,gy);
    }
    let bits=v.extra.x|(v.extra.y<<8u)|(v.extra.z<<16u)|(v.extra.w<<24u);
    let mapped=(bits&0x80000000u)!=0u;
    let recorded=(bits&0xc0000000u)==0x40000000u;
    let id=bits&0x3fffffffu;
    let flags=select(v.extra.w,1u,mapped||recorded);
    var color_layer=select(v.extra.x,bits&127u,mapped);
    let stored=Coords(v.uv,du,dv);
    var color_at=stored;
    var ambient_occlusion=1.;
    var emission=vec3f(0.);
    var shading_normal=face;
    let own=(flags&1u)!=0u;
    var alpha=v.tint.a;
    var texel=vec3f(1.);
    if own {
        base=vec4f(1.,1.,1.,f32(v.extra.z)/255.);
        surface=vec4f(0.5,0.5,1.,f32(v.extra.y)/255.);
        if mapped || recorded {
            var normal_layer=(bits>>7u)&127u;
            var mr_layer=(bits>>14u)&127u;
            var normal_scale=1.;
            var normal_at=stored;
            var mr_at=stored;
            if recorded {
                let layers=table.records[id].layers;
                let factors=table.records[id].factors;
                color_layer=layers.x;
                normal_layer=layers.y;
                mr_layer=layers.z;
                surface.a=factors.x;
                base.a=factors.y;
                normal_scale=factors.z;
                color_at=record_coords(id,0u,stored);
                normal_at=record_coords(id,1u,stored);
                mr_at=record_coords(id,2u,stored);
                emission=table.records[id].emissive.rgb;
                let glow_layer=u32(table.records[id].emissive.w);
                if available(glow_layer) { emission*=user_sample(glow_layer,record_coords(id,3u,stored)).rgb; }
                if available(layers.w) {
                    let shade=user_sample(layers.w,record_coords(id,4u,stored)).r;
                    ambient_occlusion=mix(1.,shade,factors.w);
                }
            } else {
                base.a=f32((bits>>26u)&31u)/31.;
                surface.a=f32((bits>>21u)&31u)/31.;
            }
            if available(mr_layer) {
                let mr=user_sample(mr_layer,mr_at);
                base.a*=mr.g;
                surface.a*=mr.b;
            }
            // The tangent frame follows the coordinates the normal map is read with.
            let nu=normal_at.du;
            let nv=normal_at.dv;
            let det=nu.x*nv.y-nu.y*nv.x;
            if available(normal_layer) && abs(det)>1e-12 {
                var tn=user_sample(normal_layer,normal_at).xyz*2.-1.;
                tn=vec3f(tn.xy*normal_scale,tn.z);
                let raw=(dx*nv.y-dy*nu.y)*sign(det);
                let t=raw-face*dot(face,raw);
                let b=(dy*nu.x-dx*nv.x)*sign(det);
                if dot(t,t)>1e-18 {
                    let axis=normalize(t);
                    let other=cross(face,axis);
                    shading_normal=normalize(axis*tn.x+other*sign(dot(other,b))*tn.y+face*max(0.001,tn.z));
                }
            }
        }
        if available(color_layer) {
            let sampled=user_sample(color_layer,color_at);
            if (flags&2u)!=0u {
                let decal=(flags&4u)!=0u;
                texel=mix(vec3f(1.),sampled.rgb*select(vec3f(1.),linear(v.color.rgb),decal),sampled.a*select(1.,v.color.a,decal));
            } else {
                texel=sampled.rgb;
                alpha*=sampled.a;
            }
        }
        if (flags&4u)==0u {alpha*=v.color.a;}
        if alpha<0.05 { discard; }
    }
    let bump=surface.xy*2.-1.;
    let n=normalize(shading_normal+0.55*(bump.x*tangent+bump.y*bitangent));
    let dist=distance(v.world,s.eye.xyz);
    let level=i32(dist>18.)+i32(dist>46.)+i32(dist>105.);
    var visibility=occlusion(v.world,n,level);
    if level<3 {
        let edge=array<f32,3>(18.,46.,105.)[level];
        let blend=smoothstep(edge*0.88,edge,dist);
        if blend>0. { visibility=mix(visibility,occlusion(v.world,n,level+1),blend); }
    }
    let diffuse=max(dot(n,sun),0.)*s.light.w*visibility;
    var albedo=linear(clamp(v.tint.rgb*base.rgb,vec3f(0.),vec3f(1.)));
    if own { albedo=linear(clamp(v.tint.rgb*select(v.color.rgb,vec3f(1.),(flags&4u)!=0u),vec3f(0.),vec3f(1.)))*texel; }
    let view_dir=normalize(s.eye.xyz-v.world);
    let gloss=max(dot(n,normalize(view_dir+sun)),0.);
    let metallic=surface.a;
    let roughness=clamp(base.a,0.08,1.);
    let a2=pow(roughness,4.);
    let ndv=max(dot(n,view_dir),0.001);
    let ndl=max(dot(n,sun),0.001);
    let k=(roughness+1.)*(roughness+1.)/8.;
    let d=a2/(3.141593*pow(gloss*gloss*(a2-1.)+1.,2.));
    let g=0.25/((ndv*(1.-k)+k)*(ndl*(1.-k)+k));
    let f0=mix(vec3f(0.04),albedo,metallic);
    let f=f0+(1.-f0)*pow(1.-saturate(dot(view_dir,normalize(view_dir+sun))),5.);
    var c=albedo*surface.b*ambient_occlusion*(s.ambient.xyz+0.12+0.07*n.y)+((1.-f)*(1.-metallic)*albedo*0.64+d*g*f)*diffuse;
    if (u32(s.reflection.w)&2u)!=0u {
        // One bounce, approximated: blue light from the sky above, warm light off the ground.
        let above=linear(s.zenith.rgb)*0.3;
        let below=linear(s.horizon.rgb)*vec3f(0.22,0.17,0.11)*s.light.w;
        // Short diffuse ray includes off-screen emissive and sunlit neighbours.
        let origin=v.world+face*0.003;
        var bounce=trace_light(origin,face,0.,true);
        let samples=u32(s.indirect.x);
        if samples>1u {
            let up=select(vec3f(0.,1.,0.),vec3f(1.,0.,0.),abs(face.y)>0.95);
            let tangent=normalize(cross(face,up));
            let bitangent=cross(face,tangent);
            for(var j=0u;j<samples-1u;j++){
                let theta=6.2831853*f32(j)/f32(samples-1u);
                let ray=normalize(face+tangent*cos(theta)+bitangent*sin(theta));
                bounce+=trace_light(origin,ray,0.,true);
            }
            bounce/=f32(samples);
        }
        c+=albedo*surface.b*ambient_occlusion*(1.-metallic)*(mix(below,above,n.y*0.5+0.5)+bounce)*s.indirect.z;
    }
    switch select(u32(v.material),0u,own) {
        case 1u: { c*=0.94+0.06*sin(25.*v.world.z+noise(v.world.xz)*8.); }
        case 2u: { c+=albedo*0.08; }
        case 3u,4u,7u: { c*=0.9+0.1*noise(v.world.xz*24.); }
        case 5u,8u: { c+=vec3f(0.35*pow(gloss,64.)*diffuse); }
        case 6u: { c=albedo*2.5; }
        default: {}
    }
    c+=albedo*lamps_at(v.world,n);
    if v.mirror.x>0. && s.reflection.y>0. {
        let direction=reflect(-view_dir,face);
        let origin=v.world+face*0.002;
        var env=reflected_light(origin,direction,v.mirror.y);
        // Deterministic disk samples keep the reflection stable as the camera moves.
        let count=u32(s.reflection.z);
        if count>1u && v.mirror.y>0.05 {
            let up=select(vec3f(0.,1.,0.),vec3f(1.,0.,0.),abs(direction.y)>0.95);
            let u=normalize(cross(direction,up));
            let w=cross(direction,u);
            let radius=0.32*v.mirror.y*v.mirror.y;
            var weight=1.;
            for(var i=1u;i<count;i++){
                let t=f32(i)/f32(count);
                let angle=2.399963*f32(i);
                let delta=(u*cos(angle)+w*sin(angle))*radius*sqrt(t);
                let sample_dir=normalize(direction+delta);
                if dot(sample_dir,face)>0. {
                    let contribution=1.-0.65*t;
                    env+=contribution*reflected_light(origin,sample_dir,v.mirror.y);
                    weight+=contribution;
                }
            }
            env/=weight;
        }
        let fresnel=pow(1.-saturate(dot(face,view_dir)),5.);
        let amount=saturate(v.mirror.x*(1.+fresnel)*s.reflection.y*(1.-0.75*v.mirror.y));
        // Conductors tint the reflected environment with their base colour.
        c=mix(c,env*mix(vec3f(1.),albedo,metallic),amount);
    }
    c+=emission;
    let grid=mask*select(0.,1.,n.y>0.99 && abs(v.world.y)<0.002);
    return vec4f(mix(tone_map(c*0.79)*(1.-0.018*grid),linear(s.fog_color.rgb),fog_amount(dist)),alpha);
}
