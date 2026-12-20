const ACES_MATCH: f32 = 0.6;
struct Frame { vp: mat4x4f, cam: vec4f, g: array<vec4f, 128> }
@group(0) @binding(0) var<uniform> f: Frame;

struct Full { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> Full {
    let uv = vec2f(f32((i<<1u)&2u), f32(i&2u));
    return Full(vec4f(uv*2.0-1.0, 1.0, 1.0), vec2f(uv.x, 1.0-uv.y));
}

@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var glass: texture_2d<f32>;
@group(0) @binding(3) var stained: texture_2d<f32>;

fn rot(p: vec2f, a: f32) -> vec2f { return cos(a)*p+sin(a)*vec2f(-p.y, p.x); }
fn hash(i: u32, k: u32) -> f32 {
    var x = (i*73856093u)^(k*19349663u+83492791u);
    x = (x^(x>>16u))*0x7feb352du; x = (x^(x>>15u))*0x846ca68bu;
    return f32((x^(x>>16u))&0xffffffu)/16777216.0;
}
fn tilt(p: vec3f, n: vec3f, a: f32) -> vec3f {
    return cos(a)*p+sin(a)*cross(n, p)+(1.0-cos(a))*n*dot(n, p);
}
fn corner(i: u32, k: u32, sides: u32) -> vec2f {
    let a = hash(i, 14u)*6.28+(f32(k)+0.6*(hash(i*31u+k, 15u)-0.5))*6.283185/f32(sides);
    let r = (1.0+1.8*hash(i, 12u))*(0.55+0.45*hash(i*17u+k, 16u))*select(1.0, 0.8+0.4*hash(i, 17u), k%2u==1u);
    return r*vec2f(cos(a), sin(a)*(0.5+hash(i, 18u)));
}
@fragment fn fs_back(i: Full) -> @location(0) vec4f {
    let roll = f.g[2].x;
    let uv = 0.5+(i.uv-0.5)*0.644+0.2*vec2f(sin(roll*0.05), cos(roll*0.04));
    let c = textureSample(glass, smp, uv).rgb;
    let l = dot(c, vec3f(0.299, 0.587, 0.114));
    let lift = 0.55+(0.5+0.4*f.g[3].x)*3.2*smoothstep(0.45, 0.95, l)*l;
    return vec4f(c*lift*1.25*(0.75+0.35*f.g[2].w), 1.0);
}
struct Pane {
    @builtin(position) pos: vec4f, @location(0) n: vec3f, @location(1) view: vec3f,
    @location(2) uv: vec2f, @location(3) tint: vec4f
}
@vertex fn vs_shard(@builtin(vertex_index) v: u32, @builtin(instance_index) j: u32) -> Pane {
    let col = f.g[j+4u];
    let i = u32(col.w);
    let sides = 4u+u32(hash(i, 11u)*4.0);
    let k = v/12u;
    let a = corner(i, k, sides);
    let b = corner(i,(k+1u)%sides, sides);
    let t = v%12u;
    // Two face fans and a ribbon of cut edges.
    let ring = array(vec2f(0.0), a, b, vec2f(0.0), b, a, a, a, b, b, a, b);
    let z = array<f32, 12>(1.0, 1.0, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, -1.0);
    let p = vec3f(ring[t], z[t]*(0.06+0.06*hash(i, 13u)));
    let normal = select(vec3f(p.xy*0.15, z[t]), vec3f(b.y-a.y, a.x-b.x, 0.0), t>=6u);
    let axis = normalize(vec3f(hash(i, 7u), hash(i, 8u), hash(i, 9u))-0.5);
    let roll = f.g[2].x;
    let spin = (roll*60.0+f32(i)*37.0)*0.0174533*(0.5+hash(i, 21u));
    let angle = hash(i, 1u)*6.283185+roll*(0.4+0.6*hash(i, 20u))*select(1.0, -1.0, i%2u!=0u)+f.g[2].y*0.4;
    let centre = vec3f(rot(vec2f(sqrt(hash(i, 2u))*5.5, 0.0), angle),(hash(i, 3u)-0.5)*6.0);
    let wp = vec3f(0.0, 0.0, 14.0)+centre*f.g[2].z+tilt(p, axis, spin);
    let uv = vec2f(hash(i, 4u), hash(i, 5u))+(0.5+p.xy*0.2)*(0.25+0.3*hash(i, 6u));
    let clip = vec4f(wp.xy*2.74748, wp.z-0.5, wp.z);
    return Pane(select(clip, vec4f(2.0, 2.0, 2.0, 1.0), k>=sides), tilt(normal, axis, spin), -wp, uv, vec4f(0.7+0.3*col.rgb, f32(i%3u)));
}
@fragment fn fs_shard(i: Pane) -> @location(0) vec4f {
    let c = select(textureSample(stained, smp, i.uv), textureSample(glass, smp, i.uv), i.tint.w<0.5);
    let jewel = pow(saturate(c.rgb*1.3), vec3f(1.8))*i.tint.rgb*0.9*(0.8+0.4*f.g[2].w);
    let v = normalize(i.view);
    let n = normalize(i.n)*sign(dot(v, i.n));
    let t = f.g[2].x*1.6;
    let h1 = normalize(normalize(vec3f(cos(t), 0.6, sin(t)))+v);
    let h2 = normalize(normalize(vec3f(-sin(t*1.3), -0.4, cos(t*1.3)))+v);
    let spec = pow(saturate(dot(n, h1)), 400.0)+0.6*pow(saturate(dot(n, h2)), 250.0);
    // Premultiplied transmission plus the specular reflection in one blend.
    return vec4f(jewel*0.82+spec*1.2*f.g[1].w*mix(vec3f(1.0), i.tint.rgb, 0.3), 0.18);
}
fn fold(p: vec2f, split: f32) -> vec3f {
    let sector = 6.283185/f.g[0].x;
    let a = abs(fract(atan2(p.y, p.x)/sector)-0.5)*sector;
    let spoke = vec2f(cos(a), sin(a))*length(p);
    var q = vec2f(p.x-p.y*0.57735, p.y*1.1547)*2.2;
    q = 1.0-abs(fract(q*0.5)*2.0-1.0);
    if q.x+q.y>1.0 { q = 1.0-q.yx; }
    let tri = (vec2f(q.x+q.y*0.5, q.y*0.866025)-vec2f(0.5, 0.2887))*(1.4/2.2);
    let uv = rot(mix(spoke, tri, f.g[0].z), f.g[0].y*0.37)*0.5/f.g[1].x;
    return vec3f(textureSampleLevel(glass, smp, 0.5+uv*(1.0+split), 0.0).r,
        textureSampleLevel(glass, smp, 0.5+uv, 0.0).g, textureSampleLevel(glass, smp, 0.5+uv*(1.0-split), 0.0).b);
}
@fragment fn fs_fold(i: Full) -> @location(0) vec4f {
    let p = rot((i.uv*2.0-1.0)*vec2f(f.g[0].w, 1.0), f.g[0].y);
    let r = length(p);
    let split = 0.012*f.g[1].y*r;
    let edge = smoothstep(1.26, 1.34, r);
    let d = (r-1.32)/0.012;
    let c = mix(fold(p, split), fold(p*0.6, split)*0.08, edge)+exp(-d*d)*0.35*vec3f(1.0, 0.95, 0.9);
    return vec4f(c*f.g[1].z*ACES_MATCH, 1.0);
}
