@group(0) @binding(0) var scene: texture_2d<f32>;
struct Effects {
    // intensity, threshold, sample step
    bloom: vec4f,
    // brightness, contrast, saturation, blur step
    color: vec4f,
    tint: vec4f,
    // sun uv, intensity, spread
    rays: vec4f,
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
