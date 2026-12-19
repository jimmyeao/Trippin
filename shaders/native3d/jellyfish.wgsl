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
fn bell(uv: vec2<f32>) -> vec3<f32> {
    let v = uv.y;
    let a = uv.x*TAU;
    let squeeze = 1.0-0.3*d.p.y*smoothstep(0.25,1.0,v);
    let frill = 1.0+0.05*sin(a*16.0+d.p.w*3.0+d.e.x*9.0)*v*v*v*v;
    let r = sin(v*1.3)*squeeze*frill;
    let y = cos(v*1.3)*(1.0+0.2*d.p.y)-0.25*v*v*d.p.y;
    return vec3<f32>(cos(a)*r,y,sin(a)*r);
}
@vertex
fn vs_main(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>) -> V {
    if (d.p.x<0.5) {
        return V(f.vp*vec4<f32>(p,1.0),p,normalize(n+1e-7),uv,length(n));
    }
    let q = bell(uv);
    let wp = world(q);
    let du = bell(uv+vec2<f32>(0.005,0.0))-q;
    let dv = bell(uv+vec2<f32>(0.0,0.005))-q;
    let local = normalize(cross(dv,du)+vec3<f32>(0.0,1e-8,0.0));
    let normal = vec3<f32>(dot(d.nm[0].xyz,local),dot(d.nm[1].xyz,local),dot(d.nm[2].xyz,local));
    return V(f.vp*vec4<f32>(wp,1.0),wp,normal,uv,0.0);
}
@fragment
fn fs_main(i: V) -> @location(0) vec4<f32> {
    if (d.p.x<0.5) {
        return vec4<f32>(tube(i,3.0,f.g[0].x*0.8,0.25,3.5)*0.85*ACES_MATCH,0.0);
    }
    let u = i.uv.x;
    let v = i.uv.y;
    let nv = saturate(abs(dot(normalize(i.n),normalize(f.cam.xyz-i.wp))));
    let c = pal(d.p.z);
    let canal = pow(abs(cos(u*TAU*4.0)),60.0)*smoothstep(0.1,0.4,v);
    let spot = smoothstep(0.75,1.0,abs(cos(u*TAU*2.0+0.4)));
    let dy = (v-0.38)/0.09;
    let rim = smoothstep(0.86,0.97,v)*(1.0-smoothstep(0.985,1.0,v));
    let dots = pow(abs(sin(u*TAU*12.0)),8.0);
    var col = c*(0.05+0.75*pow(1.0-nv,2.5)+0.35*canal);
    col += pal(d.p.z+0.12)*spot*exp(-dy*dy)*0.6;
    col += mix(c,vec3<f32>(1.0),0.3)*rim*(0.4+1.6*dots*(0.6+0.4*sin(d.p.w*4.0+u*30.0)));
    return vec4<f32>(col*d.e.y*ACES_MATCH,0.0);
}

@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    let up = normalize(i.ray).y;
    let q = i.ndc-vec2<f32>(0.25+f.g[0].z*0.15,2.6);
    let az = atan2(q.x,-q.y);
    let t = f.g[0].x*2.0;
    let s = sin(az*26.0+sin(az*9.0+t*0.15)*1.2)*0.5+0.5;
    let fall = saturate(1.0+q.y/4.2);
    var c = mix(vec3<f32>(0.0,0.004,0.012),vec3<f32>(0.01,0.07,0.11),saturate(up*0.9+0.35));
    c += vec3<f32>(0.05,0.16,0.2)*pow(s,4.0)*fall*fall*(0.7+0.3*sin(t*0.6+az*13.0));
    c += pal(f.g[0].w)*0.012*saturate(0.6-up);
    return vec4<f32>(c*(0.9+0.2*f.g[2].w)*ACES_MATCH,1.0);
}
