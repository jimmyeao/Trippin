// The practical-light kit (src/native3d/lit.rs): surfaces lit only by the
// show's own fixtures, as up to 32 line lights. Port of the Unity engine's
// HqLit.shader (unity/TrippinStage/Assets/Trippin/Shaders/HqLit.shader),
// line for line where it can be, plus the kit's haze layers (Haze.shader).
// Diffuse is Karis' two-endpoint approximation; the specular a GGX lobe at
// the point of the segment nearest the reflection ray, widened by the
// fixture's radius, so polished surfaces show the fixtures as glints.
// Draw p.x picks the surface:
//  0 dark panel (matte, faint grain)       1 brushed steel (streaks along uv.x)
//  2 chrome                                3 polished black (a mirror-dark floor)
//  4 neon tube: e glows where uv.y <= e.w (the lit share of its length),
//    white-hot in the core when bright
//  5 glass bulb: a glowing filament core in e, glass glints from the rest
//  6 rubber cable (dark satin)             7 wet concrete (glossy patches)
//  8 grey concrete (matte, mottled)        9 light wall: e, softly graded
//  10 haze (additive): a big soft sheet of drifting smoke in the palette's
//    colours; p.y palette offset, p.z relative density.
// Output is linear HDR: Trippin's present does the bloom and tone mapping.

struct Frame {
    view_proj: mat4x4<f32>,
    cam: vec4<f32>,               // xyz camera, w time
    // 0 rgb ambient, w fog distance (m)
    // 1 x line lights in use, y the flow clock, z haze density
    // 2..9 the palette (8 stops)
    // 16..47 line light end a (xyz), w fixture radius
    // 48..79 end b (xyz)
    // 80..111 colour (rgb, HDR)
    g: array<vec4<f32>, 128>,
};

struct Draw {
    m: array<vec4<f32>, 3>,       // rows of the model matrix (3x4)
    nm: array<vec4<f32>, 3>,      // rows of its normal matrix
    p: vec4<f32>,                 // x mode
    e: vec4<f32>,                 // _Emit: rgb (HDR), w lit share
};

@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<uniform> d: Draw;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) wp: vec3<f32>,
    @location(2) wn: vec3<f32>,
};

@vertex
fn vs_main(i: VIn) -> VOut {
    var o: VOut;
    let p4 = vec4<f32>(i.pos, 1.0);
    o.wp = vec3<f32>(dot(d.m[0], p4), dot(d.m[1], p4), dot(d.m[2], p4));
    o.wn = vec3<f32>(dot(d.nm[0].xyz, i.n), dot(d.nm[1].xyz, i.n), dot(d.nm[2].xyz, i.n));
    o.uv = i.uv;
    o.pos = f.view_proj * vec4<f32>(o.wp, 1.0);
    return o;
}

fn h21(q: vec2<f32>) -> f32 {
    var p = fract(q * vec2<f32>(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

fn n2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var fr = fract(p);
    fr = fr * fr * (3.0 - 2.0 * fr);
    let a = h21(i);
    let b = h21(i + vec2<f32>(1.0, 0.0));
    let c = h21(i + vec2<f32>(0.0, 1.0));
    let e = h21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, fr.x), mix(c, e, fr.x), fr.y);
}

fn f2(q: vec2<f32>) -> f32 {
    var p = q;
    var s = 0.0;
    var a = 0.5;
    for (var k = 0; k < 4; k++) {
        s += a * n2(p);
        p = p * 2.03 + 17.1;
        a *= 0.5;
    }
    return s;
}

fn line_light(k: i32, p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, diff: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    let la = f.g[16 + k];
    let l0 = la.xyz - p;
    let l1 = f.g[48 + k].xyz - p;
    let rad = max(la.w, 0.005);
    let d0 = length(l0);
    let d1 = length(l1);
    let nl = 2.0 * clamp(dot(n, l0) / (2.0 * d0) + dot(n, l1) / (2.0 * d1), 0.0, 1.0)
        / (d0 * d1 + dot(l0, l1) + 2.0);
    var col = diff * nl;
    let r = reflect(-v, n);
    let ld = l1 - l0;
    let rl = dot(r, ld);
    let t = clamp((dot(r, l0) * rl - dot(l0, ld)) / max(dot(ld, ld) - rl * rl, 1e-5), 0.0, 1.0);
    let lp = l0 + t * ld;
    let dist = max(length(lp), 1e-3);
    let l = lp / dist;
    let h = normalize(l + v);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let nlv = clamp(dot(n, l), 0.0, 1.0);
    let nv = clamp(dot(n, v), 0.0, 1.0) + 1e-4;
    let al = max(rough * rough, 0.003);
    let al2 = clamp(al + rad / (2.0 * dist), 0.0, 1.0);
    let nrm = (al / al2) * (al / al2);
    let dd = nh * nh * (al2 * al2 - 1.0) + 1.0;
    let dist_d = al2 * al2 / (3.14159 * dd * dd) * nrm;
    let fh = 1.0 - clamp(dot(h, v), 0.0, 1.0);
    let fh2 = fh * fh;
    let fr = f0 + (1.0 - f0) * (fh2 * fh2 * fh);
    let vis = 0.25 / max(max(nlv, nv), 0.1);
    col += dist_d * fr * vis * nlv * clamp((length(ld) + 4.0 * rad) / (dist + 0.5), 0.0, 1.0) * 1.5;
    return col * f.g[80 + k].rgb;
}

fn lights(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, diff: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    var acc = f.g[0].rgb * (diff + f0 * 0.3);
    let cnt = i32(f.g[1].x);
    for (var k = 0; k < 32; k++) {
        if (k >= cnt) { break; }
        acc += line_light(k, p, n, v, diff, f0, rough);
    }
    return acc;
}

