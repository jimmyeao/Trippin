// neon_hall_3d: every surface of the hall, picked by the draw's mode, lit by
// the neon portals themselves. Port of the Unity engine's HqHall.shader
// (unity/TrippinStage/Assets/Trippin/Shaders/HqHall.shader); keep the two in
// step while the Unity show is being compared against.
// Each portal is a rounded rectangle of tube across the hall; the part that
// is lit (from the top centre down both sides, a share of the loop) is up to
// five line lights: the top, two sides and two bottom halves. Line lights
// after Karis (Real Shading in UE4): the diffuse is the two-endpoint
// approximation, the specular a GGX lobe at the point on the segment nearest
// the reflection ray, widened by the tube's radius.
//  0 floor: dark polished concrete, glossy where it's wet.
//  1 walls: dark brushed steel, streaked along the hall, seams every 2 m.
//  2 ceiling: rougher, darker steel.
//  3 channel / ribs: near-black satin metal.
//  4 neon tube: the gas glows where the loop is lit, white-hot in the core.
//  5 haze (additive): a big soft sheet of drifting smoke in the palette's
//    colours (Unity's Haze.shader; draw p.y palette offset, p.z density).
// Output is linear HDR: Trippin's present does the bloom and tone mapping.

const NP: i32 = 10;

struct Frame {
    view_proj: mat4x4<f32>,
    cam: vec4<f32>,               // xyz camera, w time
    // 0 hall: half width, bottom y, top y, first portal z
    // 1 step: portal spacing z, tube radius, count, fog distance
    // 2 amb: rgb ambient fill, w how much light the tubes cast
    // 3 x: how far the hall has travelled (textures scroll with it),
    //   y the flow clock, z haze density
    // 4..13 per portal: x level (HDR), y lit share 0..1, z the portal's z
    // 14..23 per portal: rgb colour of its gas
    // 24..31 the palette (8 stops)
    g: array<vec4<f32>, 128>,
};

struct Draw {
    m: array<vec4<f32>, 3>,       // rows of the model matrix (3x4)
    nm: array<vec4<f32>, 3>,      // rows of its normal matrix
    p: vec4<f32>,                 // x mode, y portal index
    e: vec4<f32>,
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
    for (var k = 0; k < 5; k++) {
        s += a * n2(p);
        p = p * 2.03 + 17.1;
        a *= 0.5;
    }
    return s;
}

// One line light a..b of colour c: diffuse + specular at p.
fn line_light(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, p: vec3<f32>, n: vec3<f32>, v: vec3<f32>,
              diff: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    let l0 = a - p;
    let l1 = b - p;
    let d0 = length(l0);
    let d1 = length(l1);
    let nl = 2.0 * clamp(dot(n, l0) / (2.0 * d0) + dot(n, l1) / (2.0 * d1), 0.0, 1.0)
        / (d0 * d1 + dot(l0, l1) + 2.0);
    var col = diff * nl;
    // Specular: the point on the segment nearest the reflection ray.
    let r = reflect(-v, n);
    let ld = l1 - l0;
    let rl = dot(r, ld);
    let t = clamp((dot(r, l0) * rl - dot(l0, ld)) / max(dot(ld, ld) - rl * rl, 1e-5), 0.0, 1.0);
    let lp = l0 + t * ld;
    let dist = length(lp);
    let l = lp / dist;
    let h = normalize(l + v);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let nlv = clamp(dot(n, l), 0.0, 1.0);
    let nv = clamp(dot(n, v), 0.0, 1.0) + 1e-4;
    let al = max(rough * rough, 0.003);
    let al2 = clamp(al + f.g[1].y / (2.0 * dist), 0.0, 1.0);   // the tube's width
    let nrm = (al / al2) * (al / al2);
    let dd = nh * nh * (al2 * al2 - 1.0) + 1.0;
    let dist_d = al2 * al2 / (3.14159 * dd * dd) * nrm;
    let fh = 1.0 - clamp(dot(h, v), 0.0, 1.0);
    let fh2 = fh * fh;
    let fr = f0 + (1.0 - f0) * (fh2 * fh2 * fh);
    let vis = 0.25 / max(max(nlv, nv), 0.1);
    // The specular lobe sees the whole segment: scale by how long it is.
    col += dist_d * fr * vis * nlv * clamp(length(ld) / (dist + 0.5), 0.0, 1.0) * 1.5;
    return col * c;
}

fn lights(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, diff: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    let hw = f.g[0].x;
    let y0 = f.g[0].y;
    let y1 = f.g[0].z;
    let hh = y1 - y0;
    let half_len = hw + hh + hw;
    var acc = f.g[2].rgb * diff;
    for (var i = 0; i < NP; i++) {
        let lv4 = f.g[4 + i];
        let lv = lv4.x;
        if (lv <= 0.001) { continue; }
        let z = lv4.z;
        let len = clamp(lv4.y, 0.0, 1.0) * half_len;
        let c = f.g[14 + i].rgb * lv * f.g[2].w;
        // Top, from the centre out to both corners.
        let xt = min(len, hw);
        acc += line_light(vec3<f32>(-xt, y1, z), vec3<f32>(xt, y1, z), c, p, n, v, diff, f0, rough);
        // Sides, from the top down.
        if (len > hw) {
            let ys = y1 - min(len - hw, hh);
            acc += line_light(vec3<f32>(-hw, y1, z), vec3<f32>(-hw, ys, z), c, p, n, v, diff, f0, rough);
            acc += line_light(vec3<f32>(hw, y1, z), vec3<f32>(hw, ys, z), c, p, n, v, diff, f0, rough);
        }
        // Bottom halves, from the corners in.
        if (len > hw + hh) {
            let xb = hw - min(len - hw - hh, hw);
            acc += line_light(vec3<f32>(-hw, y0, z), vec3<f32>(-xb, y0, z), c, p, n, v, diff, f0, rough);
            acc += line_light(vec3<f32>(hw, y0, z), vec3<f32>(xb, y0, z), c, p, n, v, diff, f0, rough);
        }
    }
    return acc;
}

