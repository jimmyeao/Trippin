// HqGear's plain metal/dielectric subset, plus HqPixelBar lenses.
const ACES_MATCH: f32 = 0.6;
struct Frame {
    view_proj: mat4x4<f32>,
    cam: vec4<f32>,
    g: array<vec4<f32>, 128>,
};
@group(0) @binding(0) var<uniform> f: Frame;

fn pal(t: f32) -> vec3<f32> {
    let x = fract(t) * 7.0;
    let k = min(i32(x), 6);
    return mix(f.g[4 + k].rgb, f.g[5 + k].rgb, x - f32(k));
}

// The vertex stream is followed by one DrawU per instance.
struct Instance {
    @location(3) x: vec4<f32>, @location(4) y: vec4<f32>, @location(5) z: vec4<f32>,
    @location(6) nx: vec4<f32>, @location(7) ny: vec4<f32>, @location(8) nz: vec4<f32>,
    @location(9) p: vec4<f32>, @location(10) e: vec4<f32>,
};
struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) p: vec4<f32>,
    @location(4) @interpolate(flat) e: vec4<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>, d: Instance) -> V {
    let a = vec4<f32>(pos, 1.0);
    let wp = vec3<f32>(dot(d.x, a), dot(d.y, a), dot(d.z, a));
    let normal = vec3<f32>(dot(d.nx.xyz, n), dot(d.ny.xyz, n), dot(d.nz.xyz, n));
    return V(f.view_proj * vec4<f32>(wp, 1.0), wp, normal, uv, d.p, d.e);
}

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


fn env(r: vec3<f32>) -> vec3<f32> {
    let h = normalize(r.xz + 0.0001);
    var c = vec3<f32>(0.006, 0.006, 0.008) + f.g[20].rgb * pow(saturate(r.y), 6.0);
    for (var k = 21; k <= 22; k++) {
        let lamp = f.g[k];
        let a = saturate(dot(h, vec2<f32>(sin(lamp.w), cos(lamp.w))));
        c += lamp.rgb * pow(a, 8.0) * exp(-18.0 * r.y * r.y);
    }
    return c * select(1.0, 0.3, r.y < -0.1);
}

fn gear(i: V) -> vec3<f32> {
    let n = normalize(i.n);
    let v = normalize(f.cam.xyz - i.wp);
    let nv = saturate(dot(n, v));
    let metal = i.e.w;
    let rough = i.p.w;
    let f0 = mix(vec3<f32>(0.04), i.p.rgb, metal);
    let diff = i.p.rgb * (1.0 - metal);
    let a = max(0.002, rough * rough);
    var col = i.e.rgb;
    for (var k = 0; k < 4; k++) {
        let lamp = f.g[12 + k];
        let lv = lamp.xyz - i.wp;
        let d2 = max(dot(lv, lv), 0.0001);
        let l = lv * inverseSqrt(d2);
        let nl = saturate(dot(n, l));
        let att = lamp.w * lamp.w / (d2 + lamp.w * lamp.w * 0.05);
        let h = normalize(l + v + 1e-6);
        let nh = saturate(dot(n, h));
        let den = (1.0 - nh * nh) + a * a * nh * nh;
        let ggx = a * a / (3.14159 * den * den);
        let fres = f0 + (1.0 - f0) * pow(1.0 - saturate(dot(h, v)), 5.0);
        let vis = 0.25 / max(max(nl, nv), 0.1);
        // Bound subpixel pinpoints on the mirror bevels.
        col += f.g[16 + k].rgb * att * nl * (diff / 3.14159 + min(ggx, 24.0) * fres * vis);
    }
    let refl = mix(env(reflect(-v, n)), f.g[20].rgb * 0.3 + 0.012, saturate(rough * 1.3));
    let fres = f0 + (1.0 - f0) * pow(1.0 - nv, 5.0) * (1.0 - rough);
    return col + refl * fres + diff * 0.02;
}

@fragment
fn fs_main(i: V) -> @location(0) vec4<f32> {
    if (i.p.w < 0.0) {
        let q = i.uv - 0.5;
        let lens = 1.0 - smoothstep(0.33, 0.45, max(abs(q.x), abs(q.y)));
        let spill = 0.18 * (i.p.x * saturate(-q.y * 2.0) + i.p.z * saturate(q.y * 2.0));
        let c = i.e.rgb * (i.p.y * (3.2 * lens + 0.35) + spill) + 0.012 * (0.6 + 0.4 * lens);
        return vec4<f32>(c * ACES_MATCH, 1.0);
    }
    if (i.p.w == 0.0) {
        let q = i.wp.xy * 0.012 + f.g[3].x * vec2<f32>(0.03, 0.015);
        let edge = min(i.uv, 1.0 - i.uv);
        let fade = smoothstep(0.0, 0.25, min(edge.x, edge.y));
        let smoke = noise2(q) * 0.6 + noise2(q * 2.1) * 0.4;
        let c = pal(i.p.y + i.uv.x * 0.3) * smoke * fade * i.p.z * f.g[3].y * 0.4;
        return vec4<f32>(c * ACES_MATCH, 0.0);
    }
    return vec4<f32>(gear(i) * ACES_MATCH, 1.0);
}
