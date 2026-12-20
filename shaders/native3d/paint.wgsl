const ACES_MATCH: f32 = 0.6;
struct Frame { vp: mat4x4f, cam: vec4f, g: array<vec4f, 128> }
@group(0) @binding(0) var<uniform> f: Frame;

struct Full { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> Full {
    let uv = vec2f(f32((i<<1u)&2u), f32(i&2u));
    return Full(vec4f(uv*2.0-1.0, 1.0, 1.0), vec2f(uv.x, 1.0-uv.y));
}

@group(0) @binding(1) var linear_clamp: sampler;
@group(0) @binding(2) var src: texture_2d<f32>;
@group(0) @binding(3) var aux: texture_2d<f32>;
@group(0) @binding(4) var vel: texture_2d<f32>;
@group(0) @binding(5) var dst: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var props: texture_storage_2d<rgba16float, write>;

const aspect = vec2f(16.0/9.0, 1.0);
const size = vec2f(256.0, 144.0);
const dx = vec2i(1, 0);
const dy = vec2i(0, 1);
fn at(t: texture_2d<f32>, p: vec2i) -> vec2f {
    return textureLoad(t, clamp(p, vec2i(0), vec2i(255, 143)), 0).xy;
}
fn uv_of(p: vec2u) -> vec2f { return (vec2f(p)+0.5)/vec2f(textureDimensions(src)); }
fn sample_at(t: texture_2d<f32>, q: vec2f) -> vec4f { return textureSampleLevel(t, linear_clamp, q, 0.0); }
fn weight(q: vec2f, r: f32) -> f32 { return exp(-dot(q, q)/max(1e-6, r*r)); }

@compute @workgroup_size(8, 8) fn push(@builtin(global_invocation_id) id: vec3u) {
    let uv = uv_of(id.xy);
    var v = textureLoad(src, id.xy, 0).xy;
    // Brake fast jets before the next impulse. Leave the slow folds to
    // the Flow life control. A held velocity ceiling hid successive hits.
    v /= 1.0+f.g[0].x*14.0*max(0.0,length(v)-0.24);
    // Counter-jet on the second dyed lobe. Both velocities are impulses
    // on one frame, before the pressure projection and dye backtrace.
    v += f.g[19].xy*weight((uv-f.g[18].xy)*aspect, f.g[18].z);
    for (var j = 0; j<5; j++) {
        let spot = f.g[4+j];
        v += f.g[9+j].xy*weight((uv-spot.xy)*aspect, spot.z);
    }
    // Ease outward flow before it can draw a flat stripe against a wall.
    // Leave the return current and the curls in the middle alone.
    let outward = max(0.0, v.y * sign(uv.y - 0.5));
    v.y -= sign(uv.y - 0.5) * outward * (1.0 - exp(-24.0 * f.g[0].x * smoothstep(0.33, 0.48, abs(uv.y - 0.5))));
    textureStore(dst, id.xy, vec4f(v, 0.0, 0.0));
}
@compute @workgroup_size(8, 8) fn deposit(@builtin(global_invocation_id) id: vec3u) {
    let uv = uv_of(id.xy);
    var v = textureLoad(src, id.xy, 0);
    for (var j = 0; j<4; j++) {
        let spot = f.g[4+j];
        v += f.g[14+j]*weight((uv-spot.xy)*aspect, spot.w);
    }
    textureStore(dst, id.xy, v);
}
@compute @workgroup_size(8, 8) fn curl(@builtin(global_invocation_id) id: vec3u) {
    let p = vec2i(id.xy);
    // As in divergence, convert the velocity components from UV/s to
    // cells/s first. Confinement converts back after applying the curl.
    let c = size.y*(at(src, p+dx).y-at(src, p-dx).y)-size.x*(at(src, p+dy).x-at(src, p-dy).x);
    textureStore(dst, p, vec4f(0.5*c, 0.0, 0.0, 0.0));
}
@compute @workgroup_size(8, 8) fn confine(@builtin(global_invocation_id) id: vec3u) {
    let p = vec2i(id.xy);
    let n = 0.5*vec2f(abs(at(aux, p+dx).x)-abs(at(aux, p-dx).x), abs(at(aux, p+dy).x)-abs(at(aux, p-dy).x));
    // Restore the little rolls lost on the velocity grid without
    // amplifying the already strong shear at the edge of a fresh jet.
    let omega = at(aux, p).x;
    let spin = 0.12*f.g[0].w*omega/(1.0+abs(omega)/16.0);
    let force = spin*vec2f(n.y, -n.x)/(length(n)+1e-5)/size;
    let v = at(src, p)+force*f.g[0].x;
    // Limit the fastest tips in screen heights/s. They used to cross
    // several splat widths in one frame and stretch dye into streaks.
    let speed = length(v*aspect);
    let excess = max(0.0, speed-1.2);
    let limit = 1.2+excess*inverseSqrt(1.0+excess*excess);
    textureStore(dst, p, vec4f(v*(limit/max(speed,limit)), 0.0, 0.0));
}
@compute @workgroup_size(8, 8) fn vortex(@builtin(global_invocation_id) id: vec3u) {
    let uv = uv_of(id.xy);
    var v = textureLoad(src, id.xy, 0).xy;
    for (var i = 3; i<=4; i++) {
        let a = f.g[i];
        let d = (uv-a.xy)*aspect;
        v = mix(v, a.z*vec2f(-d.y, d.x)/aspect, 1.5*f.g[0].x*weight(d, a.w));
    }
    textureStore(dst, id.xy, vec4f(v, 0.0, 0.0));
}
@compute @workgroup_size(8, 8) fn damp(@builtin(global_invocation_id) id: vec3u) {
    let uv = uv_of(id.xy);
    let rim = min(uv, 1.0-uv)*aspect;
    textureStore(dst, id.xy, textureLoad(src, id.xy, 0)*mix(1.0, smoothstep(0.0, 0.12, min(rim.x, rim.y)), 4.0*f.g[0].x));
}
// Reflect the normal component of velocity at all four walls.
@compute @workgroup_size(8, 8) fn divergence(@builtin(global_invocation_id) id: vec3u) {
    let p = vec2i(id.xy);
    let c = at(src, p);
    let lo = select(vec2f(at(src, p-dx).x, at(src, p-dy).y), -c, p==vec2i(0));
    let hi = select(vec2f(at(src, p+dx).x, at(src, p+dy).y), -c, p==vec2i(255, 143));
    textureStore(dst, p, vec4f(0.5*dot(hi-lo, size), 0.0, 0.0, 0.0));
}
@compute @workgroup_size(8, 8) fn jacobi(@builtin(global_invocation_id) id: vec3u) {
    let p = vec2i(id.xy);
    let sum = at(src, p+dx).x+at(src, p-dx).x+at(src, p+dy).x+at(src, p-dy).x;
    textureStore(dst, p, vec4f(0.25*(sum-at(aux, p).x), 0.0, 0.0, 0.0));
}
@compute @workgroup_size(8, 8) fn project(@builtin(global_invocation_id) id: vec3u) {
    let p = vec2i(id.xy);
    let g = vec2f(at(aux, p+dx).x-at(aux, p-dx).x, at(aux, p+dy).x-at(aux, p-dy).x);
    textureStore(dst, p, vec4f(at(src, p)-0.5*g/size, 0.0, 0.0));
}
@compute @workgroup_size(8, 8) fn flow(@builtin(global_invocation_id) id: vec3u) {
    let q = uv_of(id.xy)-textureLoad(src, id.xy, 0).xy*f.g[0].x;
    textureStore(dst, id.xy, sample_at(src, q)*f.g[0].y);
}
// Follow the bend of a fast eddy in two midpoint steps. Only sample
// pigment at the final departure point, never along the path.
fn departure(t: texture_2d<f32>, uv: vec2f) -> vec2f {
    let dt = 0.5*f.g[0].x;
    var p = uv;
    for (var j = 0; j<2; j++) {
        let mid = p-0.5*dt*sample_at(t, p).xy;
        p -= dt*sample_at(t, mid).xy;
    }
    return saturate(p);
}
@compute @workgroup_size(8, 8) fn flow_fluid(@builtin(global_invocation_id) id: vec3u) {
    let q = departure(src, uv_of(id.xy));
    textureStore(dst, id.xy, sample_at(src, q)*f.g[0].y);
}

// Catmull-Rom with the positive middle two taps folded into one
// bilinear fetch. Limit overshoot so bright gold can't bleed into black.
fn cubic(t: texture_2d<f32>, uv: vec2f) -> vec4f {
    let sz = vec2f(textureDimensions(t));
    let sp = uv*sz;
    let p = floor(sp-0.5)+0.5;
    let x = sp-p;
    let a = x*(-0.5+x*(1.0-0.5*x));
    let d = x*x*(-0.5+0.5*x);
    let c = x*(0.5+x*(2.0-1.5*x));
    let bc = 1.0-a-d;
    let u = (p-1.0)/sz;
    let v = (p+c/bc)/sz;
    let w = (p+2.0)/sz;
    let r = a.y*(a.x*sample_at(t, u)+bc.x*sample_at(t, vec2f(v.x, u.y))+d.x*sample_at(t, vec2f(w.x, u.y)))
        +bc.y*(a.x*sample_at(t, vec2f(u.x, v.y))+bc.x*sample_at(t, v)+d.x*sample_at(t, vec2f(w.x, v.y)))
        +d.y*(a.x*sample_at(t, vec2f(u.x, w.y))+bc.x*sample_at(t, vec2f(v.x, w.y))+d.x*sample_at(t, w));
    let q = clamp(vec2i(p-0.5), vec2i(0), vec2i(sz)-vec2i(2));
    let l = textureLoad(t, q, 0); let m = textureLoad(t, q+dx, 0);
    let n = textureLoad(t, q+dy, 0); let o = textureLoad(t, q+dx+dy, 0);
    return clamp(r, min(min(l, m), min(n, o)), max(max(l, m), max(n, o)));
}
@compute @workgroup_size(8, 8) fn dye(@builtin(global_invocation_id) id: vec3u) {
    let q = departure(vel, uv_of(id.xy));
    textureStore(dst, id.xy, cubic(src, q)*f.g[0].z);
}
@compute @workgroup_size(8, 8) fn marble(@builtin(global_invocation_id) id: vec3u) {
    let uv = uv_of(id.xy);
    var p = uv*aspect;
    var ink = vec4f(0.0);
    var relief = vec4f(0.0);
    let px = 0.75/f32(textureDimensions(src).y);
    // Undo each displacement in reverse paint order. The subtracted
    // squared radius is the area injected during just this step.
    for (var i = i32(f.g[0].w)-1; i>=0; i--) {
        let a = f.g[8+i];
        let c = a.xy*aspect;
        let d = p-c;
        let r = sqrt(a.z);
        let k = (1.0-smoothstep(r-px, r+px, length(d)))*(1.0-ink.w);
        let col = f.g[12+i];
        ink += k*vec4f(col.rgb, 1.0);
        relief += k*vec4f(col.w, a.w, 0.0, 0.0);
        p = c+d*sqrt(max(0.0, 1.0-a.z/max(dot(d, d), 1e-10)));
    }
    let comb = f.g[2];
    let s = dot(p, vec2f(-comb.y, comb.x))/0.16+comb.w;
    let up = select(aspect-p, p, comb.xy>vec2f(0.0));
    p -= comb.xy*comb.z*smoothstep(0.0, 0.3, dot(up, abs(comb.xy)))*0.05/(abs(s-round(s))*0.16+0.05);
    var q = p/aspect;
    q -= sample_at(vel, q).xy*f.g[0].x;
    var old: vec4f;
    var prop: vec4f;
    if f.g[0].z>0.5 {
        let k = i32(floor(14.0*(q.y+0.05*sin(q.x*7.0)+0.03*sin(q.x*17.0))))&7;
        let band = f.g[16+k];
        old = vec4f(band.xyz, 1.0);
        prop = vec4f(band.w, f.g[24+k/4][k%4], 0.0, 0.0);
    } else {
        old = cubic(src, q);
        prop = cubic(aux, q);
    }
    textureStore(dst, id.xy, ink+old*(1.0-ink.w));
    textureStore(props, id.xy, relief+prop*(1.0-ink.w));
}

fn gradient(t: texture_2d<f32>, uv: vec2f, r: f32) -> vec4f {
    let e = r/vec2f(textureDimensions(t));
    let a = sample_at(t, uv+vec2f(e.x, 0.0))-sample_at(t, uv-vec2f(e.x, 0.0));
    let b = sample_at(t, uv+vec2f(0.0, e.y))-sample_at(t, uv-vec2f(0.0, e.y));
    return vec4f(a.x, b.x, a.w, b.w);
}
@fragment fn fs_fluid(i: Full) -> @location(0) vec4f {
    // The meniscus shears on the leading edge while the two jets roll
    // up. Sample pigment and relief at the same displaced point. Keeping
    // this short elastic motion out of feedback preserves the fine folds.
    let a = (i.uv-f.g[4].xy)*aspect;
    let b = (i.uv-f.g[5].xy)*aspect;
    let twist = a*weight(a, 0.208)-b*weight(b, 0.208);
    let uv = i.uv+vec2f(-twist.y, twist.x)*0.6*f.g[2].y/aspect;
    let d = sample_at(src, uv);
    let n = normalize(vec3f(-3.0*gradient(src, uv, 1.5).zw, 1.0));
    let l = normalize(vec3f(-0.5, 0.6, 0.65));
    let shine = pow(saturate(dot(n, normalize(l+vec3f(0.0, 0.0, 1.0)))), 60.0)*f.g[1].w;
    let bg = mix(vec3f(0.004, 0.004, 0.008), f.g[1].xyz*f.g[1].xyz*0.03,(1.0-i.uv.y)*0.8);
    let lit = d.rgb/max(0.001, d.a)*(0.35+0.75*saturate(dot(n, l)))*smoothstep(0.0, 0.6, d.a);
    let c = mix(bg, lit, smoothstep(0.02, 0.35, d.a))+shine*smoothstep(0.05, 0.3, d.a)*vec3f(1.0, 0.97, 0.92);
    return vec4f(c*ACES_MATCH*f.g[2].x, 1.0);
}
fn panel(p: vec2f, r: vec2f, w: f32) -> f32 {
    let d = abs(p)-r;
    return 1.0-smoothstep(-w, w, length(max(d, vec2f(0.0)))+min(max(d.x, d.y), 0.0));
}
fn hash(p: vec2u) -> f32 {
    var x = p.x*1664525u+p.y*1013904223u;
    x = (x^(x>>16u))*0x7feb352du; x = (x^(x>>15u))*0x846ca68bu;
    return f32((x^(x>>16u))&0xffffffu)/16777216.0;
}
@fragment fn fs_marble(i: Full) -> @location(0) vec4f {
    let uv = i.uv;
    let a = sample_at(src, uv).rgb;
    let m = sample_at(aux, uv).y;
    let g = gradient(aux, uv, 1.0)+0.7*gradient(aux, uv, 4.0)+0.45*gradient(aux, uv, 12.0);
    let n = normalize(vec3f(-g.xy*f.g[1].y, 1.0));
    let v = normalize(vec3f((1.0-2.0*uv)*vec2f(0.35, 0.2), 1.0));
    let l = normalize(vec3f(-0.45, 0.55, 0.7));
    let h = normalize(l+v);
    let r = reflect(-v, n);
    let q = r.xy/max(0.05, r.z);
    let env = vec3f(0.02, 0.02, 0.025)*(0.3+0.7*saturate(r.z))
        +1.5*panel(q-vec2f(-0.2, 0.1), vec2f(0.14, 0.07), 0.07)*vec3f(1.0, 0.98, 0.95)
        +0.8*panel(q-vec2f(0.28, -0.05), vec2f(0.03, 0.16), 0.03)*vec3f(0.95, 0.97, 1.0);
    let diff = saturate(dot(n, l));
    let spec = pow(saturate(dot(n, h)), 80.0)*2.5*f.g[1].x;
    let base = a*(0.22+0.85*diff)+env*(0.04+0.96*pow(1.0-saturate(dot(n, v)), 5.0))*f.g[1].x+spec;
    let cell = vec2u(uv*vec2f(textureDimensions(aux))*0.5);
    let flake = normalize(n+0.6*vec3f(hash(cell+vec2u(17u))-0.5, hash(cell+vec2u(31u))-0.5, 0.0));
    let glint = pow(saturate(dot(flake, h)), 400.0)*step(0.6, hash(cell))*(3.0+4.0*f.g[1].z);
    let gold = a*(0.16+0.4*diff)+a*env*(0.8+0.6*f.g[1].x)+spec*mix(a, vec3f(1.0), 0.3)+glint*mix(a, vec3f(1.0), 0.5);
    return vec4f(mix(base, gold, saturate(m))*f.g[1].w*ACES_MATCH, 1.0);
}
