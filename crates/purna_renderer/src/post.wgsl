@group(0) @binding(0) var scene: texture_2d<f32>;
struct Effects {
    // intensity, threshold, sample step
    bloom: vec4f,
    // brightness, contrast, saturation, blur step
    color: vec4f,
    tint: vec4f,
    // sun uv, intensity, spread
    rays: vec4f,
    // focus distance, in-focus radius, near intensity, far intensity
    focus: vec4f,
}
@group(0) @binding(2) var depth_map: texture_depth_2d;
// Camera planes of `Camera::matrix`: near 0.075, far 5000.
fn view_depth(p:vec2i) -> f32 {
    let d=textureLoad(depth_map,p,0);
    return 0.075*5000./max(5000.-d*(5000.-0.075),0.0001);
}
@group(0) @binding(1) var<uniform> fx: Effects;
struct Screen {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) mode: u32,
}
@vertex fn vertex(@builtin(vertex_index) i:u32, @builtin(instance_index) mode:u32) -> Screen {
    let corner=vec2f(f32((i<<1u)&2u), f32(i&2u));
    return Screen(vec4f(corner*2.-1.,0.,1.),mode);
}
fn sample_color(p:vec2i) -> vec3f {
    let hi=vec2i(textureDimensions(scene))-1;
    return textureLoad(scene,clamp(p,vec2i(0),hi),0).rgb;
}
// Darkens creases. Inverse depth is linear across a plane, so flat surfaces at any angle
// compare equal to the mean of two opposite neighbours and stay untouched.
fn occlusion_at(p:vec2i) -> f32 {
    if textureLoad(depth_map,p,0)>=1. { return 0.; }
    let hi=vec2i(textureDimensions(scene))-1;
    let here=view_depth(p);
    let reach=clamp(f32(hi.y)*0.6/here,3.,32.);
    var sum=0.;
    for(var i=0;i<8;i++) {
        let angle=f32(i)*0.392699;
        let offset=vec2i(round(vec2f(cos(angle),sin(angle))*reach*(0.4+0.2*f32(i%4))));
        let a=view_depth(clamp(p+offset,vec2i(0),hi));
        let b=view_depth(clamp(p-offset,vec2i(0),hi));
        let flat_depth=2.*a*b/(a+b);
        let inside=here-flat_depth;
        sum+=smoothstep(0.02,0.35,inside)*(1.-smoothstep(1.5,4.,inside));
    }
    return clamp(sum/8.*1.4,0.,0.65);
}
@fragment fn fragment(input:Screen) -> @location(0) vec4f {
    let p=vec2i(input.position.xy);
    var c=sample_color(p);
    if (input.mode & 4u)!=0u && fx.color.w>0. {
        var sum=vec3f(0.);
        for(var y=-2;y<=2;y++) {
            for(var x=-2;x<=2;x++) {
                let weight=f32((3-abs(x))*(3-abs(y)))/81.;
                sum+=sample_color(p+vec2i(vec2f(f32(x),f32(y))*fx.color.w))*weight;
            }
        }
        c=sum;
    }
    // Bound in every mode so the automatic layout keeps binding 2.
    let distance_here=view_depth(p);
    if (input.mode & 4u)!=0u && (fx.focus.z>0. || fx.focus.w>0.) {
        let away=abs(distance_here-fx.focus.x)-fx.focus.y;
        let strength=select(fx.focus.w,fx.focus.z,distance_here<fx.focus.x);
        let amount=saturate(away/max(fx.focus.y,1.))*strength;
        if amount>0.01 {
            var sum=vec3f(0.);
            for(var y=-2;y<=2;y++) {
                for(var x=-2;x<=2;x++) {
                    let weight=f32((3-abs(x))*(3-abs(y)))/81.;
                    sum+=sample_color(p+vec2i(vec2f(f32(x),f32(y))*amount*5.))*weight;
                }
            }
            c=sum;
        }
    }
    if (input.mode & 8u)!=0u {
        c*=1.-occlusion_at(p);
    }
    if (input.mode & 1u)!=0u {
        var halo=vec3f(0.);
        for(var y=-2;y<=2;y++) {
            for(var x=-2;x<=2;x++) {
                let weight=f32((3-abs(x))*(3-abs(y)))/81.;
                let rgb=sample_color(p+vec2i(x,y)*3);
                halo+=rgb*weight*smoothstep(.65,.96,max(rgb.r,max(rgb.g,rgb.b)));
            }
        }
        c+=halo*.24;
    }
    if (input.mode & 2u)!=0u {
        let luma=dot(c,vec3f(.2126,.7152,.0722));
        c=(mix(vec3f(luma),c,1.08)-.18)*1.04+.18;
    }
    if (input.mode & 4u)!=0u {
        if fx.bloom.x>0. {
            var halo=vec3f(0.);
            for(var y=-3;y<=3;y++) {
                for(var x=-3;x<=3;x++) {
                    let weight=f32((4-abs(x))*(4-abs(y)))/256.;
                    let rgb=sample_color(p+vec2i(vec2f(f32(x),f32(y))*fx.bloom.z));
                    halo+=rgb*weight*smoothstep(fx.bloom.y,fx.bloom.y+0.25,max(rgb.r,max(rgb.g,rgb.b)));
                }
            }
            c+=halo*fx.bloom.x;
        }
        if fx.rays.z>0. {
            let size=vec2f(textureDimensions(scene));
            let start=input.position.xy/size;
            let delta=(fx.rays.xy-start)*(fx.rays.w/32.);
            var shaft=0.;
            for(var i=1;i<=32;i++) {
                let uv=start+delta*f32(i);
                // Only bright pixels close to the sun cast rays.
                let weight=1.-smoothstep(0.,0.3,distance(uv*size/size.y,fx.rays.xy*size/size.y));
                let rgb=sample_color(vec2i(uv*size));
                shaft+=smoothstep(0.7,1.,dot(rgb,vec3f(.2126,.7152,.0722)))*weight*(1.-f32(i)/33.);
            }
            c+=vec3f(1.,0.93,0.8)*shaft*(fx.rays.z/8.);
        }
        let luma=dot(c,vec3f(.2126,.7152,.0722));
        c=mix(vec3f(luma),c,1.+fx.color.z);
        c=((c-.18)*(1.+fx.color.y)+.18+fx.color.x)*fx.tint.rgb;
    }
    return vec4f(saturate(c),1.);
}
