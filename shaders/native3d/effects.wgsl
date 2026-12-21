// BeamPool, GlowPool and Ground. The reflected view binds the same
// instances with a different view_proj and eye, including for billboards.
const ACES_MATCH: f32 = 0.6;

struct Frame {
    view_proj: mat4x4<f32>,
    cam: vec4<f32>,
    g: array<vec4<f32>, 128>,
    ground: vec4<f32>, // floor y, fog distance, mirror gain, flow
    beam_depth: vec4<f32>, // optional start/end at centre and edge
    concrete: vec4f, // wet slab tint and scatter, zero for the standard mirror
};
struct Beam {
    a: vec4<f32>, // start, width
    b: vec4<f32>, // end, spread
    colour: vec4<f32>, // rgb, intensity
    shape: vec4<f32>, // core, smoke, fade, hot
};
struct Glow {
    centre: vec4<f32>, // xyz, diameter
    colour: vec4<f32>,
};
@group(0) @binding(0) var<uniform> f: Frame;
@group(1) @binding(0) var<storage, read> beams: array<Beam>;
@group(1) @binding(1) var<storage, read> glows: array<Glow>;

fn corner(i: u32) -> vec2<f32> {
    let x = i == 2u || i == 3u || i == 5u;
    let y = i == 1u || i >= 4u;
    return vec2<f32>(select(0.0, 1.0, x), select(0.0, 1.0, y));
}

// TrippinCommon.hlsl: two offset layers of value noise blended in z.
fn hash2(p: vec2<f32>) -> f32 {
    let v = bitcast<vec2<u32>>(vec2<i32>(p)) * vec2<u32>(1597334673u, 3812015801u);
    var n = (v.x ^ v.y) * 1597334673u;
    n = (n ^ (n >> 16u)) * 2246822519u;
    return f32((n ^ (n >> 13u)) & 0xffffffu) / 16777216.0;
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), t.x),
               mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + 1.0), t.x), t.y);
}

fn fbm(q: vec3<f32>) -> f32 {
    var p = q;
    var s = 0.0;
    var a = 0.5;
    for (var k = 0; k < 4; k++) {
        let o = vec2<f32>(17.1, 31.7);
        let xy = p.xy + floor(p.z) * o;
        s += a * mix(noise2(xy), noise2(xy + o), smoothstep(0.0, 1.0, fract(p.z)));
        p = p * 2.03 + 11.7;
        a *= 0.5;
    }
    return s;
}

struct Shaft {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) wp: vec3<f32>,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    @location(3) @interpolate(flat) shape: vec4<f32>,
};

@vertex
fn vs_beam(@builtin(vertex_index) v: u32, @builtin(instance_index) id: u32) -> Shaft {
    let beam = beams[id];
    let uv = corner(v);
    let x = (uv.x * 2.0 - 1.0) * 3.0;
    let axis = beam.b.xyz - beam.a.xyz;
    let side = cross(axis, f.cam.xyz - beam.a.xyz);
    let width = beam.a.w + beam.b.w * uv.y * length(axis);
    // An end-on or zero-length beam collapses without normalizing zero.
    let p = beam.a.xyz + axis * uv.y + side * (x * width / max(length(side), 1e-6));
    return Shaft(f.view_proj * vec4<f32>(p, 1.0), vec2<f32>(x, uv.y), p, beam.colour, beam.shape);
}

@fragment
fn fs_beam(i: Shaft) -> @location(0) vec4<f32> {
    let x2 = i.uv.x * i.uv.x;
    let hot = i.shape.w;
    let core = exp(-x2 * i.shape.x * 0.05);
    let halo = exp(-x2 * 0.9) * 0.35 * clamp(hot * 2.0 + 0.3, 0.0, 1.0);
    let q = i.wp * 0.22 + vec3<f32>(0.0, -0.08, 0.05) * f.ground.w;
    let smoke = mix(1.0, smoothstep(0.25, 0.85, fbm(q)) * 1.6, i.shape.y);
    let along = (1.0 - smoothstep(min(i.shape.z, 0.9999), 1.0, i.uv.y)) * smoothstep(0.0, 0.02, i.uv.y);
    var near_fade = smoothstep(1.5, 5.5, distance(f.cam.xyz, i.wp));
    if (f.beam_depth.y > 0.0) {
        // The wide end of a cone can fill a corner even with its axis
        // clear of the camera. Fade the actual fragments in both views.
        let clip = f.view_proj * vec4<f32>(i.wp, 1.0);
        let edge = max(abs(clip.x), abs(clip.y)) / max(clip.w, 0.001);
        let limits = mix(f.beam_depth.xy, f.beam_depth.zw, smoothstep(0.65, 1.0, edge));
        near_fade *= smoothstep(limits.x, limits.y, clip.w);
    }
    let shaft = mix(1.0, 1.6 - i.uv.y, clamp(1.0 - hot * 2.0, 0.0, 1.0));
    let c = i.colour.rgb * (3.0 * core + halo) + core * hot;
    return vec4<f32>(c * shaft * smoke * along * near_fade * i.colour.w * ACES_MATCH, 0.0);
}