const ACES_MATCH: f32 = 0.6;

fn pal(t: f32) -> vec3<f32> {
    let s = fract(t) * 7.0;
    let k = min(i32(s), 6);
    return mix(f.g[24 + k].rgb, f.g[25 + k].rgb, s - f32(k));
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
    let flow = f.g[3].y;
    let q = i.wp * 0.05 + vec3<f32>(flow * 0.03, flow * 0.015, 0.0);
    let n = smoothstep(0.3, 0.9, f3(q));
    let e = min(i.uv, 1.0 - i.uv);
    let edge = smoothstep(0.0, 0.25, min(e.x, e.y));
    let lift = smoothstep(0.0, 1.0, i.uv.y) * 0.6 + 0.4;
    return pal(d.p.y + i.uv.x * 0.3) * n * edge * lift * d.p.z * f.g[3].z;
}

@fragment
fn fs_main(i: VOut) -> @location(0) vec4<f32> {
    var n = normalize(i.wn);
    let v = normalize(f.cam.xyz - i.wp);
    let mode = i32(round(d.p.x));
    let p = i.wp;
    let scroll = f.g[3].x;
    var col: vec3<f32>;
    if (mode == 5) {
        return vec4<f32>(haze(i) * ACES_MATCH, 0.0);
    }
    if (mode == 4) {
        let k = clamp(i32(round(d.p.y)), 0, NP - 1);
        let lv4 = f.g[4 + k];
        let gas_c = f.g[14 + k].rgb;
        // uv.y runs round the loop from the top centre and back: s is 0 at
        // the top centre, 1 at the bottom centre.
        let s = 1.0 - abs(1.0 - 2.0 * i.uv.y);
        let lit = smoothstep(lv4.y + 0.015, lv4.y - 0.015, s);
        let lv = lv4.x;
        let nv = clamp(dot(n, v), 0.0, 1.0);
        let core = nv * nv;
        var gas = gas_c * lv * lit * (0.55 + 0.45 * core);
        gas += vec3<f32>(lv * lv * lit * core * 0.12);              // white-hot core
        // Unlit glass: a faint tint and the other tubes' reflections.
        let glass = gas_c * 0.02 + lights(p, n, v, vec3<f32>(0.0), vec3<f32>(0.04), 0.08) * 0.3;
        col = gas + glass * (1.0 - lit * 0.7);
    } else {
        var base: vec3<f32>;
        var metal: f32;
        var rough: f32;
        if (mode == 0) {
            let fq = vec2<f32>(p.x, p.z + scroll);
            let big = f2(fq * 0.35);
            let fine = f2(fq * 18.0);
            let wet = smoothstep(0.42, 0.62, big);
            base = vec3<f32>(mix(0.018, 0.05, fine));
            metal = 0.0;
            rough = mix(0.5, 0.05, wet);
            // Grain in the normal.
            let e = 0.004;
            let gx = f2((fq + vec2<f32>(e, 0.0)) * 18.0) - fine;
            let gz = f2((fq + vec2<f32>(0.0, e)) * 18.0) - fine;
            n = normalize(n + vec3<f32>(-gx, 0.0, -gz) * 0.6 * (1.0 - wet));
        } else if (mode == 1 || mode == 2) {
            let across = select(p.x, p.y, mode == 1);
            let streak = f2(vec2<f32>((p.z + scroll) * 3.0, across * 90.0));
            base = vec3<f32>(select(0.03, 0.05, mode == 1));
            metal = 0.9;
            rough = select(0.5, 0.34, mode == 1) * mix(0.88, 1.12, streak);
            var seam = fract((p.z + scroll) * 0.5);
            seam = smoothstep(0.0, 0.012, seam) * smoothstep(1.0, 0.988, seam);
            base *= mix(0.25, 1.0, seam);
        } else {
            base = vec3<f32>(0.015);
            metal = 0.7;
            rough = 0.55;
        }
        let diff = base * (1.0 - metal);
        let f0 = mix(vec3<f32>(0.04), base * 3.0, metal);
        col = lights(p, n, v, diff, f0, rough);
    }
    // The far end falls into the dark.
    let dist = length(f.cam.xyz - p);
    col *= exp(-dist / max(f.g[1].w, 1.0));
    // Unity's ACES is the full RRT+ODT; Trippin's is Narkowicz's fit, which
    // matches it only with a 0.6 exposure in front. Without it the hall's
    // midtones came out 1.7x brighter than the Unity show's (highlights
    // clip alike either way), measured on a real track's feed.
    return vec4<f32>(col * ACES_MATCH, 1.0);
}
