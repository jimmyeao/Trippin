const ACES_MATCH: f32 = 0.6;
const TAU: f32 = 6.283185307;
struct Frame {
    vp: mat4x4<f32>,
    cam: vec4<f32>,
    g: array<vec4<f32>, 128>,
};
@group(0) @binding(0) var<uniform> f: Frame;

struct Full {
    @builtin(position) pos: vec4<f32>,
    @location(0) ray: vec3<f32>,
    @location(1) ndc: vec2<f32>,
};

// Clip Y points up. The rows already carry aspect, roll and FOV.
// Leave the ray unnormalised until after interpolation.
@vertex
fn vs_full(@builtin(vertex_index) id: u32, @builtin(instance_index) layer: u32) -> Full {
    let xy = vec2<f32>(f32(id & 1u), f32(id >> 1u)) * 4.0 - 1.0;
    let m = transpose(f.vp);
    let x = m[0].xyz;
    let y = m[1].xyz;
    let ray = m[3].xyz + x * (xy.x/dot(x,x)) + y * (xy.y/dot(y,y));
    return Full(vec4<f32>(xy,1.0-f32(layer),1.0),ray,xy);
}

fn pal(t: f32) -> vec3<f32> {
    let x = fract(t)*7.0;
    let k = min(i32(x),6);
    return mix(f.g[4+k].rgb,f.g[5+k].rgb,x-f32(k));
}

struct Draw {
    m: array<vec4<f32>,3>,
    nm: array<vec4<f32>,3>,
    p: vec4<f32>,
    e: vec4<f32>,
};
@group(0) @binding(1) var<uniform> d: Draw;
fn world(p: vec3<f32>) -> vec3<f32> {
    let a = vec4<f32>(p,1.0);
    return vec3<f32>(dot(d.m[0],a),dot(d.m[1],a),dot(d.m[2],a));
}
struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) k: f32,
};

fn hash2(p: vec2<f32>) -> f32 {
    let v = bitcast<vec2<u32>>(vec2<i32>(p))*vec2<u32>(1597334673u,3812015801u);
    var n = (v.x ^ v.y)*1597334673u;
    n = (n ^ (n >> 16u))*2246822519u;
    return f32((n ^ (n >> 13u)) & 0xffffffu)/16777216.0;
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = smoothstep(vec2<f32>(0.0),vec2<f32>(1.0),fract(p));
    return mix(mix(hash2(i),hash2(i+vec2<f32>(1.0,0.0)),t.x),
               mix(hash2(i+vec2<f32>(0.0,1.0)),hash2(i+1.0),t.x),t.y);
}

fn tube(i: V, freq: f32, phase: f32, white: f32, power: f32) -> vec3<f32> {
    let v = normalize(f.cam.xyz-i.wp);
    let nv = saturate(abs(dot(normalize(i.n+1e-7),v)));
    let core = pow(nv,power);
    let halo = pow(1.0-nv,1.5)*0.35+nv*0.25;
    let packets = pow(0.5+0.5*sin(i.uv.x*TAU*freq+phase),4.0);
    let pulse = 0.62+0.88*packets;
    let c = pal(i.uv.y);
    let rgb = c*c*(halo+core*1.6)+core*white*(0.5+0.5*pulse);
    return rgb*pulse*i.k*f.g[0].y*smoothstep(3.0,6.0,distance(i.wp,f.cam.xyz));
}
@vertex
fn vs_main(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>) -> V {
    return V(f.vp*vec4<f32>(p,1.0),p,normalize(n+1e-7),uv,length(n));
}
@fragment
fn fs_main(i: V) -> @location(0) vec4<f32> {
    return vec4<f32>(tube(i,4.0,f.g[0].x*0.3,0.52,5.0)*ACES_MATCH,0.0);
}

@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    let d = normalize(i.ray);
    let q = d.xy*3.0+vec2<f32>(0.02,0.01)*f.g[0].x;
    let smoke = 0.7*noise(q)+0.3*noise(q*2.3);
    let horizon = exp(-d.y*d.y*10.0);
    return vec4<f32>(pal(0.15+d.x*0.2)*horizon*smoke*0.045*ACES_MATCH,1.0);
}
