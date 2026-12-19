const ACES_MATCH: f32 = 0.6;
struct Frame { vp: mat4x4f, cam: vec4f, g: array<vec4f, 128> }
@group(0) @binding(0) var<uniform> f: Frame;
struct Instance {
    @location(3) x: vec4f, @location(4) y: vec4f, @location(5) z: vec4f,
    @location(6) nx: vec4f, @location(7) ny: vec4f, @location(8) nz: vec4f,
    @location(9) p: vec4f, @location(10) e: vec4f,
}
fn pal(t: f32) -> vec3f {
    let x = fract(t)*7.0;
    let k = min(i32(x), 6);
    return mix(f.g[4+k].rgb, f.g[5+k].rgb, fract(x));
}

struct Full { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> Full {
    let uv = vec2f(f32((i<<1u)&2u), f32(i&2u));
    return Full(vec4f(uv*2.0-1.0, 1.0, 1.0), vec2f(uv.x, 1.0-uv.y));
}
fn ray(uv: vec2f) -> vec3f {
    let m = transpose(f.vp);
    let xy = (uv*2.0-1.0)*vec2f(1.0, -1.0);
    return m[3].xyz+m[0].xyz*xy.x/dot(m[0].xyz, m[0].xyz)+m[1].xyz*xy.y/dot(m[1].xyz, m[1].xyz);
}

fn gauss(x: f32, w: f32) -> f32 { return exp(-x*x/(w*w)); }
fn hash(p: vec3f) -> vec3f {
    var q = fract(p*vec3f(0.1031, 0.103, 0.0973));
    q += dot(q, q.yxz+33.33);
    return fract((q.xxy+q.yzz)*q.zyx);
}
// Return the margin to the second closest site and the panel seed.
// The cells live on the bind pose so they follow both skin weights.
fn panels(op: vec3f) -> vec2f {
    let p = op*7.0;
    var a = 10.0; var b = 10.0; var seed = 0.0;
    for (var z = -1; z<=1; z++) {
        for (var y = -1; y<=1; y++) {
            for (var x = -1; x<=1; x++) {
                let cell = floor(p)+vec3f(vec3i(x, y, z));
                let h = hash(cell);
                let d = length(p-cell-0.15-0.7*h);
                b = min(b, max(d, a));
                if d<a { a = d; seed = h.x; }
            }
        }
    }
    return vec2f(b-a, seed);
}
fn face(d: vec3f) -> vec3f {
    let front = smoothstep(0.15, 0.65, d.z);
    let eye = length(vec3f(abs(d.x), d.yz)-vec3f(0.36, 0.1, 0.927));
    let brow = 0.045*gauss(d.y-0.29, 0.07)*gauss(d.x, 0.55);
    let nose = 0.06*gauss(d.x, 0.07)*smoothstep(-0.34, -0.12, d.y)*(1.0-smoothstep(0.1, 0.24, d.y))+0.05*gauss(d.x, 0.09)*gauss(d.y+0.25, 0.07);
    let cheek = 0.04*gauss(length(vec2f(abs(d.x)-0.5, d.y+0.1)), 0.16)+0.045*gauss(length(d.xy+vec2f(0.0, 0.7)), 0.17);
    let p = d*(1.0+front*(brow+nose+cheek-0.085*gauss(eye, 0.17)));
    let angle = 0.32*(1.0-smoothstep(-0.5, -0.42, d.y))*smoothstep(-0.2, 0.25, d.z)*f.g[1].x;
    let q = p.yz+vec2f(0.32, 0.05);
    return vec3f(p.x, q*cos(angle)+vec2f(-q.y, q.x)*sin(angle)-vec2f(0.32, 0.05));
}
struct V {
    @builtin(position) clip: vec4f, @location(0) wp: vec3f, @location(1) n: vec3f,
    @location(2) op: vec3f, @location(3) col: vec4f, @location(4) @interpolate(flat) info: vec4f
}
@vertex fn vs_main(@location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f, d: Instance) -> V {
    var p = pos;
    var n = normal;
    var col = vec4f(0.0);
    if d.p.x<0.5 {
        let k = u32(uv.x);
        let rgb = u32(uv.y);
        let amp = f.g[0].x*(0.35+0.65*panels(pos).y)*(0.4+0.6*gauss(pos.y-f.g[0].y, 0.183));
        col = vec4f(vec3f(vec3u(rgb, rgb>>8u, rgb>>16u)&vec3u(255u))/255.0, amp);
        let v = vec4f(pos+normal*amp*0.012, 1.0);
        p = vec3f(0.0); n = vec3f(0.0);
        for (var i = 0u; i<2u; i++) {
            let j = 21u+3u*((k>>(i*4u))&15u);
            let w = f32((k>>(8u+i*8u))&255u)/255.0;
            let a = f.g[j]; let b = f.g[j+1u]; let c = f.g[j+2u];
            p += w*vec3f(dot(a, v), dot(b, v), dot(c, v));
            n += w*vec3f(dot(a.xyz, normal), dot(b.xyz, normal), dot(c.xyz, normal));
        }
    } else if d.p.x<1.5 {
        p = face(pos);
        let u = normalize(cross(select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(pos.y)>0.99), pos));
        let v = cross(pos, u);
        n = normalize(cross(face(normalize(pos+0.008*u))-p, face(normalize(pos+0.008*v))-p));
    }
    let a = vec4f(p, 1.0);
    let wp = vec3f(dot(d.x, a), dot(d.y, a), dot(d.z, a));
    let wn = vec3f(dot(d.nx.xyz, n), dot(d.ny.xyz, n), dot(d.nz.xyz, n));
    return V(f.vp*vec4f(wp, 1.0), wp, wn, pos, col, d.p);
}
@fragment fn fs_sky(i: Full) -> @location(0) vec4f {
    let rd = normalize(ray(i.uv));
    let back = normalize(vec3f(-f.cam.x, 2.8, -f.cam.z));
    let halo = pow(saturate(dot(rd, back)), 8.0);
    return vec4f((vec3f(0.004, 0.006, 0.014)+pal(f.g[1].w)*halo*(0.12+0.12*f.g[2].w+0.3*f.g[20].w))*ACES_MATCH, 1.0);
}
@fragment fn fs_main(i: V) -> @location(0) vec4f {
    let n = normalize(i.n);
    if i.info.x>1.5 {
        var city = vec3f(0.012, 0.014, 0.02);
        if abs(n.y)<0.5 {
            let q = vec2f(select(i.wp.x, i.wp.z, abs(n.x)>0.5), i.wp.y)/vec2f(1.5, 3.2);
            let h = hash(vec3f(floor(q), i.info.w)).x;
            let on = step(0.92-0.26*f.g[20].z, h)*(0.35+0.65*fract(h*13.7));
            let tint = mix(vec3f(1.0, 0.82, 0.55), pal(h*3.0+i.info.w), step(0.7, fract(h*7.3)));
            let r = length(i.wp.xz);
            let wave = i.info.z;
            let edge = abs(fract(q)-0.5);
            let win = (1.0-smoothstep(0.2, 0.26, edge.x))*(1.0-smoothstep(0.14, 0.2, edge.y));
            city += win*(on*tint*0.32+wave*pal(0.4+r*0.002)*1.1);
            let corner = abs(select(i.op.x, i.op.z, abs(n.x)>0.5));
            city += smoothstep(0.47, 0.5, corner)*pal(i.info.w)*0.15;
        } else if n.y>0.5 {
            let blink = step(0.85, fract(f.cam.w*0.5+i.info.w*3.0));
            city += vec3f(1.0, 0.1, 0.05)*(1.0-smoothstep(0.0, 0.06, length(i.op.xz)))*(0.3+3.0*blink);
        }
        let vis = exp(-distance(i.wp, f.cam.xyz)/260.0)*(0.55+0.45*smoothstep(0.0, 60.0, i.wp.y));
        let fog = mix(vec3f(0.02, 0.02, 0.03), pal(0.45)*0.12, 0.6);
        return vec4f(mix(fog, city, vis)*ACES_MATCH, 1.0);
    }
    let v = normalize(f.cam.xyz-i.wp);
    let r = reflect(-v, n);
    let edge = 1.0-saturate(dot(n, v));
    let fr = 0.04+0.96*pow(edge, 5.0);
    let env = vec3f(0.01, 0.009, 0.012)+2.6*pow(saturate(dot(r, normalize(vec3f(0.7, 0.4, 0.6)))), 10.0)
        +1.4*pow(saturate(dot(r, normalize(vec3f(-0.8, 0.2, 0.3)))), 8.0)*mix(vec3f(1.0), pal(0.55), 0.5);
    let key = saturate(dot(n, normalize(vec3f(0.5, 0.6, 0.6))));
    let fill = saturate(dot(n, normalize(vec3f(-0.7, 0.1, 0.4))));
    let light = 0.03+key*key*1.1+fill*0.3*pal(0.6);
    var c: vec3f;
    if i.info.x<0.5 {
        let ceramic = i.col.rgb*i.col.rgb*1.1*light+env*fr*0.8;
        let dark = 1.0-smoothstep(0.18, 0.42, dot(i.col.rgb, vec3f(0.3, 0.59, 0.11)));
        c = mix(ceramic, env*mix(0.25, 0.85, fr)*vec3f(0.42, 0.44, 0.48)+0.012, dark);
        let seam = (1.0-smoothstep(0.0, 0.022, panels(i.op).x))*(1.0-dark);
        let wave = 0.5+0.5*sin(i.op.y*40.0-f.g[0].z*6.283185);
        c += pal(0.35+i.op.y*0.3)*seam*0.6*((0.6+wave*wave)*(1.0-0.35*f.g[0].w)+30.0*i.col.w);
        c += pal(0.1+i.op.y*0.2)*dark*(0.012+0.07*saturate(4.0*i.col.w));
    } else {
        let d = normalize(i.op);
        let mask = length(vec2f(d.x*1.15,(d.y+0.12)*0.95))-0.62;
        let front = step(0.0, d.z);
        c = mix(vec3f(0.62, 0.63, 0.66)*light+env*fr*0.8, env*mix(0.45, 1.0, fr)*mix(vec3f(0.75, 0.75, 0.8), pal(0.2), 0.25), front*(1.0-smoothstep(-0.02, 0.02, mask)));
        c += pal(0.35)*gauss(mask, 0.012)*front*(0.6+2.0*f.g[1].z);
        let eye = vec3f(sign(d.x)*0.36, 0.1, 0.927);
        let gaze = normalize(eye+vec3f(clamp(i.info.yz, vec2f(-1.0), vec2f(1.0))*vec2f(0.06, 0.045), 0.0));
        let a = distance(d, gaze);
        let glow = pal(0.05+0.1*step(0.0, d.x))*(1.2+2.5*f.g[1].y);
        c = mix(c, glow*(1.0-0.65*smoothstep(0.03, 0.075, a))*(0.15+0.85*smoothstep(0.022, 0.035, a)), 1.0-smoothstep(0.08, 0.11, distance(d, eye)));
        c += pal(0.05)*gauss(d.y+0.47, 0.035)*gauss(d.x, 0.2)*front*f.g[1].x*2.0;
    }
    return vec4f((c+pow(edge, 3.0)*pal(0.45)*0.55)*ACES_MATCH, 1.0);
}
