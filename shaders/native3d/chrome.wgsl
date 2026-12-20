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

@group(1) @binding(0) var samp: sampler;
@group(1) @binding(2) var studio: texture_2d<f32>;
@group(1) @binding(3) var neon: texture_2d<f32>;

fn room(r: vec3<f32>, lod: f32) -> vec3<f32> {
    let pitch = acos(clamp(r.y,-1.0,1.0))*2.0/TAU;
    let uv = vec2<f32>(atan2(r.x,r.z+1e-6)/TAU+0.5+f.g[0].w,clamp(pitch,0.002,0.998));
    let c = mix(textureSampleLevel(studio,samp,uv,lod).rgb,textureSampleLevel(neon,samp,uv,lod).rgb,f.g[1].z);
    let l = dot(c,vec3<f32>(0.299,0.587,0.114));
    return c*(0.35+2.6*l*l)*f.g[0].z;
}

fn field(p: vec3<f32>) -> f32 {
    var d = 1e4;
    let k = f.g[0].y;
    for (var j=0; j<i32(f.g[0].x); j++) {
        let b = f.g[20+j];
        let e = length(p-b.xyz)-b.w;
        let h = max(k-abs(d-e),0.0);
        d = min(d,e)-h*h*(0.25/k);
    }
    return d;
}

// Intersect the inflated blob bounds first, even for reflected rays.
// A polynomial smooth union lies within one smoothing radius of a blob.
fn trace(ro: vec3<f32>, rd: vec3<f32>, limit: f32, steps: i32) -> f32 {
    var start = limit;
    var stop = 0.0;
    for (var j=0; j<i32(f.g[0].x); j++) {
        let b = f.g[20+j];
        let q = b.xyz-ro;
        let r = b.w+f.g[0].y+0.1;
        let t = dot(q,rd);
        let d = r*r-dot(q,q)+t*t;
        if (d>0.0) {
            start = min(start,t-sqrt(d));
            stop = max(stop,t+sqrt(d));
        }
    }
    var t = max(0.0,start);
    for (var j=0; j<steps && t<min(stop,limit); j++) {
        let d = field(ro+rd*t);
        if (d<max(0.001,t*0.00065)) { return t; }
        t += d*0.94;
    }
    return -1.0;
}

struct Hit { ray: vec3<f32>, tint: vec3<f32>, normal: vec3<f32> };
fn metal(p: vec3<f32>, rd: vec3<f32>) -> Hit {
    // Differentiate the smooth union during the colour pass. This saves
    // four more field evaluations per bounce.
    var n = vec3<f32>(0.0);
    var colour = vec3<f32>(0.0);
    var d = 1e4;
    for (var j=0; j<i32(f.g[0].x); j++) {
        let b = f.g[20+j];
        let v = p-b.xyz;
        let e = length(v)-b.w;
        let k = f.g[0].y;
        let h = saturate(0.5+0.5*(d-e)/k);
        n = mix(n,normalize(v+1e-7),h);
        colour = mix(colour,f.g[30+j].rgb,h);
        d = mix(d,e,h)-h*(1.0-h)*k;
    }
    n = normalize(n+1e-7);
    let edge = 1.0-saturate(dot(-rd,n));
    let film = 0.5+0.5*cos(TAU*(edge*2.2+f.g[0].w*0.4+vec3<f32>(0.0,0.33,0.67)));
    let tint = mix(vec3<f32>(1.0),colour*1.6,f.g[1].y)*mix(vec3<f32>(1.0),film*1.8,f.g[1].x*edge);
    return Hit(reflect(rd,n),mix(tint*0.75,vec3<f32>(1.0),pow(edge,5.0)),n);
}
fn shade(hit: Hit) -> vec3<f32> {
    let fill = mix(0.32,1.0,smoothstep(-0.45,0.08,hit.ray.y));
    return room(hit.ray,0.6)*hit.tint*fill;
}
@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    let ro = f.cam.xyz;
    let rd = normalize(i.ray);
    let t = trace(ro,rd,length(ro)+25.0,64);
    var col: vec3<f32>;
    if (t>=0.0) {
        let p = ro+rd*t;
        let a = metal(p,rd);
        let q = p+a.normal*0.04;
        let bounce = trace(q,a.ray,30.0,24);
        if (bounce>0.0) {
            col = shade(metal(q+a.ray*bounce,a.ray))*a.tint*0.85;
        } else { col = shade(a); }
    } else {
        // Both panoramas include their own glossy floor. A second plane
        // cuts the room in half and projects detached copies of the balls.
        col = room(rd,3.0)*mix(0.16,0.35,smoothstep(-0.48,0.04,rd.y));
    }
    return vec4<f32>(col*f.g[1].w*ACES_MATCH,1.0);
}
