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
//    p.w = 1 for isolated words with a separate white core in inverted alpha
//  5 glass bulb: a glowing filament core in e, glass glints from the rest
//  6 rubber cable (dark satin)             7 wet concrete (glossy patches)
//  8 grey concrete (matte, mottled)        9 light wall: e, softly graded
//  10 haze (additive): a big soft sheet of drifting smoke in the palette's
//    colours; p.y palette offset, p.z relative density.
//  11 beam (additive, mesh::cone): the light inside the cone marched
//    through drifting smoke, cut by a gobo: p.y gobo, p.z its turn,
//    p.w a second gobo blended in by e.w; e.rgb the beam's colour.
//  12 glass (additive): a clear shell, only its reflections and a rim.
//  13 glow (additive, a plane): a soft round spot of e.rgb (a reflected
//    sparkle on a wall), uv-centred; e.w adds a hard disc (a lens).
//  14 mirror tile: chrome, plus e.rgb as the light it reflects at the eye
//    (the show works out what each tile sees) and a faint silver sheen.
//  15 studio chrome: a broad reflection of the actual line fixtures.
// Projectors (g[1].w of them, 5 vec4 each from g[112]): pos + cos of the
// half angle, dir + gobo, right axis + turn, colour + blend, second gobo.
// They light every surface with their gobo's pattern.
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
    // 112..126 projectors (see the header), g[1].w how many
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
    if d.p.x == 15.0 {
        // On small curved objects the GGX peak often fits between pixels.
        // Resolve a wider image of the same strip on the reflection ray.
        // Keep the ends finite and the gaps between fixtures black.
        let width = clamp(0.19 + rad / dist, 0.2, 0.62);
        let miss = max(0.0, 1.0 - dot(r, l));
        let strip = exp(-2.0 * miss / (width * width));
        let bounce = max(dot(n, l), 0.0) * rad / (dist + rad);
        col += fr * (strip * 0.88 + 0.105 * bounce) * smoothstep(0.0, 0.22, nlv);
    }
    return col * f.g[80 + k].rgb;
}

// A gobo: how much light passes at q (the unit disk of the beam's cross
// section), turned by `rot`. Soft-edged so the shafts don't alias.
fn gobo(id: f32, q0: vec2<f32>, rot: f32) -> f32 {
    let cs = vec2<f32>(cos(rot), sin(rot));
    let q = vec2<f32>(q0.x * cs.x - q0.y * cs.y, q0.x * cs.y + q0.y * cs.x);
    let r = length(q);
    let a = atan2(q.y, q.x);
    let disk = smoothstep(1.0, 0.9, r);
    let k = i32(round(id));
    var t = 1.0;
    if (k == 1) {
        // A triangle stencil: dark middle, light round it, broken into six
        // shafts by the stencil's struts.
        let tri = max(abs(q.x) * 0.866 + q.y * 0.5, -q.y) - 0.3;
        let out = smoothstep(0.0, 0.04, tri);
        let struts = smoothstep(0.08, 0.2, abs(fract(a / 1.0472 + 0.25) - 0.5) * 2.0);
        t = out * struts;
    } else if (k == 2) {
        // A starburst: twelve thin spokes.
        let s = abs(fract(a / 0.5236) - 0.5) * 2.0;
        t = smoothstep(0.72, 0.92, s) * smoothstep(0.05, 0.15, r);
    } else if (k == 3) {
        // A ring of eight holes round a centre hole.
        let sec = 0.7854;
        let aa = (fract(a / sec + 0.5) - 0.5) * sec;
        let hp = vec2<f32>(cos(aa), sin(aa)) * r - vec2<f32>(0.62, 0.0);
        t = max(smoothstep(0.17, 0.13, length(hp)), smoothstep(0.2, 0.16, r));
    } else if (k == 4) {
        // Breakup: a leafy break-up pattern.
        t = smoothstep(0.48, 0.56, f2(q * 3.2 + 7.0));
    } else if (k == 5) {
        // Concentric rings.
        t = smoothstep(0.25, 0.45, abs(fract(r * 3.5) - 0.5) * 2.0);
    } else if (k == 6) {
        // A five-petal flower.
        let pet = 0.25 + 0.7 * abs(cos(a * 2.5));
        t = smoothstep(pet + 0.03, pet - 0.03, r) * smoothstep(0.08, 0.13, r);
    }
    return t * disk;
}

fn gobo_mix(a: f32, b: f32, w: f32, q: vec2<f32>, rot: f32) -> f32 {
    let ta = gobo(a, q, rot);
    if (w <= 0.001) { return ta; }
    return mix(ta, gobo(b, q, rot), w);
}

