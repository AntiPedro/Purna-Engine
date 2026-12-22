@group(0) @binding(0) var scene: texture_2d<f32>;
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
    return vec4f(saturate(c),1.);
}
