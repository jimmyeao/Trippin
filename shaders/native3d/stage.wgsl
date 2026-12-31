// Kit stage meshes, selected by p.x: haze (0), Bass Core membrane (1),
// Chladni plate (2), eclipse sphere (3), scope (4), contacts (5), floor pools (6). Only the sphere
// writes depth. The rest are two-sided additive.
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

fn height(r: f32, xz: vec2<f32>) -> f32 {
    // Slow travelling wave and raised centre, then the four kick slots.
    let amp = f.g[0].x;
    let ripple = amp * sin(r * 14.0 - f.g[0].y) * exp(-r * 2.2);
    let delta = (vec4<f32>(r) - f.g[1]) * 9.0;
    let base = ripple + amp * 0.5 * exp(-r * 5.0) + dot(f.g[2], exp(-delta * delta));
    // Cartesian harmonics meet at the hub and across the UV seam. Only
    // the membrane flexes, with an envelope that vanishes at the rim.
    let mode = f.g[12];
    let axis = vec2<f32>(cos(mode.x), sin(mode.x));
    let x = dot(xz, axis);
    let z = dot(xz, vec2<f32>(-axis.y, axis.x));
    let lobes = vec3<f32>(x * 1.8, (x*x - z*z) * 3.0, x * (x*x - 3.0*z*z) * 4.5);
    let flex = amp * (1.0 - r*r) * dot(mode.yzw, lobes);
    // Ease a downward fold into the remaining space above the floor.
    // A hard clip would flatten the entire trough at high ripple depth.
    let room = max(0.01, base + d.m[1].w - 0.05);
    return base + flex * (room / (room - min(0.0, flex)));
}

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>) -> VOut {
    var h = 0.0;
    var local_pos = pos;
    if (d.p.x == 1.0) {
        // At maximum Ripple depth the trough can go right through the
        // floor, putting part of its reflection above the real plate.
        h = max(height(uv.y, pos.xz * d.p.y), -d.m[1].w + 0.05);
        local_pos = pos + normal * h;
    } else if (d.p.x == 2.0) {
        // WireSurface: the sand sees the stationary mode, while the
        // actual plate flexes through flat and carries the kick ripple.
        let mode = f.g[0];
        let n = cos(uv * (mode.x * 3.14159265));
        let m = cos(uv * (mode.y * 3.14159265));
        h = n.x * m.y - m.x * n.y;
        let xz = (uv - 0.5) * 44.0;
        let delta = vec4<f32>(length(xz)) - f.g[1];
        let stroke = d.p.w * exp(-dot(xz, xz) / 124.0);
        let wave = dot(f.g[2], exp(-delta * delta * 0.112));
        // Displace the nodes as a group at impact, leaving the surrounding
        // folds in their own mode. Bound the highest combined crest.
        let lift = h * mode.z * mode.w + 10.5 * tanh((5.6 * stroke + wave) / 10.5);
        local_pos = vec3<f32>(xz.x, lift, xz.y);
    }
    let p = vec4<f32>(local_pos, 1.0);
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

fn chladni(i: VOut) -> vec3<f32> {
    let hn = clamp(i.h * 0.5 + 0.5, 0.0, 1.0);
    let grid = (i.uv - 0.5) * (44.0 * 0.08);
    let nodal = 1.0 - smoothstep(0.0, 0.07, abs(i.h));
    let lines = nodal + 0.26 * max(wire(grid.x), wire(grid.y));
    let dist = distance(i.wp, f.cam.xyz);
    let e = min(i.uv, 1.0 - i.uv);
    let border = min(e.x, e.y);
    let edge = smoothstep(0.0, 0.06, border);
    // Trace the flex just inside the fade, even in modes whose bright
    // sand lines never reach the corners.
    let rim = 1.0 - smoothstep(0.0, max(1.5 * fwidth(border), 0.002), abs(border - 0.04));
    let c = pal(d.p.y + hn * 0.35 + dist * 0.0015);
    let glow = lines * (0.35 + 1.2 * hn * hn);
    let fill = 0.65 * (0.04 + 0.12 * hn);
    // A narrow highlight follows the crest through gaps in the sand.
    // Measure on the plate so it stays attached through every flex.
    let delta = vec4<f32>(length(i.uv - 0.5) * 44.0) - f.g[1];
    let crest = dot(f.g[2], exp(-delta * delta * 0.56));
    let colour = c * c * (glow + fill) + c * (0.18 * crest + 0.42 * rim);
    return colour * exp(-dist / 500.0) * edge * d.p.z;
}

const TAU: f32 = 6.283185307;

fn phosphor(hue: f32) -> vec3<f32> {
    let c = pal(hue);
    return c * c;
}

// Scope.shader measures angles from +X. The sweep is at +Z on the one.
fn scope_colour(q: vec2<f32>) -> vec3<f32> {
    let hue = f.g[0].x;
    let sweep = f.g[0].z;
    let r = length(q);
    let th = atan2(q.y, select(q.x, 1e-6, r == 0.0));
    let fw = fwidth(r) + 1e-4;
    let inside = 1.0 - smoothstep(1.0, 1.03, r);
    let base = phosphor(hue);
    let rim = phosphor(hue + 0.1);
    var col = base * 0.025 * inside * (1.0 - 0.5 * r);
    col += base * wire(r * 6.0) * 0.1 * inside;
    col += rim * (1.0 - smoothstep(0.0, 2.0 * fw, abs(r - 1.0))) * 0.55;
    let aw = fwidth(q) + 1e-4;
    let axes = 1.0 - smoothstep(vec2<f32>(0.0), 1.5 * aw, abs(q));
    col += base * max(axes.x, axes.y) * 0.07 * inside;

    let turns = th / TAU + 0.5;
    let ticks = turns * 72.0;
    let long_tick = abs(fract(ticks / 6.0 + 0.5) - 0.5) * 6.0 <= 0.25;
    let tick_r = select(0.955, 0.915, long_tick);
    let tick = 1.0 - smoothstep(0.03, 0.08, abs(fract(ticks + 0.5) - 0.5));
    col += rim * tick * step(tick_r, r) * step(r, 0.99) * 0.5;

    let delta = fract((sweep - th) / TAU) * TAU;
    col += phosphor(hue + 0.05) * (exp(-delta * 2.4) * 0.3 + exp(-delta * 70.0) * 1.2) * inside;
    // Sample the trail at each bar's centre so the sweep lights a whole
    // bar together. g[12..36] packs the 96 eased spectrum samples.
    let u = turns * 96.0;
    let k = clamp(i32(floor(u)), 0, 95);
    let lvl = f.g[12 + k / 4][k % 4];
    let top = 0.58 + 0.36 * lvl;
    let angle = ((f32(k) + 0.5) / 96.0 - 0.5) * TAU;
    let trail = exp(-fract((sweep - angle) / TAU) * TAU * 1.3);
    let width = smoothstep(0.06, 0.16, min(fract(u), 1.0 - fract(u)));
    let bar = step(0.58, r) * step(r, top) * width;
    let cap = (1.0 - smoothstep(0.0, 0.012, abs(r - top))) * width;
    col += phosphor(hue + 0.1 + 0.3 * (r - 0.58)) * bar * (0.18 + trail) * (0.4 + 0.9 * lvl);
    col += phosphor(hue + 0.4) * cap * (0.35 + 1.2 * trail) * (0.5 + lvl);

    let radii = f.g[1];
    let dr = (vec4<f32>(r) - radii) / (0.014 + 0.01 * radii);
    col += phosphor(hue + 0.2) * dot(exp(-dr * dr), f.g[2]) * 1.4;
    col += base * exp(-r * r * 90.0) * (0.3 + 1.4 * f.g[0].w);
    return col * f.g[0].y * inside;
}

@fragment
fn fs_main(i: VOut) -> @location(0) vec4<f32> {
    if (d.p.x < 0.5) {
        return vec4<f32>(haze(i) * ACES_MATCH, 0.0);
    }
    if (d.p.x == 2.0) {
        return vec4<f32>(chladni(i) * ACES_MATCH, 0.0);
    }
    if (d.p.x == 3.0) {
        // Structure's faint backlight, without a UV edge strip across the sun.
        let n = normalize(i.wp - vec3<f32>(d.m[0].w, d.m[1].w, d.m[2].w));
        let facing = clamp(0.4 + 0.6 * dot(n, vec3<f32>(0.0, 0.6, 0.8)), 0.0, 1.0);
        let light = pal(0.35) * (0.15 + 0.35 * d.p.y) * 0.06 * facing;
        return vec4<f32>((vec3<f32>(0.002, 0.002, 0.0025) + light) * ACES_MATCH, 1.0);
    }
    if (d.p.x == 4.0) {
        return vec4<f32>(scope_colour(i.wp.xz / d.p.y) * ACES_MATCH, 0.0);
    }
    if (d.p.x == 5.0) {
        let dist = length(i.uv - 0.5) * d.p.w;
        let blip = 1.0 - smoothstep(0.0, d.p.y * 1.6, dist);
        let dr = (dist - d.p.y * 2.8) / 0.005;
        let light = blip * (0.4 + 1.6 * d.p.z) + exp(-dr * dr) * 0.6;
        return vec4<f32>(d.e.rgb * d.e.rgb * light * d.e.w * f.g[0].y * ACES_MATCH, 0.0);
    }
    if (d.p.x == 6.0) {
        let q = i.uv * 2.0 - 1.0;
        let pool = exp(-dot(q,q) * 4.0) * (1.0 - smoothstep(0.6,1.0,length(q)));
        return vec4<f32>(d.e.rgb * d.e.rgb * d.e.w * pool * ACES_MATCH, 0.0);
    }
    let r = i.uv.y;
    let rings = wire(r * 24.0);
    let spokes = wire(i.uv.x * 96.0) * smoothstep(0.04, 0.2, r);
    let glow = clamp(abs(i.h) * 0.35, 0.0, 1.0);
    let edge = 1.0 - smoothstep(0.82, 1.0, r);
    // Separate the crests from the slower standing wave. At the far
    // edge integrate across the projected width of a pixel as well.
    let dx = (vec4<f32>(r) - f.g[1]) / (0.043 + min(fwidth(r), 0.025));
    let crest = min(1.0, dot(f.g[2], exp(-dx * dx)));
    let brightness = (rings + spokes * 0.68) * (0.48 + 1.6 * glow) + 0.055 + 0.13 * glow;
    let c = pal(clamp(f.g[0].z + 0.16 + r * 0.5 + i.h * 0.025, 0.01, 0.99));
    let filament = mix(c * c, c, 0.52) * brightness;
    let tip = (c + vec3<f32>(0.52, 0.38, 0.22)) * crest * (0.65 + rings);
    return vec4<f32>((filament + tip) * edge * f.g[0].w * ACES_MATCH, 0.0);
}
