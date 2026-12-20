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

@group(1) @binding(0) var samp: sampler;
@group(1) @binding(2) var rose: texture_2d<f32>;

@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    let rd = normalize(i.ray);
    let h = rd.y;
    let t = f.g[0].x;
    let facing = pow(saturate(rd.z*0.5+0.5),6.0);
    let aurora = sin(rd.x*45.0+sin(h*19.0+t*0.17)*3.0+t*0.1);
    let cell = vec2<f32>(atan2(rd.z,rd.x)*180.0,h*290.0);
    let star = step(0.997,hash2(floor(cell)))*(1.0-smoothstep(0.02,0.32,length(fract(cell)-0.5)));
    var c = mix(vec3<f32>(0.008,0.059,0.075),vec3<f32>(0.002,0.006,0.021),smoothstep(0.0,0.42,h));
    c += vec3<f32>(0.02,0.15,0.18)*exp(-h*h*72.0)*facing;
    c += vec3<f32>(0.005,0.03,0.045)*pow(saturate(aurora),9.0)*smoothstep(0.02,0.23,h)*(1.0-smoothstep(0.4,0.72,h))*facing;
    c += star*vec3<f32>(0.55,0.8,0.85)*smoothstep(0.13,0.37,h);

    // The rose stays fixed beyond the last rib. Project its real plane
    // so the window keeps parallax as the camera travels up the aisle.
    let p = f.cam.xyz+rd*((98.0-f.cam.z)/max(rd.z,0.01));
    let q = vec2<f32>(p.x,27.0-p.y)/34.0;
    let uv = 0.5+q*0.5*(1.0-0.07*f.g[0].y);
    let glass = textureSample(rose,samp,clamp(uv,vec2<f32>(0.001),vec2<f32>(0.999)));
    let shimmer = 0.5+0.5*sin(q.x*6.0-q.y*10.0-t*0.65);
    let colour = glass.rgb*(1.25+shimmer*0.2+glass.rgb*0.3);
    c += pal(0.76)*exp(-dot(q,q)*0.82)*0.25;
    c = mix(c,colour,glass.a*(1.0-smoothstep(0.97,1.0,max(abs(q.x),abs(q.y)))));
    return vec4<f32>(c*ACES_MATCH,1.0);
}
fn sail(uv: vec2<f32>) -> vec4<f32> {
    let u = uv.x*2.0-1.0;
    let v = uv.y;
    let a = sin(v*TAU*0.5);
    let breadth = (0.35+0.85*a)*pow(max(0.0,1.0-v),0.45)+0.015;
    let fold = sin(v*14.0-f.g[0].x*1.55+u*2.6+d.e.x)*a*(0.35+1.2*f.g[2].y+1.8*f.g[0].y);
    let reach = (9.5+d.e.z*1.7)*v*v;
    let x = d.p.y*(u*d.p.w*breadth*(0.5+0.13*f.g[2].x+0.22*f.g[0].y)-reach)+fold*0.45;
    let z = sin(v*5.0+f.g[0].x*0.36+d.e.x)*v*v*3.2+(u*u-0.25)*(3.8+1.2*f.g[2].x+4.5*f.g[0].y)+fold*1.4+u*1.3;
    return vec4<f32>(x,v*d.p.z+fold*0.13,z,fold);
}
@vertex
fn vs_main(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>) -> V {
    var wp = world(p);
    var normal = n;
    var fold = 0.0;
    if (d.p.x==1.0) {
        let q = sail(uv);
        let e = vec2<f32>(0.006,0.0);
        let du = sail(saturate(uv+e.xy))-sail(saturate(uv-e.xy));
        let dv = sail(saturate(uv+e.yx))-sail(saturate(uv-e.yx));
        normal = normalize(cross(du.xyz,dv.xyz)+1e-7);
        wp = world(q.xyz);
        fold = q.w;
    } else if (d.p.x==2.0) {
        wp = vec3<f32>((uv.x-0.5)*340.0,-0.75,uv.y*340.0-55.0);
        let wave = sin(wp.z*0.22-f.g[0].x*1.4+wp.x*0.14)+sin(wp.x*0.29+wp.z*0.11+f.g[0].x);
        wp.y += wave*(0.06+0.14*f.g[0].z+0.35*f.g[0].y);
    }
    return V(f.vp*vec4<f32>(wp,1.0),wp,normal,uv,fold);
}
@fragment
fn fs_main(i: V) -> @location(0) vec4<f32> {
    let face = normalize(cross(dpdx(i.wp),dpdy(i.wp)));
    let n = normalize(i.n);
    let v = normalize(f.cam.xyz-i.wp);
    let rim = 1.0-saturate(abs(dot(n,v)));
    let t = f.g[0].x;
    let spec = saturate(dot(reflect(-v,n),normalize(vec3<f32>(-0.42,0.75,-0.5))));
    if (d.p.x==0.0) {
        let crest = pow(saturate(n.y),2.0);
        let inlay = pow(saturate(cos(i.uv.x*TAU)),22.0);
        var c = vec3<f32>(0.035,0.16,0.21)+vec3<f32>(0.035,0.15,0.19)*crest;
        c += vec3<f32>(0.17,0.74,0.87)*(0.7*pow(spec,12.0)+0.32*rim*rim+0.13*inlay);
        c += pal(0.63)*(0.035+0.035*sin(i.uv.y*37.0-f.g[0].w*0.045))*crest;
        return vec4<f32>(c*ACES_MATCH,1.0);
    }
    if (d.p.x==1.0) {
        let edge = pow(abs(i.uv.x*2.0-1.0),12.0);
        let veins = pow(saturate(cos(i.uv.x*40.0+i.uv.y*6.0+i.k*2.0)),28.0);
        let film = sin(i.uv.y*24.0+i.uv.x*6.0-t*2.5+i.k*1.7);
        let sheen = mix(vec3<f32>(0.02,0.11,0.19),pal(d.e.y+0.18),0.15);
        let r = pow(rim,2.5);
        var c = mix(vec3<f32>(0.004,0.026,0.05),pal(d.e.y),0.16)*(0.7+0.25*film);
        c += sheen*(0.22+0.95*r+veins*0.16+r*r*0.65);
        c += vec3<f32>(0.23,0.86,1.0)*(edge*(0.4+0.18*f.g[2].z)+pow(spec,25.0)*0.85);
        let alpha = (0.43+r*0.27+edge*0.13)*smoothstep(0.0,0.055,i.uv.y)*(1.0-smoothstep(0.94,1.0,i.uv.y));
        return vec4<f32>(c*ACES_MATCH,alpha);
    }
    let fres = pow(1.0-saturate(abs(dot(face,v))),3.0);
    let x = i.wp.x;
    let z = i.wp.z;
    let row = clamp(round(z/24.0),0.0,3.0);
    let q = vec2<f32>(abs(x)-12.0-fract(row*0.5)*5.0,z-row*24.0);
    let current = z*0.2-t*2.6;
    let waves = sin(current+x*0.9+sin(z*0.17))*sin(x*0.38-current*0.45);
    let streak = pow(saturate(waves),7.0)*(0.14+0.6*fres)*(1.0+1.1*f.g[0].y);
    let a = vec2<f32>(x*0.22+sin(z*0.17)*0.6,z*0.13-t*0.09);
    let broken = smoothstep(0.15,0.4,noise(a)*noise(a*2.1+4.3));
    var c = vec3<f32>(0.003,0.019,0.029)+vec3<f32>(0.015,0.1,0.14)*fres;
    c += mix(vec3<f32>(0.025,0.23,0.29),pal(0.52),0.28)*exp(-dot(q,q)*0.014)*(0.36+streak);
    c += vec3<f32>(0.025,0.2,0.27)*exp(-x*x*0.03)*(0.1+broken*0.6)*(0.4+0.6*fres);
    return vec4<f32>(c*ACES_MATCH,(0.42+0.3*fres)*(1.0-smoothstep(120.0,260.0,distance(f.cam.xyz,i.wp))));
}

struct Mist {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};
@fragment
fn fs_add(i: Full) -> Mist {
    // Project mist at the waterline. The opaque vaults must occlude it.
    if (i.ray.y>=-0.001) { discard; }
    let p = f.cam.xyz+i.ray*((-0.25-f.cam.y)/i.ray.y);
    let uv = abs((p.xz-vec2<f32>(0.0,46.0))/vec2<f32>(50.0,72.5));
    let fade = 1.0-smoothstep(0.48,1.0,max(uv.x,uv.y));
    let haze = smoothstep(0.36,0.68,noise(p.xz*0.055+f.g[0].w*vec2<f32>(0.009,-0.006)));
    let c = mix(vec3<f32>(0.025,0.1,0.13),pal(0.58),0.24);
    let clip = f.vp*vec4<f32>(p,1.0);
    return Mist(vec4<f32>(c*haze*fade*0.1*ACES_MATCH,0.0),saturate(clip.z/clip.w));
}
