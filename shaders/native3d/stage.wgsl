// Kit stage meshes. Spectrum draws only the haze (p.x = 0), Basscore
// also draws the membrane (p.x = 1). Both are two-sided additive.
const ACES_MATCH: f32 = 0.6;

struct Frame {
    view_proj: mat4x4<f32>,
    cam: vec4<f32>,
    g: array<vec4<f32>, 128>,
};
struct Draw {
    m: array<vec4<f32>, 3>,
    nm: array<vec4<f32>, 3>,
    p: vec4<f32>,
    e: vec4<f32>,
};
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<uniform> d: Draw;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) wp: vec3<f32>,
    @location(2) h: f32,
};

fn height(r: f32) -> f32 {
    // Slow travelling wave and raised centre, then the four kick slots.
    let amp = f.g[0].x;
    let ripple = amp * sin(r * 14.0 - f.g[0].y) * exp(-r * 2.2);
    let delta = (vec4<f32>(r) - f.g[1]) * 9.0;
    return ripple + amp * 0.5 * exp(-r * 5.0) + dot(f.g[2], exp(-delta * delta));
}

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>) -> VOut {
    var h = 0.0;
    if (d.p.x > 0.5) {
        // At maximum Ripple depth the trough can go right through the
        // floor, putting part of its reflection above the real plate.
        h = max(height(uv.y), -d.m[1].w + 0.05);
    }
    let p = vec4<f32>(pos + normal * h, 1.0);
    let wp = vec3<f32>(dot(d.m[0], p), dot(d.m[1], p), dot(d.m[2], p));
    return VOut(f.view_proj * vec4<f32>(wp, 1.0), uv, wp, h);
}

fn pal(t: f32) -> vec3<f32> {
    let x = fract(t) * 7.0;
    let k = min(i32(x), 6);
    return mix(f.g[4 + k].rgb, f.g[5 + k].rgb, x - f32(k));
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

fn haze(i: VOut) -> vec3<f32> {
    let q = i.wp * 0.05 + vec3<f32>(0.03, 0.015, 0.0) * f.g[3].x;
    let n = smoothstep(0.3, 0.9, fbm(q));
    let e = min(i.uv, 1.0 - i.uv);
    let edge = smoothstep(0.0, 0.25, min(e.x, e.y));
    let lift = smoothstep(0.0, 1.0, i.uv.y) * 0.6 + 0.4;
    let dist = distance(i.wp, f.cam.xyz);
    let fade = smoothstep(2.0, 6.0, dist);
    // Both sheets add over the puddles. Halve their tint looking down
    // at the floor, easing into the full sky haze across the horizon.
    let down = (f.cam.y - i.wp.y) / max(dist, 0.001);
    let tint = 1.0 - 0.5 * smoothstep(0.0, 0.2, down);
    return pal(d.p.y + i.uv.x * 0.3) * n * edge * lift * d.p.z * f.g[3].y * fade * tint;
}

// Widen the wires to a pixel footprint as the plate tips away.
fn wire(x: f32) -> f32 {
    let dist = abs(fract(x + 0.5) - 0.5);
    return 1.0 - smoothstep(0.0, max(fwidth(x), 1e-4) * 1.5, dist);
}

@fragment
fn fs_main(i: VOut) -> @location(0) vec4<f32> {
    if (d.p.x < 0.5) {
        return vec4<f32>(haze(i) * ACES_MATCH, 0.0);
    }
    let r = i.uv.y;
    let rings = wire(r * 24.0);
    let spokes = wire(i.uv.x * 96.0) * smoothstep(0.04, 0.2, r);
    let glow = clamp(abs(i.h) * 0.35, 0.0, 1.0);
    let edge = 1.0 - smoothstep(0.82, 1.0, r);
    let brightness = (rings + spokes * 0.8) * (0.25 + 1.5 * glow) + 0.05 * (0.5 + glow);
    let c = pal(f.g[0].z + r * 0.3 + i.h * 0.02);
    return vec4<f32>(c * c * brightness * edge * f.g[0].w * ACES_MATCH, 0.0);
}
