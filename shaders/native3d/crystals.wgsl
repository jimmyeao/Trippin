// Chrome.shader, with a single far plane for Nebula and Sun.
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


const TAU: f32 = 6.2831853;

fn sky(d: vec3<f32>) -> vec3<f32> {
    let t = f.g[0].x;
    let energy = f.g[0].y;
    let q = d.xy / max(d.z, 0.01);
    let p = q * 3.5 + t * vec2<f32>(0.004,0.002);
    let w = noise2(p) * 0.5 + noise2(p*2.1) * 0.3 + noise2(p*4.3) * 0.2;
    let cloud = mix(pal(0.6+w*0.3), vec3<f32>(0.10,0.11,0.28), 0.55);
    var c = cloud * smoothstep(0.54,0.94,w) * (0.05+0.05*energy);
    c += pal(0.75) * exp(-d.y*d.y*10.0) * 0.06 * (0.6+energy);
    let cell = q * 250.0;
    let seed = hash2(floor(cell));
    let star = step(0.995, seed) * (1.0-smoothstep(0.05,0.45,length(fract(cell)-0.5)));
    c += star * (0.35+0.15*sin(t*0.8+seed*40.0));

    let uv = q * (238.0/60.0);
    let r = length(uv);
    let angle = atan2(uv.y, uv.x+1e-5);
    let glow = f.g[1].z;
    let aperture = 0.55+0.45*glow;
    let disc = 1.0-smoothstep(0.38*aperture,0.42*aperture,r);
    let dr = (r-0.62*aperture)*22.0;
    let rays = pow(saturate(cos(angle*18.0+t*0.15)),8.0) * (1.0-smoothstep(0.45,1.0,r)) * (1.0-disc);
    let sun = pal(0.1)*(disc*(0.6+0.4*f.g[1].x)+rays*0.8+exp(-r*3.0)*0.35) + pal(0.4)*exp(-dr*dr)*1.4;
    return c + sun*(0.08+0.92*glow)*2.2*(1.0-smoothstep(0.9,1.0,r));
}

fn chrome(r: vec3<f32>, seed: f32) -> vec3<f32> {
    let music = f.g[0];
    let t = music.x;
    let az = atan2(r.x,r.z+1e-6)/TAU;
    var c = pal(r.y*0.25+0.5+seed*0.2)*(0.12+0.25*saturate(r.y+0.3));
    let a = saturate(1.0-abs(fract(az*6.0+t*0.04)-0.5)*9.0);
    let b = saturate(1.0-abs(fract(az*9.0-t*0.03+0.25)-0.5)*12.0);
    let upper = a*a*smoothstep(-0.3,0.2,r.y)*(1.0-smoothstep(0.4,0.95,r.y));
    let lower = b*b*smoothstep(-0.8,-0.3,r.y)*(1.0-smoothstep(-0.2,0.1,r.y));
    c += pal(az+t*0.01)*upper*(3.0+3.0*music.z+5.0*music.w);
    c += pal(az+0.5-t*0.01)*lower*(2.0+6.0*f.g[1].y);
    c += pal(0.42)*pow(saturate(r.z),6.0)*(1.6+2.5*music.y);
    c += vec3<f32>(1.0,0.97,0.92)*pow(saturate(r.y),8.0)*5.0;
    return c+pal(0.15)*pow(saturate(-r.y),2.0)*0.6;
}

@fragment
fn fs_main(i: V) -> @location(0) vec4<f32> {
    if (i.p.y > 0.5) {
        return vec4<f32>(sky(normalize(i.wp))*ACES_MATCH,0.0);
    }
    let n = normalize(i.n);
    let v = normalize(i.wp-f.cam.xyz);
    let fres = pow(1.0-saturate(dot(-v,n)),3.0);
    let tint = mix(vec3<f32>(1.0), pal(i.p.x*0.3+0.1)*1.6, 0.6);
    var c = chrome(reflect(v,n),i.p.x) * tint * (0.6+0.8*fres);
    c += pal(i.p.x+0.5)*fres*1.2*(0.5+f.g[0].y);
    c = mix(pal(0.05)*0.03,c,exp(-distance(i.wp,f.cam.xyz)*0.012));
    return vec4<f32>(c*ACES_MATCH,1.0);
}
