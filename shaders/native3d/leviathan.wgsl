const ACES_MATCH: f32 = 0.6;
struct Frame { vp: mat4x4f, cam: vec4f, g: array<vec4f, 128> }
@group(0) @binding(0) var<uniform> f: Frame;
fn pal(t: f32) -> vec3f {
    let x = fract(t)*7.0;
    let k = min(i32(x), 6);
    return mix(f.g[4+k].rgb, f.g[5+k].rgb, fract(x));
}

struct Node { pos: vec4f, prev: vec4f }
@group(0) @binding(2) var<storage, read_write> body_out: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> threads: array<Node>;
@group(0) @binding(4) var<storage, read> skin: array<vec4f>;
@group(0) @binding(5) var<storage, read> strands: array<Node>;

fn rnd(v: u32) -> f32 {
    let s = v*747796405u+2891336453u;
    let w = ((s>>((s>>28u)+4u))^s)*277803737u;
    return f32((w>>22u)^w)/4294967296.0;
}
struct Rib { p: vec3f, n: vec3f, pulse: f32 }
fn surface(s: f32, theta: f32) -> Rib {
    let seg = s*95.0;
    let k = min(u32(seg), 95u);
    let a = mix(f.g[32u+k], f.g[min(33u+k, 127u)], fract(seg));
    let tangent = normalize(f.g[max(31u+k, 32u)].xyz-f.g[min(33u+k, 127u)].xyz+1e-6);
    let right = normalize(cross(vec3f(0.0, 1.0, 0.0), tangent));
    let up = cross(tangent, right);
    let wings = smoothstep(0.0, 0.3, s)*(1.0-smoothstep(0.3, 0.56, s));
    let w = 10.0*wings+0.5*(1.0-s)+0.08;
    let h = 0.7*smoothstep(0.0, 0.08, s)*(1.0-smoothstep(0.25, 0.7, s))+0.18*(1.0-s)+0.05;
    let pr = vec2f(w, h)*sqrt(smoothstep(0.0, 0.05, s))*f.g[1].x*(1.0+0.28*a.w);
    let x = cos(theta)*pr.x;
    let tip = saturate(abs(x)*0.1);
    // The widest part of the fin bottoms out on the beat. The inner
    // wing leads into it, with the trailing edge following through.
    let phase = f.g[0].z+(1.0-tip)*0.75-(s-0.3)*2.0;
    // Carry the strike well inside the tips. Soft-limit the extra
    // displacement at high Wing beat so the swept bounds still hold.
    let hit = f.g[22].z;
    let down = 4.8*hit/(1.0+0.2*hit);
    let flex = tip*tip*(2.0-tip);
    let y = sin(theta)*pr.y-(2.2*cos(phase)*f.g[0].w+down)*flex;
    return Rib(a.xyz+right*x+up*y-tangent*tip*tip*5.0, right*cos(theta)+up*sin(theta), a.w);
}
@compute @workgroup_size(64) fn body(@builtin(global_invocation_id) id: vec3u) {
    if id.x>=3168u { return; }
    let rib = surface(f32(id.x/33u)/95.0, f32(id.x%33u)*6.2831853/32.0);
    body_out[id.x] = vec4f(rib.p, rib.pulse);
}
// One invocation owns a strand. Correct the *previous* position too,
// so enforcing length cannot add velocity to the Verlet history.
@compute @workgroup_size(64) fn stream(@builtin(global_invocation_id) id: vec3u) {
    let k = id.x;
    let u = rnd(k*3u+2u);
    let angle = 0.5+0.5*sign(u-0.5)*sqrt(abs(2.0*u-1.0));
    let root = surface(0.1+0.5*rnd(k*3u+1u), 3.261593+angle*2.901593);
    let seg = f.g[1].w*(0.45+0.9*rnd(k*3u+3u))/23.0;
    let base = k*24u;
    threads[base] = Node(vec4f(root.p, 0.4+1.8*root.pulse), vec4f(root.p, 0.0));
    var prior = root.p;
    let time = f.g[0].y;
    let dt = f.g[0].x;
    for (var j = 1u; j<24u; j++) {
        let t = f32(j)/23.0;
        let old = threads[base+j];
        var p = old.pos.xyz;
        var q = old.prev.xyz;
        if f.g[22].x>0.5 {
            p = root.p-vec3f(0.0, seg*f32(j), 0.0);
            q = p;
        }
        let w = p*0.06+time*vec3f(1.0, 1.3, 0.7)+rnd(k)*6.0;
        let current = sin(w.yzx)+sin(w.zxy*vec3f(1.7, 1.3, 1.9));
        let acc = current*f.g[1].y-vec3f(0.0, 0.4, 0.0)-f.g[20].xyz*f.g[20].w+root.n*f.g[1].z*60.0*t;
        let pred = p+(p-q)*0.97+acc*dt*dt;
        let next = prior+normalize(pred-prior+1e-6)*seg;
        let glow = (1.0-t)*(0.25+1.4*root.pulse*(1.0-t))+0.08;
        threads[base+j] = Node(vec4f(next, glow), vec4f(p+(next-pred), 0.0));
        prior = next;
    }
}
struct Skin {
    @builtin(position) clip: vec4f, @location(0) wp: vec3f,
    @location(1) n: vec3f, @location(2) st: vec3f
}
fn corner(v: u32) -> vec2u {
    return array(vec2u(0, 0), vec2u(1, 0), vec2u(0, 1), vec2u(0, 1), vec2u(1, 0), vec2u(1, 1))[v%6u];
}
@vertex fn vs_skin(@builtin(vertex_index) v: u32) -> Skin {
    let cell = v/6u;
    let ij = vec2u(cell/32u, cell%32u)+corner(v);
    let i = ij.x; let j = ij.y;
    let p = skin[i*33u+j];
    let du = skin[i*33u+(j+1u)%32u].xyz-skin[i*33u+(j+31u)%32u].xyz;
    let ds = skin[min(i+1u, 95u)*33u+j].xyz-skin[(max(i, 1u)-1u)*33u+j].xyz;
    let n = normalize(cross(ds, du)+1e-7);
    return Skin(f.vp*vec4f(p.xyz, 1.0), p.xyz, n, vec3f(f32(i)/95.0, f32(j)/32.0, p.w));
}
fn spots(st: vec2f) -> vec2f {
    let p = st*vec2f(46.0, 26.0);
    var best = vec2f(9.0, 0.0);
    for (var y = -1; y<=1; y++) {
        for (var x = -1; x<=1; x++) {
            let c = floor(p)+vec2f(vec2i(x, y));
            let id = u32(c.x+2.0)*26u+u32(c.y+26.0)%26u;
            let h = vec2f(rnd(id), rnd(id+4096u));
            let d = length(p-c-0.2-0.6*h)/(0.25+0.3*h.x);
            if d<best.x { best = vec2f(d, h.y); }
        }
    }
    return best;
}
@fragment fn fs_skin(i: Skin) -> @location(0) vec4f {
    let v = normalize(f.cam.xyz-i.wp);
    let n = normalize(i.n)*sign(dot(v, i.n));
    let u = sin(i.st.y*6.283185);
    let top = smoothstep(-0.25, 0.25, u);
    let q = spots(i.st.xy);
    let radius = 0.88+0.62*saturate(i.st.z)*step(0.72, q.y);
    let spot = 1.0-smoothstep(0.7, 1.0, q.x/radius);
    let back = mix(vec3f(0.035, 0.05, 0.07), pal(0.6)*0.06, 0.4);
    let gills = (1.0-top)*step(0.1, i.st.x)*step(i.st.x, 0.2)*smoothstep(0.5, 0.95, abs(sin(i.st.x*157.08)))*(1.0-smoothstep(0.1, 0.35, abs(i.st.y-0.75)));
    let alb = mix(vec3f(0.5, 0.55, 0.6), back*(1.0-0.5*spot), top)*(1.0-0.7*gills);
    let sun = normalize(vec3f(0.2, 1.0, 0.3));
    let p = i.wp.xz*0.18;
    let t = f.g[0].y*1.25+f.cam.w*0.25;
    let ca = abs(sin(p.x*1.7+sin(p.y*1.3+t)*1.6+t*0.7))+abs(sin(p.y*1.9+sin(p.x*1.1-t*0.8)*1.4-t*0.5));
    let diffuse = saturate(dot(n, sun))*(0.55+1.6*pow(saturate(1.0-ca*0.5), 6.0)*saturate(n.y));
    var c = alb*(0.06+diffuse)*mix(vec3f(0.75, 0.9, 1.0), pal(0.55), 0.25)+alb*saturate(-n.y)*0.18*pal(0.7);
    c += pow(saturate(dot(reflect(-v, n), sun)), 60.0)*0.8;
    c += pow(1.0-saturate(dot(n, v)), 3.0)*pal(0.45)*0.55;
    c += smoothstep(0.75, 1.0, 1.0-abs(u))*pal(0.35+i.st.x*0.3)*(0.35+1.4*i.st.z)*f.g[21].x;
    c += spot*step(0.72, q.y)*top*pal(0.15+q.y*0.5)*(0.12+2.2*i.st.z)*f.g[21].x;
    return vec4f(c*ACES_MATCH, 1.0);
}
struct Fleck { @builtin(position) pos: vec4f, @location(0) col: vec3f, @location(1) uv: vec2f }
@vertex fn vs_thread(@builtin(vertex_index) v: u32, @builtin(instance_index) k: u32) -> Fleck {
    let j = v/6u;
    let uv = corner(v);
    let a = k*24u+j;
    let p = strands[a+uv.x].pos;
    let across = normalize(cross(strands[a+1u].pos.xyz-strands[a].pos.xyz, f.cam.xyz-p.xyz)+1e-6);
    let t = f32(j+uv.x)/23.0;
    let side = f32(uv.y)*2.0-1.0;
    let wp = p.xyz+across*side*0.022*(1.0-0.85*t);
    let hue = pal(f.g[21].z+0.00012*f32(k)+0.25*t);
    let fade = smoothstep(4.0, 9.0, distance(f.cam.xyz, p.xyz));
    return Fleck(f.vp*vec4f(wp, 1.0), hue*hue*1.6*p.w*f.g[21].y*fade, vec2f(side, 0.0));
}
@fragment fn fs_thread(i: Fleck) -> @location(0) vec4f {
    let m = 1.0-i.uv.x*i.uv.x;
    return vec4f(i.col*m*m*ACES_MATCH, 0.0);
}
@vertex fn vs_mote(@builtin(vertex_index) v: u32, @builtin(instance_index) k: u32) -> Fleck {
    let seed = vec3f(rnd(k*3u), rnd(k*3u+1u), rnd(k*3u+2u));
    let drift = f.g[22].y*0.11*vec3f(sin(f32(k)*0.37), 0.3, cos(f32(k)*0.61));
    let off = 90.0*(fract(seed+(drift-f.cam.xyz)/90.0)-0.5);
    let m = transpose(f.vp);
    let uv = vec2f(corner(v))*2.0-1.0;
    let p = f.cam.xyz+off+0.06*(normalize(m[0].xyz)*uv.x+normalize(m[1].xyz)*uv.y);
    let fade = smoothstep(4.0, 10.0, length(off))*(1.0-smoothstep(33.0, 45.0, length(off)));
    return Fleck(f.vp*vec4f(p, 1.0), pal(seed.y)*fade*f.g[21].w, uv);
}
@fragment fn fs_mote(i: Fleck) -> @location(0) vec4f {
    return vec4f(i.col*exp(-4.0*dot(i.uv, i.uv))*ACES_MATCH, 0.0);
}
