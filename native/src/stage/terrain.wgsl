// Java axes and camera-relative coordinates. Reversed Z keeps distant surfaces stable.
struct Lens {
    eye: vec4f,
    right: vec4f,
    up: vec4f,
    forward: vec4f,
    bounds: vec4f,
    sun: vec4f,
    cast_bounds: vec4f,
    cast_sun: vec4f,
};
@group(0) @binding(0) var<uniform> lens: Lens;
@group(1) @binding(0) var sheet: texture_2d<f32>;
@group(2) @binding(0) var shadow: texture_depth_2d;
@group(2) @binding(1) var cast_shadow: texture_depth_2d;
struct Surface {
    @builtin(position) clip: vec4f,
    @location(0) pos: vec3f,
    @location(1) tint: vec4f,
    @location(2) uv: vec2f,
    @location(3) @interpolate(flat) tile: vec4u,
    @location(4) @interpolate(flat) staged: u32,
    @location(5) @interpolate(flat) face_id: u32,
};
@vertex fn solid(@location(0) p: vec3f, @location(1) color: vec4f, @location(2) uv:vec2f, @location(3) tile:vec4u, @builtin(instance_index) item:u32, @builtin(vertex_index) vertex:u32) -> Surface {
    let v = p - lens.eye.xyz;
    let z = dot(v, lens.forward.xyz);
    let xy = vec2f(dot(v, lens.right.xyz)*lens.right.w, dot(v, lens.up.xyz)*lens.up.w);
    var clip = vec4f(xy, 0.045, z);
    if lens.eye.w > 0.5 {
        clip = vec4f(xy, 1.0 - z/8192.0, 1.0);
    }
    return Surface(clip,p,color,uv,tile,item,select(vertex/4u+1u,8388608u+vertex/3u,item==1u));
}
fn sunlight_uv(p: vec3f, bounds: vec4f, spread: vec2f) -> vec3f {
    let v = p - bounds.xyz;
    return vec3f((v.xz - v.y*lens.sun.zw)/spread, v.y/bounds.w);
}
// Surface codes 192 and 193 represent stained panes and water. Ordered coverage keeps
// the depth buffer and shadows usable without sorting translucent quads.
fn stained_pane(tint: f32, item: u32) -> bool {
    return item == 0u && abs(255. * tint - 192.5) < 0.75;
}
fn covered(alpha: f32, pixel: vec2f, stained: bool) -> bool {
    if !stained { return alpha >= 0.1; }
    let grid = array<u32,16>(0u,8u,2u,10u,12u,4u,14u,6u,3u,11u,1u,9u,15u,7u,13u,5u);
    let p = vec2u(pixel) % vec2u(4u);
    return alpha * 16. > f32(grid[p.y * 4u + p.x]) + 0.5;
}
struct ShadowPoint {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) tile: vec4u,
    @location(2) @interpolate(flat) pane: u32,
};
@vertex fn sun_vertex(@location(0) p: vec3f, @location(1) color: vec4f, @location(2) uv: vec2f, @location(3) tile: vec4u, @builtin(instance_index) item: u32) -> ShadowPoint {
    let q = sunlight_uv(p, select(lens.bounds,lens.cast_bounds,item==1u), select(lens.sun.xy,lens.cast_sun.xy,item==1u));
    return ShadowPoint(vec4f(2.*q.x-1., 1.-2.*q.y, q.z, 1.),uv,tile,select(0u,1u,stained_pane(color.a,item)));
}
fn texel_color(tile: vec4u, uv: vec2f) -> vec4f {
    let q = vec2i(tile.xy) + vec2i(floor(fract(uv) * vec2f(tile.zw)));
    return textureLoad(sheet,q,0);
}
@fragment fn sun_mask(in: ShadowPoint) {
    if in.tile.z > 0u && !covered(texel_color(in.tile, in.uv).a, in.clip.xy, in.pane == 1u) { discard; }
}
fn grain(p:vec3f) -> f32 {
    var a = fract(p * vec3f(0.1031,0.1030,0.0973));
    a += dot(a,a.yzx+33.33);
    return fract((a.x+a.y)*a.z)-0.5;
}
// Preview only. Preserve cutouts, depth and the original daylight palette.
fn linear(c: vec3f) -> vec3f {
    return select(c/12.92, pow((c+0.055)/1.055,vec3f(2.4)),c>vec3f(0.04045));
}
fn display(c: vec3f) -> vec3f {
    return select(12.92*c, 1.055*pow(c,vec3f(1./2.4))-0.055,c>vec3f(0.0031308));
}
fn shadow_cover(map: texture_depth_2d, dims: vec2f, at: vec3f, height: f32, bounded: bool) -> vec2f {
    if bounded && (any(at.xy < vec2f(0.)) || any(at.xy >= vec2f(1.))) {
        return vec2f(0.);
    }
    let q = at.xy*dims-0.5;
    let base = vec2i(floor(q));
    var coverage = vec2f(0.);
    for (var i=0; i<4; i++) {
        let corner = vec2i(i%2,i/2);
        let kernel = 1.-abs(fract(q) - vec2f(corner));
        let coord = clamp(base+corner, vec2i(0), vec2i(dims)-1);
        let depth = textureLoad(map,coord,0);
        // Receivers below the cast map can have negative depth.
        let dy = select((depth-at.z)*height, 0., bounded && depth == 0.);
        let cover = kernel.x * kernel.y * smoothstep(0.012,0.065,dy);
        coverage += vec2f(cover, cover * (1.-smoothstep(0.08,1.18,dy)));
    }
    return coverage;
}
// Reconstruct the pilot's face weights from the existing baked daylight tint.
// Crossed plants and moving cast keep their own lighting.
fn pilot(color: vec3f, p: vec3f, n: vec3f, staged: u32) -> vec4f {
    var albedo = color;
    var weight = 1.;
    if staged == 0u && max(max(abs(n.x),abs(n.y)),abs(n.z)) > 0.999 {
        let sides = select(vec3f(0.87,0.53,0.79),vec3f(0.68,1.,0.72),n>vec3f(0.));
        albedo = min(color / dot(sides,abs(n)),vec3f(1.));
        weight = dot(n*n, vec3f(0.3185,1.,0.6038)) + min(n.y,0.)*0.78596;
    }
    let dims = vec2f(textureDimensions(shadow));
    let bias = max(0.014, max(lens.sun.x,lens.sun.y)/dims.x * 0.7);
    let at = sunlight_uv(p+n*bias,lens.bounds,lens.sun.xy);
    var cover = shadow_cover(shadow,dims,at,lens.bounds.w,false);
    if lens.cast_sun.z > 0. {
        let cast_dims = vec2f(textureDimensions(cast_shadow));
        let cast_bias = max(0.018, max(lens.cast_sun.x,lens.cast_sun.y)/cast_dims.x * 0.7);
        let cast_at = sunlight_uv(p+n*cast_bias,lens.cast_bounds,lens.cast_sun.xy);
        let moving = shadow_cover(cast_shadow,cast_dims,cast_at,lens.cast_bounds.w,true);
        cover = max(cover,moving*lens.cast_sun.z);
    }
    let shade = mix(vec3f(1.),vec3f(0.755,0.789,0.84),cover.x);
    let fog = 0.21 * clamp((length(p-lens.eye.xyz)-115.)/565.,0.,1.);
    let rgb = linear(albedo) * weight * shade * (1.-0.19*cover.y);
    let warmth = select(vec3f(1.),vec3f(1.,0.66,0.47),lens.forward.w>3.5);
    return vec4f(display(mix(rgb,vec3f(0.521,0.694,1.),fog)*warmth),1.);
}
fn light(color:vec3f, fog:f32, staged:u32, p:vec3f, n:vec3f) -> vec4f {
    if lens.forward.w > 2.5 { return pilot(color,p,n,staged); }
    if lens.forward.w > 1.5 {
        let gray = 0.60 + dot(color,vec3f(0.06,0.14,0.025)) + fog*0.22;
        return vec4f(select(vec3f(gray), vec3f(0.045,0.063,0.09), staged==1u),1.);
    }
    if lens.forward.w > 0.5 {
        let night = vec3f(0.026,0.047,0.088)+color*vec3f(0.40,0.51,0.69);
        return vec4f(mix(night,vec3f(0.18,0.25,0.39),fog),1.);
    }
    return vec4f(mix(color, vec3f(0.77,0.86,0.95),fog),1.);
}
// Exact 24-bit surface IDs in RGBA8Unorm, after the same cutout and depth tests.
fn identify(id:u32) -> vec4f {
    return vec4f(vec3f(vec3u(id,id>>8u,id>>16u)&vec3u(255u))/255.,1.);
}
@fragment fn shade(in: Surface) -> @location(0) vec4f {
    let dx = dpdx(in.pos);
    let dy = dpdy(in.pos);
    let face = normalize(cross(dx,dy));
    let view = select(lens.eye.xyz-in.pos,-lens.forward.xyz,lens.eye.w>0.5);
    let n = select(-face,face,dot(face,view)>0.);
    if in.tile.z > 0u {
        let rgba = texel_color(in.tile,in.uv);
        if !covered(rgba.a, in.clip.xy, stained_pane(in.tint.a, in.staged)) {discard;}
        if lens.forward.w < 0. { return identify(in.face_id); }
        let fog = 0.4 * smoothstep(40.,610.,length(in.pos-lens.eye.xyz));
        // Self-lit texels only. This does not simulate Minecraft block-light propagation.
        let emissive = in.staged == 0u && abs(255. * in.tint.a - 224.5) < 0.75;
        if emissive && !(lens.forward.w > 1.5 && lens.forward.w < 2.5) {
            return vec4f(mix(rgba.rgb, vec3f(0.77,0.86,0.95),fog), 1.);
        }
        return light(in.tint.rgb * rgba.rgb,fog,in.staged,in.pos,n);
    }
    let normal = abs(face);
    let pixel = max(length(dx),length(dy));
    let p = in.pos + normal*0.01;
    let blocks = grain(floor(p)) * (1.-smoothstep(0.5,2.,pixel));
    let detail = grain(floor(p*8.)) * (1.-smoothstep(0.06,0.26,pixel));
    var tint = in.tint.rgb;
    let texel = floor(p*16.);
    if in.tint.a < 0.25 {
        // Crossed foliage has a cut-out silhouette even without a client texture atlas.
        let column = grain(vec3f(texel.x, floor(p.y), texel.z));
        let h = fract(p.y);
        if h > 0.67 + 0.46*column {discard;}
        if tint.r > tint.g*1.25 && h < 0.38 { tint = vec3f(0.35,0.54,0.19); }
        tint *= 0.72 + h*0.42;
    } else if in.tint.a < 0.75 {
        let edge = grain(vec3f(texel.x, floor(p.y), texel.z));
        if fract(p.y) > 0.80 + 0.18*edge { tint *= vec3f(0.93,1.56,0.87); }
    }
    if lens.forward.w < 0. { return identify(in.face_id); }
    let color = tint * (1.0 + 0.075*blocks + 0.18*detail);
    let distance = length(in.pos - lens.eye.xyz);
    let haze = smoothstep(40., 610., distance) * 0.4;
    return light(color,haze,in.staged,in.pos,n);
}
struct Background {
    @builtin(position) clip: vec4f,
    @location(0) h: f32,
};
@vertex fn backdrop(@builtin(vertex_index) n:u32) -> Background {
    let p = vec2f(f32((n<<1u)&2u),f32(n&2u))*2.-1.;
    return Background(vec4f(p,0.,1.),p.y);
}
@fragment fn sky(in:Background)->@location(0) vec4f {
    if lens.forward.w < 0. { return identify(0u); }
    if lens.forward.w > 2.5 {
        let rgb = select(vec3f(0.30,0.54,1.),vec3f(0.79,0.45,0.38),lens.forward.w>3.5);
        return vec4f(display(rgb),1.);
    }
    let h = lens.forward.y + in.h*lens.up.y/lens.up.w;
    if lens.forward.w > 1.5 { return vec4f(0.91,0.93,0.95,1.); }
    if lens.forward.w > 0.5 {
        return vec4f(mix(vec3f(0.18,0.25,0.39),vec3f(0.022,0.047,0.125),smoothstep(-0.15,0.65,h)),1.);
    }
    let skyColor = mix(vec3f(0.82,0.89,0.93),vec3f(0.33,0.58,0.84),smoothstep(-0.15,0.65,h));
    return vec4f(mix(vec3f(0.19,0.25,0.32),skyColor,smoothstep(-1.3,-0.05,h)),1.);
}
