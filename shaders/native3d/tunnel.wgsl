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

// Fixed bend and rib profiles in track space. Intersect concentric
// cylindrical sections iteratively, then filter the receding panel grid.
fn centre(z: f32) -> vec2<f32> {
    let s = z+f.g[0].y;
    let curve = vec2<f32>(sin(s*0.045),sin(s*0.037+1.7));
    let origin = vec2<f32>(sin(f.g[0].y*0.045),sin(f.g[0].y*0.037+1.7));
    return (curve-origin)*min(f.g[0].z, f.g[0].x*0.44);
}
fn pigment(t: f32) -> vec3<f32> {
    let c = pal(t);
    return c*c;
}
@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    let rd = normalize(i.ray);
    let a = max(dot(rd.xy,rd.xy),1e-5);
    let r = f.g[0].x;
    var t = min(320.0,r*inverseSqrt(a));
    for (var j=0; j<5; j++) {
        let c = centre(rd.z*t);
        let b = dot(rd.xy,c);
        t = min(320.0,(b+sqrt(max(0.0,b*b+a*(r*r-dot(c,c)))))/a);
    }
    let rel = rd.xy*t-centre(rd.z*t);
    let th = atan2(rel.y,rel.x+1e-6)/TAU+0.5;
    let z = t*rd.z+f.g[0].y;
    let uv = vec2<f32>(th*32.0,z*0.25);
    let cell = floor(uv);
    let k = min(31,i32(abs(cell.x+0.5-16.0)*2.0));
    let level = f.g[12+k/4][k%4];
    let w = max(fwidth(uv),vec2<f32>(0.001));
    let edge = 0.5-abs(fract(uv)-0.5);
    let line = 1.0-smoothstep(vec2<f32>(0.0),0.02+1.5*w,edge);
    let clarity = saturate(1.0-2.0*max(w.x,w.y));
    let mask = smoothstep(0.08,0.15,edge.x)*smoothstep(0.06,0.13,edge.y);
    let aperture = 1.0-smoothstep(0.0,0.09,fract(uv.y)-level*f.g[1].w);
    let panel = mix(0.24,mask*(0.16+aperture)*(0.25+0.9*hash2(cell)),clarity);
    let hue = f.g[1].y;
    let packet = pow(0.5+0.5*sin(z*0.35-f.g[1].x*3.0),3.0);
    let rail = (fract(th*8.0+0.5)-0.5)*15.0;
    let rib = pow(0.5+0.5*cos(z*TAU/14.0),38.0);
    var col = pigment(hue+th*0.3+z*0.002)*(0.02+panel*(0.25+level)*(0.5+0.7*packet));
    col += pigment(hue+0.5)*max(line.x,line.y)*clarity*(0.17+0.35*level);
    col += pigment(hue+0.15)*exp(-rail*rail)*(0.15+packet)*(0.4+f.g[2].x);
    col += pigment(hue+0.3)*rib*f.g[0].w*0.64*clarity;
    col = mix(pigment(hue+0.1)*0.05,col,exp(-t*0.016));
    col += pigment(hue+0.1)*exp((rd.z-1.0)*60.0)*0.75;
    col *= f.g[1].z;
    return vec4<f32>(col/(1.0+0.3*col)*ACES_MATCH,1.0);
}