const ACES_MATCH: f32 = 0.6;

fn pal(t: f32) -> vec3<f32> {
    let s = fract(t) * 7.0;
    let k = min(i32(s), 6);
    return mix(f.g[2 + k].rgb, f.g[3 + k].rgb, s - f32(k));
}

// Unity's TNoise3: two offset 2D layers blended along z.
fn n3(p: vec3<f32>) -> f32 {
    let z = floor(p.z);
    var t = fract(p.z);
    t = t * t * (3.0 - 2.0 * t);
    let o = vec2<f32>(17.1, 31.7);
    return mix(n2(p.xy + z * o), n2(p.xy + (z + 1.0) * o), t);
}

fn f3(q: vec3<f32>) -> f32 {
    var p = q;
    var s = 0.0;
    var a = 0.5;
    for (var k = 0; k < 4; k++) {
        s += a * n3(p);
        p = p * 2.03 + 11.7;
        a *= 0.5;
    }
    return s;
}

fn haze(i: VOut) -> vec3<f32> {
    let flow = f.g[1].y;
    let q = i.wp * 0.05 + vec3<f32>(flow * 0.03, flow * 0.015, 0.0);
    let n = smoothstep(0.3, 0.9, f3(q));
    let e = min(i.uv, 1.0 - i.uv);
    let edge = smoothstep(0.0, 0.25, min(e.x, e.y));
    let lift = smoothstep(0.0, 1.0, i.uv.y) * 0.6 + 0.4;
    return pal(d.p.y + i.uv.x * 0.3) * n * edge * lift * d.p.z * f.g[1].z;
}

@fragment
fn fs_main(i: VOut) -> @location(0) vec4<f32> {
    let mode = i32(round(d.p.x));
    if (mode == 10) {
        return vec4<f32>(haze(i) * ACES_MATCH, 0.0);
    }
    let n = normalize(i.wn);
    let v = normalize(f.cam.xyz - i.wp);
    let p = i.wp;
    let em = d.e;
    var col: vec3<f32>;
    if (mode == 4) {
        let lit = smoothstep(em.w + 0.012, em.w - 0.012, i.uv.y);
        let c = clamp(dot(n, v), 0.0, 1.0);
        let core = c * c;
        let lv = max(max(em.r, em.g), em.b);
        var gas = em.rgb * lit * (0.55 + 0.45 * core);
        gas += lv * em.rgb / max(lv, 1e-3) * lit * core * core * lv * 0.08;
        let glass = lights(p, n, v, vec3<f32>(0.0), vec3<f32>(0.04), 0.08) * 0.3 + em.rgb * 0.01;
        col = gas + glass * (1.0 - lit * 0.7);
    } else if (mode == 9) {
        let q = i.uv - 0.5;
        let hz = f2(vec2<f32>(i.uv.x * 2.0 + f.cam.w * 0.03, i.uv.y * 1.5));
        let g = (1.0 - 0.55 * dot(q, q) * 2.0) * (0.85 + 0.3 * hz);
        col = em.rgb * g;
    } else if (mode == 5) {
        // A bulb: brightest where we look through its centre.
        let c = clamp(dot(n, v), 0.0, 1.0);
        let c3 = c * c * c;
        let c24 = pow(c, 24.0);
        let glow = em.rgb * (0.15 + 0.85 * c3) + em.rgb * c24 * 1.5;
        col = glow + lights(p, n, v, vec3<f32>(0.0), vec3<f32>(0.05), 0.04);
    } else {
        var base: vec3<f32>;
        var metal: f32;
        var rough: f32;
        if (mode == 0) {
            let g = f2(p.xy * 9.0 + p.z * 3.0);
            base = vec3<f32>(mix(0.03, 0.06, g));
            metal = 0.0;
            rough = 0.55;
        } else if (mode == 1) {
            let streak = f2(vec2<f32>(i.uv.x * 3.0, i.uv.y * 160.0));
            base = vec3<f32>(0.05);
            metal = 0.9;
            rough = 0.33 * mix(0.88, 1.12, streak);
        } else if (mode == 2) {
            base = vec3<f32>(0.85);
            metal = 1.0;
            rough = 0.06;
        } else if (mode == 3) {
            base = vec3<f32>(0.008);
            metal = 0.0;
            rough = 0.06 + 0.05 * f2(p.xz * 0.8);
        } else if (mode == 8) {
            let m = f2(p.xy * 1.3 + p.zx * 0.7) * 0.6 + f2(p.xz * 6.0 + p.y * 4.0) * 0.4;
            base = vec3<f32>(mix(0.1, 0.2, m));
            metal = 0.0;
            rough = 0.85;
        } else if (mode == 6) {
            base = vec3<f32>(0.04);
            metal = 0.0;
            rough = 0.35;
        } else {
            let big = f2(p.xz * 0.35);
            let wet = smoothstep(0.42, 0.62, big);
            base = vec3<f32>(mix(0.018, 0.05, f2(p.xz * 18.0)));
            metal = 0.0;
            rough = mix(0.5, 0.05, wet);
        }
        let diff = base * (1.0 - metal);
        let f0 = mix(vec3<f32>(0.04), base, metal);
        col = lights(p, n, v, diff, f0, rough);
    }
    let dist = length(f.cam.xyz - p);
    col *= exp(-dist / max(f.g[0].w, 1.0));
    // Unity's ACES is the full RRT+ODT; Trippin's is Narkowicz's fit, which
    // matches it only with a 0.6 exposure in front (neon_hall.wgsl).
    return vec4<f32>(col * ACES_MATCH, 1.0);
}