// The projectors' patterned light on a surface (matte and glossy).
fn spots(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, diff: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    let cnt = i32(f.g[1].w);
    for (var k = 0; k < 3; k++) {
        if (k >= cnt) { break; }
        let s = 112 + k * 5;
        let pos = f.g[s].xyz;
        let ca = f.g[s].w;
        let dir = f.g[s + 1].xyz;
        let rt = f.g[s + 2].xyz;
        let up = cross(dir, rt);
        let lv = pos - p;
        let dist = max(length(lv), 0.05);
        let l = lv / dist;
        let z = dot(-lv, dir);
        if (z <= 0.0) { continue; }
        let ta = sqrt(max(1.0 - ca * ca, 0.0)) / max(ca, 1e-3);
        let q = vec2<f32>(dot(-lv, rt), dot(-lv, up)) / (z * ta);
        let m = gobo_mix(f.g[s + 1].w, f.g[s + 4].x, f.g[s + 3].w, q, f.g[s + 2].w);
        if (m <= 0.0) { continue; }
        let nl = clamp(dot(n, l), 0.0, 1.0);
        let h = normalize(l + v);
        let al = max(rough * rough, 0.01);
        let nh = clamp(dot(n, h), 0.0, 1.0);
        let dd = nh * nh * (al * al - 1.0) + 1.0;
        let spec = al * al / (3.14159 * dd * dd) * 0.25;
        acc += f.g[s + 3].rgb * m * nl * (diff + f0 * spec) / (dist * dist);
    }
    return acc;
}

fn lights(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, diff: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    var acc = f.g[0].rgb * (diff + f0 * 0.3);
    let cnt = i32(f.g[1].x);
    for (var k = 0; k < 32; k++) {
        if (k >= cnt) { break; }
        acc += line_light(k, p, n, v, diff, f0, rough);
    }
    return acc + spots(p, n, v, diff, f0, rough);
}

// The draw's model matrix column j and translation (beams carry their
// apex, axis and spread in it).
fn mcol(j: i32) -> vec3<f32> {
    return vec3<f32>(d.m[0][j], d.m[1][j], d.m[2][j]);
}

