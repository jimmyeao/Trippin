// Procedural fibre optics. The root is stable across camera cuts.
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


struct Draw {
    m: array<vec4<f32>, 3>,
    nm: array<vec4<f32>, 3>,
    p: vec4<f32>,
    e: vec4<f32>,
};
@group(0) @binding(1) var<uniform> d: Draw;

struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec3<f32>,
    @location(2) @interpolate(flat) tip: u32,
};

fn pcg(v: u32) -> u32 {
    let s = v*747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

// Four stable variates per word, shared by all vertices of the strand.
fn unpack(v: u32) -> vec4<f32> {
    return vec4<f32>(vec4<u32>(v, v >> 8u, v >> 16u, v >> 24u) & vec4<u32>(255u)) / 255.0;
}

fn corner(k: u32) -> vec2<f32> {
    return vec2<f32>(f32(k & 1u), f32(k >> 1u))*2.0 - 1.0;
}

fn sample_bin(k: u32) -> f32 {
    return f.g[12u + k/4u][k%4u];
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, @builtin(instance_index) id: u32) -> V {
    if (d.p.x > 0.5) {
        let q = corner(vi);
        let wp = vec3<f32>(q.x*54.0, q.y*14.0+9.0, d.p.w);
        return V(f.view_proj*vec4<f32>(wp,1.0),q,pal(d.p.y+q.x*0.15)*d.p.z*f.g[3].y,2u);
    }
    let a = unpack(pcg(id*9781u + 6271u));
    let b = unpack(pcg(id*9781u + 12542u));
    let cell = vec2<f32>(f32(id%320u), f32(id/320u));
    let root = vec2<f32>(-20.0,-6.0) + (cell+a.xy)*vec2<f32>(40.0/320.0,40.0/220.0);
    let len = 0.5+0.6*a.z;
    let ph = a.w*6.2831853;
    let t = f.g[0].x;
    let sway = vec2<f32>(sin(t*0.9+ph+root.x*0.3), cos(t*0.7+ph*1.3+root.y*0.2))*0.05;
    let dir = f.g[1].xy;
    let dg = (vec4<f32>(dot(root,dir))-f.g[20])*f.g[22];
    let wind = dot(exp(-dg*dg), f.g[21]);
    let radial = root-vec2<f32>(0.0,8.0);
    let r = length(radial);
    let dr = vec4<f32>(r)-f.g[23];
    let pulse = dot(exp(-dr*dr*0.5), f.g[24]);
    // A slanted crest rolls away from the front row. Push across the
    // slow wind so the sway reads even in the low head-on shots.
    let dz = (vec4<f32>(root.y + 0.22*root.x) - f.g[25]) * 0.2;
    let gust = dot(exp(-dz*dz), f.g[26]);
    let motion = sway + dir*wind + radial*(pulse/max(r,0.001)) + vec2<f32>(1.1,0.52)*gust;
    let bend = clamp(motion,vec2<f32>(-0.85),vec2<f32>(0.85));

    let sx = abs(root.x)/20.0;
    let bin = (sx*0.9 + 0.03)*31.0;
    let k = u32(bin);
    let lvl = mix(sample_bin(k),sample_bin(k+1u),fract(bin));
    let c = pal(f.g[0].y+sx*0.35+b.x*0.08);
    let edge = smoothstep(0.0,5.0,20.0-abs(root.x))*smoothstep(0.0,3.0,root.y+6.0)*smoothstep(0.0,10.0,34.0-root.y);
    let bright = (0.06+2.2*lvl*lvl+3.0*saturate(wind+pulse+0.55*gust))*(0.4+1.2*b.y*b.z)*edge;
    let col = c*c*bright*f.g[1].z;

    // Three curved spans are enough at this scale. Duplicate the last
    // edge vertex and first tip vertex so no triangle spans the join.
    let tip = vi >= 9u;
    let j = min(vi,7u);
    let s = select(f32(j/2u)/3.0,1.0,tip);
    let xz = root+bend*(len*s*s);
    let y = len*s*(1.0-0.35*dot(bend,bend)*s*s);
    var wp = vec3<f32>(xz.x,y,xz.y);
    if (tip) {
        let q = corner(max(vi,10u)-10u);
        let rows = transpose(f.view_proj);
        wp += (normalize(rows[0].xyz)*q.x + normalize(rows[1].xyz)*q.y)*f.g[0].w;
        return V(f.view_proj*vec4<f32>(wp,1.0),q,col,1u);
    }
    let side = f32(j%2u)*2.0-1.0;
    let tangent = vec3<f32>(bend.x*2.0*s,1.0,bend.y*2.0*s);
    wp += normalize(cross(tangent,f.cam.xyz-wp)+1e-5)*side*f.g[0].z;
    return V(f.view_proj*vec4<f32>(wp,1.0),vec2<f32>(side,s),col*(0.04+0.08*s),0u);
}

@fragment
fn fs_main(i: V) -> @location(0) vec4<f32> {
    var light = 1.0-abs(i.uv.x);
    if (i.tip == 1u) {
        let r = dot(i.uv,i.uv);
        light = exp(-r*9.0)*1.6 + exp(-r*2.5)*0.25;
    } else if (i.tip == 2u) {
        light = 0.25*max(0.0,1.0-dot(i.uv,i.uv));
    }
    return vec4<f32>(i.colour*light*ACES_MATCH,0.0);
}
