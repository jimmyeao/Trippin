// The armour stays dark between the luminous scales.
const ACES_MATCH = 0.6;
struct Frame {
    view_proj: mat4x4f,
    cam: vec4f,
    g: array<vec4f,128>,
}
struct Draw {
    m: array<vec4f,3>,
    nm: array<vec4f,3>,
    p: vec4f,
    e: vec4f,
}
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<uniform> draw: Draw;
struct V {
    @builtin(position) pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
}

@vertex
fn vs_main(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f) -> V {
    let v = vec4f(p,1.0);
    let wp = vec3f(dot(draw.m[0],v),dot(draw.m[1],v),dot(draw.m[2],v));
    let wn = vec3f(dot(draw.nm[0].xyz,n),dot(draw.nm[1].xyz,n),dot(draw.nm[2].xyz,n));
    return V(f.view_proj*vec4f(wp,1.0),wp,normalize(wn),uv);
}

fn shine(d: f32) -> f32 { return exp(-d*d); }

@fragment
fn fs_main(i: V) -> @location(0) vec4f {
    let p = i.wp;
    let t = f.g[0].x;
    let n = normalize(i.n);
    let v = normalize(f.cam.xyz-p);
    let ndv = clamp(abs(dot(v,n)),0.0,1.0);
    let night = vec3f(0.009,0.011,0.026);
    let frost = vec3f(0.18,0.65,1.0);
    let violet = f.g[1].rgb;
    let amber = f.g[2].rgb;
    let silk = f.g[3].rgb;
    var col = night;
    if draw.p.x == 3.0 {
        let dusk = p.xy*vec2f(0.077,0.14);
        let haze = exp(-dot(dusk,dusk));
        col = night*0.52 + haze*(0.17*violet+0.063*frost);
    } else if draw.p.x == 2.0 {
        let band = shine(6.3*sin(18.0*p.y));
        let rim = pow(1.0-ndv,2.0);
        col = night+silk*(0.19*band+0.78*rim)+frost*0.12;
        col += amber*0.31*shine(p.x*20.0);
    } else {
        let hind = draw.p.x>0.5;
        let r = i.uv.y;
        let u = i.uv.x;
        let cells = select(13.0,9.0,hind);
        let a = cells*u;
        let bin = min(u32(a),12u);
        let reading = f.g[4u+bin].x;
        let cell = fract(a)-0.5;
        let vein = 0.5-abs(cell);
        let end = 0.82+0.045*cos(6.283*cell)-0.066*sin(u*17.0);
        let outline = min(vein*r,min(r-0.076,end-r));
        let pane = smoothstep(0.006,0.037,outline);
        let boundary = 0.17+reading*0.58+0.07*cos(7.0*u+t);
        let filled = 1.0-smoothstep(boundary-0.058,boundary+0.037,r);
        let shimmer = 0.5+0.5*cos(5.0*r+3.0*u+1.6*sin(t)+6.0*ndv);
        let gleam = shine((r-0.56-0.25*sin(t+5.0*u))*15.0);
        let colour = mix(violet,amber,smoothstep(0.12,0.88,r));
        let dye = mix(colour,mix(frost,silk,shimmer),0.21+0.45*shimmer);
        let scales = 0.92+0.08*cos(205.0*r+1.5*cos(22.0*a));
        col = night+pane*scales*(dye*(0.59+1.6*filled)+gleam*silk*0.72);
        col += 0.33*silk*shine((outline-0.026)*84.0);
        // Each eyespot crosses several veins. Its centre stays fixed in
        // wing coordinates while the angled reflection moves across it.
        let eye = (i.uv-select(vec2f(0.49,0.65),vec2f(0.44,0.64),hind))*vec2f(10.1,6.9);
        let e = length(eye)*select(1.42,1.0,hind);
        let ring = amber*shine((e-0.88)*10.0)+frost*shine((e-0.59)*12.0);
        let pupil = night+ring*1.65+silk*1.9*shine(length(eye-vec2f(-0.11,0.17))*11.0);
        col = mix(pupil,col,smoothstep(0.98,1.09,e));
        let dot_uv = vec2f(cell*3.7,(r-0.921)*31.0);
        col += (silk+0.35)*1.6*exp(-dot(dot_uv,dot_uv));
        col += (amber+frost*0.21)*smoothstep(0.981,0.997,r)*1.37;
        col *= smoothstep(0.0,0.18,r)*(0.70+0.30*ndv);
    }
    return vec4f(ACES_MATCH*col,1.0);
}
