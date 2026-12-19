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

@group(1) @binding(0) var samp: sampler;
@group(1) @binding(1) var volume: texture_3d<f32>;
const LIGHT = vec3<f32>(-0.5185,0.674,0.5703);

@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    let rd = normalize(i.ray);
    let bg = mix(vec3<f32>(0.004,0.006,0.012),vec3<f32>(0.03,0.045,0.07),saturate(rd.y*1.5+0.4));
    let sb = saturate(dot(rd,LIGHT));
    return vec4<f32>((bg+0.05*pow(sb,6.0)+0.08*pow(sb,40.0))*f.g[1].y*ACES_MATCH,1.0);
}
fn bounds(ro: vec3<f32>, inv: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> vec2<f32> {
    let a = (lo-ro)*inv;
    let b = (hi-ro)*inv;
    let l = min(a,b);
    let h = max(a,b);
    return vec2<f32>(max(0.0,max(max(l.x,l.y),l.z)),min(min(h.x,h.y),h.z));
}
fn density(p: vec3<f32>, width: f32, sh: vec4<f32>, reach: f32, axis: vec2<f32>) -> f32 {
    let time = f.g[0].y;
    let a = textureSampleLevel(volume,samp,(p*0.9+vec3<f32>(0.0,time*0.15,0.0))/16.0,0.0);
    let b = textureSampleLevel(volume,samp,(p*2.3+vec3<f32>(5.1,0.0,9.7))/16.0,0.0);
    // The renderer volume packs Perlin-Worley, Worley, smooth Perlin
    // and fine Worley. Re-centre their different means before warping.
    let w = clamp(((a.rgb+0.4*b.rgb)/1.4-vec3<f32>(0.31,0.55,0.5))*3.5,vec3<f32>(-1.0),vec3<f32>(1.0));
    let q = p+w*reach;
    let v = q.xz/max(length(q.xz),0.001);
    let v2 = vec2<f32>(v.x*v.x-v.y*v.y,2.0*v.x*v.y);
    let lobes = vec2<f32>(v2.x*v2.x-v2.y*v2.y,2.0*v2.x*v2.y);
    let lobe = 0.5+0.5*dot(lobes,axis);
    let sag = lobe*lobe*sh.z;
    let delta = vec2<f32>(length(q.xz)-sh.x,q.y+sag);
    let ring = 1.0-smoothstep(0.0,sh.y,length(delta));
    let veil = saturate(1.0-abs(delta.x)/(sh.y*0.6))*step(-sag,q.y)*step(q.y,0.0)*lobe*lobe*0.45;
    let stem = saturate(1.0-length(p.xz+w.xz*min(reach,0.42))/width)*step(0.0,p.y)*0.35;
    return saturate(max(ring,veil)*1.35-b.a*0.36)+stem;
}

@fragment
fn fs_alpha(i: Full) -> @location(0) vec4<f32> {
    let rd = normalize(i.ray);
    let inv = 1.0/select(rd,vec3<f32>(1e-6),abs(rd)<vec3<f32>(1e-6));
    let jitter = hash2(floor(i.pos.xy));
    let phase = 0.35+0.2267/pow(max(0.18,1.3025-1.1*dot(rd,LIGHT)),1.5);
    var light = vec3<f32>(0.0);
    var transmission = vec3<f32>(1.0);
    for (var j=0; j<i32(f.g[0].x); j++) {
        let drop = f.g[20+j];
        let sh = f.g[28+j];
        let dye = f.g[36+j];
        let ro = f.cam.xyz-drop.xyz;
        let reach = (0.12+0.12*drop.w)*f.g[0].w;
        let radius = sh.x+sh.y+reach*1.42;
        let top = 9.0-drop.y;
        let stem = (0.05+0.02*drop.w)*sh.w;
        let neck = stem+min(reach,0.42);
        // Skip the empty gap between unrelated plumes. The narrow stem
        // has its own box, otherwise the whole water column pays.
        let head = bounds(ro,inv,vec3<f32>(-radius,-sh.z-sh.y-reach,-radius),
            vec3<f32>(radius,min(top,sh.y+reach),radius));
        let tail = bounds(ro,inv,vec3<f32>(-neck,0.0,-neck),vec3<f32>(neck,top,neck));
        var lo = head.x;
        var hi = head.y;
        if (tail.y>tail.x) {
            if (hi<=lo) { lo=tail.x; hi=tail.y; }
            else { lo=min(lo,tail.x); hi=max(hi,tail.y); }
        }
        if (hi<=lo) { continue; }
        let step_len = max(0.085,(hi-lo)/26.0);
        var t = lo+jitter*step_len;
        var mass = 0.0;
        for (var k=0; k<26 && t<hi; k++) {
            let p = ro+rd*t;
            mass += density(p,stem,sh,reach,f.g[44+j].xy)*step_len;
            t += step_len;
            if (mass>2.0) { break; }
        }
        let amount = mass*dye.w*f.g[0].z;
        let sigma = (1.0-dye.rgb)*1.6+0.25;
        let tr = exp(-sigma*amount*3.0);
        let lit = exp(-sigma*amount*0.9)*(0.35+0.65*transmission);
        light += transmission*(1.0-tr)*dye.rgb*(phase*lit+0.12+0.18*saturate(drop.y/9.0));
        transmission *= tr;
        if (max(max(transmission.x,transmission.y),transmission.z)<0.02) { break; }
    }
    let alpha = saturate(1.0-dot(transmission,vec3<f32>(1.0/3.0)));
    return vec4<f32>(light*(f.g[1].x*f.g[1].y*ACES_MATCH/max(alpha,1e-5)),alpha);
}