// A beam: the light inside the cone x^2 + y^2 = z^2 (0 < z < 1, local),
// marched between where the view ray enters and leaves it. Drawn on the
// cone's back faces only, so each pixel marches once.
fn beam(i: VOut) -> vec3<f32> {
    let cx = mcol(0);
    let cy = mcol(1);
    let cz = mcol(2);
    let t0w = vec3<f32>(d.m[0].w, d.m[1].w, d.m[2].w);
    // Into the cone's own space (columns are axis * scale).
    let toloc = vec3<f32>(1.0 / dot(cx, cx), 1.0 / dot(cy, cy), 1.0 / dot(cz, cz));
    let ro_w = f.cam.xyz - t0w;
    let rd_w = i.wp - f.cam.xyz;
    let ro = vec3<f32>(dot(cx, ro_w), dot(cy, ro_w), dot(cz, ro_w)) * toloc;
    let rd = vec3<f32>(dot(cx, rd_w), dot(cy, rd_w), dot(cz, rd_w)) * toloc;
    // x^2 + y^2 - z^2 = 0 along ro + t rd, t in 0..1 (t = 1 is this face).
    let qa = rd.x * rd.x + rd.y * rd.y - rd.z * rd.z;
    let qb = 2.0 * (ro.x * rd.x + ro.y * rd.y - ro.z * rd.z);
    let qc = ro.x * ro.x + ro.y * ro.y - ro.z * ro.z;
    var t_in = 0.0;
    let disc = qb * qb - 4.0 * qa * qc;
    if (qc > 0.0 || ro.z < 0.0) {
        // Outside: enter at the cone's nearer crossing (or its cap).
        if (disc < 0.0) { return vec3<f32>(0.0); }
        let sq = sqrt(disc);
        let ta = (-qb - sq) / (2.0 * qa);
        let tb = (-qb + sq) / (2.0 * qa);
        t_in = 1.0;
        for (var c = 0; c < 2; c++) {
            let tt = select(tb, ta, c == 0);
            let z = ro.z + rd.z * tt;
            if (tt > 0.0 && tt < t_in && z > 0.0 && z < 1.0) { t_in = tt; }
        }
        if (ro.z > 1.0 && rd.z < 0.0) {
            let tc = (1.0 - ro.z) / rd.z;
            let pc = ro + rd * tc;
            if (tc < t_in && dot(pc.xy, pc.xy) <= 1.0) { t_in = tc; }
        }
    }
    let t_out = 1.0;
    if (t_in >= t_out) { return vec3<f32>(0.0); }
    let seg = length(rd_w) * (t_out - t_in);
    // Thin beams (mirror sparkles) need fewer samples.
    let thin = length(cx) < 0.06 * length(cz);
    let steps = select(16, 7, thin);
    let jit = h21(i.pos.xy + vec2<f32>(f.cam.w * 17.0, 0.0));
    let flow = f.g[1].y;
    var acc = 0.0;
    for (var s = 0; s < steps; s++) {
        let tt = mix(t_in, t_out, (f32(s) + jit) / f32(steps));
        let lp = ro + rd * tt;
        let z = max(lp.z, 1e-3);
        let q = lp.xy / z;
        let m = gobo_mix(d.p.y, d.p.w, d.e.w, q, d.p.z);
        let wp = f.cam.xyz + rd_w * tt;
        let cloud = 0.35 + 1.3 * smoothstep(0.2, 0.75, f3s(wp * 0.45 + vec3<f32>(flow * 0.05, -flow * 0.02, flow * 0.03)));
        let smoke = mix(1.0, cloud, f.g[10].x);
        // Brightest near the lens, spreading and thinning with distance.
        let fall = 1.0 / (0.25 + 6.0 * z * z) * smoothstep(1.0, 0.75, z) * smoothstep(0.0, 0.02, z);
        // Fade within a few metres of the lens, or a beam fills the frame.
        let near = smoothstep(1.5, 5.5, length(wp - f.cam.xyz));
        acc += m * smoke * fall * near;
    }
    return d.e.rgb * acc * seg / f32(steps) * 0.25;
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

// Two octaves: the beams' smoke, sampled many times a pixel.
fn f3s(q: vec3<f32>) -> f32 {
    return 0.65 * n3(q) + 0.35 * n3(q * 2.03 + 11.7);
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
    if (mode == 11) {
        // Back faces only (outward normals face away from the eye there).
        if (dot(n, v) > 0.0) { return vec4<f32>(0.0); }
        let fogb = exp(-length(f.cam.xyz - i.wp) / max(f.g[0].w, 1.0) * 0.5);
        return vec4<f32>(beam(i) * fogb * ACES_MATCH, 0.0);
    }
    if (mode == 12) {
        let nv = abs(dot(n, v));
        let fr = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
        let nn = select(-n, n, dot(n, v) > 0.0);
        let refl = lights(i.wp, nn, v, vec3<f32>(0.0), vec3<f32>(1.0), 0.04) * fr;
        let rim = d.e.rgb * pow(1.0 - nv, 4.0) * 0.3;
        return vec4<f32>((refl + rim) * ACES_MATCH, 0.0);
    }
    if (mode == 13) {
        let q = i.uv * 2.0 - 1.0;
        let r2 = dot(q, q);
        // e.w: a hard disc in the middle (a lens), 0 for a soft spot.
        let g = exp(-r2 * 9.0) + exp(-r2 * 60.0) * 1.5 + smoothstep(0.13, 0.1, r2) * d.e.w;
        return vec4<f32>(d.e.rgb * g * smoothstep(1.0, 0.7, r2) * ACES_MATCH, 0.0);
    }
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
        if (d.p.w > 0.5) {
            // Only the coloured gas feeds bloom. Drive the white centre from
            // the curved surface, so it stays narrow at peak kick and keeps
            // the same profile across palette stops. Clear alpha is one.
            let white = lit * smoothstep(0.0, 2.1, lv) * smoothstep(0.30, 0.94, core);
            return vec4<f32>(gas * ACES_MATCH * smoothstep(0.0, 0.58, core), 1.0 - white);
        }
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
        } else if (mode == 2 || mode == 14 || mode == 15) {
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
        if (mode == 14) {
            let fr = 0.6 + 0.4 * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0);
            let sheen = vec3<f32>(0.035, 0.037, 0.04) * (0.5 + 0.5 * n.y) + pal(0.6 + n.x * 0.2) * 0.012;
            // A mottled studio in the mirror (g[10].y its brightness): soft
            // boxes and dark gaps, so neighbouring tiles read silver to grey.
            let r = reflect(-v, n);
            let mott = smoothstep(0.3, 0.7, n3(r * 4.5 + vec3<f32>(7.0, 3.0, 1.0)));
            let studio = (0.06 + 0.94 * mott * mott) * (0.6 + 0.4 * r.y) * f.g[10].y;
            let env = mix(vec3<f32>(1.0), pal(0.55 + r.x * 0.15), 0.08) * studio;
            col += (em.rgb + sheen + env) * fr;
        }
    }
    let dist = length(f.cam.xyz - p);
    col *= exp(-dist / max(f.g[0].w, 1.0));
    // Unity's ACES is the full RRT+ODT; Trippin's is Narkowicz's fit, which
    // matches it only with a 0.6 exposure in front (neon_hall.wgsl).
    return vec4<f32>(col * ACES_MATCH, 1.0);
}