struct Sprite {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec3<f32>,
};

@vertex
fn vs_glow(@builtin(vertex_index) v: u32, @builtin(instance_index) id: u32) -> Sprite {
    let sprite = glows[id];
    let uv = corner(v) * 2.0 - 1.0;
    // The first two rows of VP are the scaled right and up axes.
    let rows = transpose(f.view_proj);
    let offset = normalize(rows[0].xyz) * uv.x + normalize(rows[1].xyz) * uv.y;
    let p = sprite.centre.xyz + offset * (0.5 * sprite.centre.w);
    let fade = smoothstep(1.5, 5.5, distance(f.cam.xyz, sprite.centre.xyz));
    return Sprite(f.view_proj * vec4<f32>(p, 1.0), uv, sprite.colour.rgb * fade);
}

@fragment
fn fs_glow(i: Sprite) -> @location(0) vec4<f32> {
    let r = length(i.uv * vec2<f32>(1.0, 0.8));
    let g = (exp(-r * r * 4.0) * 0.8 + exp(-r * 7.0) * 0.5) * (1.0 - smoothstep(0.5, 0.95, r));
    return vec4<f32>(i.colour * g * ACES_MATCH, 0.0);
}

struct Ground {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
};

@vertex
fn vs_ground(@builtin(vertex_index) v: u32) -> Ground {
    let xz = (corner(v) - 0.5) * 1200.0;
    let p = vec3<f32>(xz.x, f.ground.x, xz.y);
    return Ground(f.view_proj * vec4<f32>(p, 1.0), p);
}

@fragment
fn fs_ground(i: Ground) -> @location(0) vec4<f32> {
    let p = i.wp.xz;
    if (f.concrete.w > 0.) {
        // Puddles interrupt the mirror image. Finer, anisotropic aggregate
        // picks up the spill from the rig even outside its reflection.
        let d = distance(i.wp, f.cam.xyz);
        let v = normalize(i.wp - f.cam.xyz);
        let path = length(p * vec2f(.078, .051));
        let damp = fbm(vec3f(p * .49, 1.8));
        // Filter subpixel grains along the receding axis to avoid a crawling floor.
        let footprint = fwidth(p);
        let coarse = noise2(p * vec2f(6., 3.)) - .5;
        let fine = noise2(p * vec2f(28., 13.)) - .5;
        let grit = .5 + .58*coarse/(1.+footprint.y*2.) + .42*fine/(1.+footprint.y*10.);
        let pools = smoothstep(.32,.68, damp + .38*(grit-.5) + .24*(noise2(p*4.)-.5));
        let light = exp(-path*path*1.55) * exp(-abs(v.x-.04)*3.2);
        let joint = min(abs(fract(p.x/5.+.5)-.5),abs(fract(p.y/5.)-.5));
        let seam = .45+.55*smoothstep(.0005,.003,joint);
        let rough = pow(max(0., grit*1.32 + damp*.57), 4.);
        let scatter = .009 + f.concrete.w*light*(.07+.63*rough)*(1.-.61*pools);
        let visible = 1.-smoothstep(38.,f.ground.y,d);
        let trans = f.ground.z*(.035+.55*pools)*visible*seam;
        return vec4f(f.concrete.rgb*scatter*seam*visible,1.-trans);
    }
    let wet = smoothstep(0.35, 0.65, fbm(vec3<f32>(p * 0.045, 1.7)));
    let grid = abs(fract(p / 6.0) - 0.5);
    let asphalt = vec3<f32>(0.008, 0.009, 0.012) + smoothstep(0.485, 0.5, max(grid.x, grid.y)) * 0.006;
    // The sky clears to black. Keep the original puddle transmission
    // around the rig, then lose both asphalt and reflections before the
    // edge of the quad. At full fog the blend must write opaque black.
    let d = distance(i.wp, f.cam.xyz) / max(f.ground.y, 1.0);
    let visibility = exp(-d) * (1.0 - smoothstep(0.4, 1.0, d));
    let opacity = mix(0.88, 0.35, wet);
    let reflection = (1.0 - opacity) * visibility * clamp(f.ground.z, 0.0, 1.0);
    return vec4<f32>(asphalt * opacity * visibility * ACES_MATCH, 1.0 - reflection);
}
