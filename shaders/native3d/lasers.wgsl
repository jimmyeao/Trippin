// GearKit truss and housings, in stage metres.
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

@fragment fn fs_main(i: V) -> @location(0) vec4f {
    return vec4f(gear(i)*ACES_MATCH, 1.0);
}

struct Full { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> Full {
    let uv = vec2f(f32((i<<1u)&2u), f32(i&2u));
    return Full(vec4f(uv*2.0-1.0, 1.0, 1.0), vec2f(uv.x, 1.0-uv.y));
}
fn ray(uv: vec2f) -> vec3f {
    let m = transpose(f.view_proj);
    let xy = (uv*2.0-1.0)*vec2f(1.0, -1.0);
    return m[3].xyz+m[0].xyz*xy.x/dot(m[0].xyz, m[0].xyz)+m[1].xyz*xy.y/dot(m[1].xyz, m[1].xyz);
}

@group(0) @binding(2) var noise: texture_3d<f32>;
@group(0) @binding(3) var wrap_smp: sampler;
@group(0) @binding(4) var light_out: texture_storage_3d<rgba16float, write>;
@group(0) @binding(5) var light_vol: texture_3d<f32>;
@group(0) @binding(6) var clamp_smp: sampler;
@group(1) @binding(0) var scene: texture_depth_2d;
const lo = vec3f(-14.0, 0.0, -32.0);
const span = vec3f(28.0, 10.0, 38.0);
fn origin(i: u32) -> vec3f { return f.g[26u+i/14u].xyz; }
fn colour(i: u32) -> vec3f { return f.g[23u+i%2u].rgb; }
fn beam(i: u32) -> vec4f { return f.g[32u+i]; }

// gfx's third channel is the smooth periodic field. Offset the second
// octave and the fine detail so they do not share their extrema.
fn density(p: vec3f) -> f32 {
    let q = (p-f.g[0].xyz)/26.0;
    let a = textureSampleLevel(noise, wrap_smp, q, 0.0).b;
    let b = textureSampleLevel(noise, wrap_smp, q*2.7+0.37, 0.0).b;
    return saturate((0.62*a+0.38*b-0.47)/0.17)*exp(-max(0.0, p.y)/3.2)*f.g[0].w;
}
@compute @workgroup_size(4, 4, 4) fn splat(@builtin(global_invocation_id) id: vec3u) {
    let p = lo+(vec3f(id)+0.5)/vec3f(96.0, 32.0, 120.0)*span;
    var rgb = vec3f(0.0);
    for (var j = 0u; j<6u; j++) {
        let o = p-origin(j*14u);
        for (var k = 0u; k<14u; k++) {
            let i = j*14u+k;
            let d = beam(i);
            let q = o-d.xyz*clamp(dot(o, d.xyz), 0.0, 40.0);
            let r = dot(q, q);
            rgb += colour(k)*1.7*d.w*(exp(-r/0.18)+0.022*exp(-r/2.42));
        }
    }
    textureStore(light_out, id, vec4f(rgb, density(p)));
}
@fragment fn fs_smoke(i: Full) -> @location(0) vec4f {
    let ro = f.cam.xyz;
    let dir = ray(i.uv);
    let rd = normalize(dir);
    let depth = textureLoad(scene, vec2i(i.pos.xy), 0);
    // Invert the actual projection so the endpoint follows any changes
    // to the native camera's near and far planes.
    let m = transpose(f.view_proj);
    let scale = dot(m[2].xyz, m[3].xyz);
    let limit = length(dir)*(scale*m[3].w-m[2].w)/max(scale-depth, 1e-6);
    let inv = 1.0/select(rd, vec3f(1e-5), abs(rd)<vec3f(1e-5));
    let a = (lo-ro)*inv;
    let b = (lo+span-ro)*inv;
    let l = min(a, b); let h = max(a, b);
    let t0 = max(max(l.x, l.y), max(l.z, 0.0));
    let t1 = min(min(h.x, h.y), min(h.z, limit));
    if t1<=t0 { return vec4f(0.0); }
    let dt = (t1-t0)/24.0;
    // No temporal resolve here. Dither the samples across pixels, keeping
    // them fixed between frames so the smoke moves only with wind and light.
    let jitter = fract(52.9829189*fract(dot(i.pos.xy, vec2f(0.06711056, 0.00583715))));
    var trans = 1.0;
    var col = vec3f(0.0);
    for (var k = 0; k<24; k++) {
        let t = t0+(f32(k)+jitter)*dt;
        let p = ro+rd*t;
        let value = textureSampleLevel(light_vol, clamp_smp,(p-lo)/span, 0.0);
        var d = value.a*smoothstep(4.0, 9.5, t);
        if d<0.001 { continue; }
        let fine = textureSampleLevel(noise, wrap_smp,(p-1.6*f.g[0].xyz)*(3.0/26.0)+0.53, 0.0).b;
        d *= saturate((fine-0.28)*2.2)*1.5;
        let light = min(value.rgb, vec3f(2.5))+vec3f(0.018, 0.020, 0.032)*(0.6+1.6*pal(0.62+p.x*0.012));
        let s = 1.0-exp(-d*0.55*dt);
        col += trans*s*light;
        trans *= 1.0-s;
        if trans<0.03 { break; }
    }
    return vec4f(col*ACES_MATCH,(1.0-trans)*0.55);
}

struct Scan {
    @builtin(position) pos: vec4f, @location(0) wp: vec3f,
    @location(1) uv: vec2f, @location(2) col: vec4f
}
fn quad(v: u32) -> vec2f {
    return array(vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0))[v%6u];
}
@vertex fn vs_sheet(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Scan {
    let uv = quad(v);
    let s = (f32(v/6u)+uv.x)*0.25;
    let last = i%14u==13u;
    let j = select(i+1u, i-13u, last);
    let a = beam(i); let b = beam(j);
    let angle = max(0.0001, acos(clamp(dot(a.xyz, b.xyz), -1.0, 1.0)));
    let dir = normalize(a.xyz*sin(angle*(1.0-s))+b.xyz*sin(angle*s));
    let w = f.g[1].x*select(1.0, f.g[1].z, last);
    let t = mix(0.3, 40.0, uv.y);
    let p = origin(i)+dir*t;
    let col = vec4f(mix(colour(i), colour(j), s), mix(a.w, b.w, s)*0.22*w);
    let clip = select(vec4f(2.0, 2.0, 2.0, 1.0), f.view_proj*vec4f(p, 1.0), w>0.0001);
    return Scan(clip, p, vec2f(s, t), col);
}
// Widen the exclusion zone toward the corners. A long grazing
// crossing there used to read as a strip stuck to the camera.
fn lens_fade(wp: vec3f) -> f32 {
    let clip = f.view_proj * vec4f(wp, 1.0);
    let ndc = abs(clip.xy) / max(0.001, clip.w);
    let margin = 3.3 * smoothstep(0.57, 1.0, max(ndc.x, ndc.y));
    return smoothstep(4.4, 9.6, distance(wp, f.cam.xyz) - margin);
}
@fragment fn fs_sheet(i: Scan) -> @location(0) vec4f {
    let v = f.cam.xyz-i.wp;
    let n = normalize(cross(dpdx(i.wp), dpdy(i.wp))+1e-6);
    let edge = min(4.0, 1.0/(abs(dot(n, normalize(v)))+0.15));
    let smoke = 0.08+1.25*saturate(density(i.wp)*1.6);
    let t = i.uv.y;
    let fade = lens_fade(i.wp)*(1.0-smoothstep(26.0, 38.0, t))*smoothstep(0.0, 0.6, t);
    return vec4f(i.col.rgb*(i.col.a*smoke*edge*fade*ACES_MATCH/(1.0+0.22*t)), 0.0);
}
@vertex fn vs_beam(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Scan {
    let uv = quad(v);
    let o = origin(i);
    let d = beam(i);
    let cp = f.cam.xyz-o;
    let near = length(cp-d.xyz*clamp(dot(cp, d.xyz), 0.0, 40.0));
    let lens = smoothstep(1.7, 5.7, near);
    let side = normalize(cross(d.xyz, cp)+1e-6);
    let x = (uv.x*2.0-1.0)*3.0;
    let t = uv.y*40.0;
    let p = o+d.xyz*t+side*x*(0.010+0.0015*t);
    return Scan(f.view_proj*vec4f(p, 1.0), p, vec2f(x, uv.y), vec4f(colour(i), 1.7*d.w*lens*f.g[1].y));
}
@fragment fn fs_beam(i: Scan) -> @location(0) vec4f {
    let x = i.uv.x*i.uv.x;
    let core = exp(-x*3.5);
    let c = i.col.rgb*(core*3.0+0.35*exp(-x*0.9))+core*0.55;
    let smoke = mix(1.0, 0.06+2.3*saturate(density(i.wp)*1.4), 0.9);
    let fade = smoothstep(0.0, 0.02, i.uv.y)*(1.0-smoothstep(0.9, 1.0, i.uv.y))*lens_fade(i.wp);
    return vec4f(c*(smoke*fade*i.col.a*ACES_MATCH), 0.0);
}
