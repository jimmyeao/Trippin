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

fn night(rd: vec3<f32>) -> vec3<f32> {
    let hue = f.g[0].x;
    let moon = normalize(vec3<f32>(0.0,0.3,1.0));
    let a = distance(rd,moon);
    let maria = 0.72+0.28*noise(rd.xy*27.0);
    let disc = 1.0-smoothstep(0.088,0.091,a);
    let star = rd.xy*vec2<f32>(270.0,210.0);
    let seed = hash2(floor(star));
    let pin = step(0.974,seed)*(1.0-smoothstep(0.02,0.35,length(fract(star)-0.5)));
    var c = mix(pal(hue)*0.12,vec3<f32>(0.002,0.004,0.012)+pal(hue+0.5)*0.012,smoothstep(0.0,0.5,rd.y));
    c += mix(vec3<f32>(1.0),pal(hue+0.1),0.25)*1.05*maria*disc;
    c += pal(hue+0.05)*(exp(-a*5.0)*0.22+exp(-a*20.0)*0.45)*(0.6+f.g[2].x);
    c += pin*smoothstep(0.03,0.4,rd.y)*(0.5+f.g[2].z)*(0.7+0.3*sin(f.g[0].z*0.4+seed*160.0));
    return c*f.g[0].y;
}
fn expose(c: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(c/(1.0+0.3*c)*ACES_MATCH,1.0);
}
@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    return expose(night(normalize(i.ray)));
}
@vertex
fn vs_main(@location(2) uv: vec2<f32>) -> V {
    let p = vec2<f32>((uv.x-0.5)*320.0,uv.y*300.0);
    var h = 0.0;
    var slope = vec2<f32>(0.0);
    // Differentiate the eight swells alongside height instead of
    // evaluating the entire field four more times at every pixel.
    for (var j=0; j<8; j++) {
        let wave = f.g[20+j];
        let ph = dot(p,wave.xy)-wave.z;
        let a = 0.5+0.5*sin(ph);
        let b = pow(a,0.8);
        h += wave.w*(2.0*a*b-1.0);
        slope += wave.xy*(1.8*wave.w*b*cos(ph));
    }
    let q = p-vec2<f32>(0.0,55.0);
    let r = length(q);
    let delta = vec4<f32>(r)-f.g[28];
    let rim = f.g[29]*exp(-delta*delta*0.04);
    let crest = rim*cos(delta*0.9);
    h += dot(crest,vec4<f32>(1.0));
    slope -= q/max(r,0.001)*dot(0.08*delta*crest+0.9*rim*sin(delta*0.9),vec4<f32>(1.0));
    let edge = smoothstep(0.0,15.0,p.y)*(1.0-smoothstep(0.76,1.0,max(uv.y,abs(uv.x*2.0-1.0))));
    let wp = vec3<f32>(p.x,h*edge,p.y);
    let n = normalize(vec3<f32>(-slope.x*edge,1.0,-slope.y*edge));
    return V(f.vp*vec4<f32>(wp,1.0),wp,n,uv,h);
}
@fragment
fn fs_main(i: V) -> @location(0) vec4<f32> {
    let n = normalize(i.n);
    let v = normalize(f.cam.xyz-i.wp);
    let r = reflect(-v,n);
    let fres = 0.02+0.98*pow(1.0-saturate(dot(n,v)),5.0);
    let sky = night(vec3<f32>(r.x,abs(r.y),r.z));
    let h = i.k/max(f.g[0].w,0.001);
    let body = pal(f.g[0].x)*0.03+pal(f.g[0].x+0.1)*pow(saturate(0.5+h*0.5),3.0)*0.12*(0.5+1.5*f.g[2].y);
    let foam = smoothstep(0.8,1.4,length(n.xz)/max(n.y,0.2)+h*0.3)*(0.3+1.5*f.g[2].z);
    let c = mix(body,sky,fres)+(1.0+pal(f.g[0].x+0.2))*foam*0.125;
    let visibility = exp(-pow(distance(i.wp,f.cam.xyz)/130.0,1.5))*(1.0-smoothstep(0.78,1.0,max(i.uv.y,abs(i.uv.x*2.0-1.0))));
    return expose(mix(pal(f.g[0].x)*0.12*f.g[0].y,c,visibility));
}
