// An electrified miniature. Use the same metre coordinates for the
// sleepers, copper rail caps and light, even on the bank of a bridge.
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
    return V(f.view_proj*vec4f(wp,1.0),wp,n,select(uv,p.xz,draw.p.x==2.0));
}

fn sy_strip(x: f32) -> f32 { return exp(-x*x); }

// Return hot core, coloured spill and the reflection on each rail.
fn sy_packet(s: f32, across: f32) -> vec3f {
    let d = fract((draw.p.y-s+1.0)/16.0)*16.0-1.0;
    let kick = f.g[0].x;
    let len = 3.0 + 5.2*draw.p.z + 2.7*kick;
    let age = clamp(d/len,0.0,1.0);
    let fork = smoothstep(0.0,0.38,age)*(0.032+0.382*kick);
    let lateral = abs(across-fork);
    let w = 0.044 + 0.096*(1.0-age) + 0.041*f.g[0].y;
    let trail = smoothstep(-0.25,0.07,d)*(1.0-smoothstep(0.19,1.0,age));
    let pulse = sy_strip(d*3.45);
    let core = trail*sy_strip(lateral/w)+pulse*sy_strip(across*4.5);
    let aura = (trail+0.78*pulse)*sy_strip(lateral*1.85);
    let reflection = trail*(0.18+0.62*kick)+pulse;
    return vec3f(core,aura,reflection);
}

@fragment
fn fs_main(i: V) -> @location(0) vec4f {
    let p = i.wp;
    let x = p.x;
    let y = abs(i.uv.y);
    let z = abs(p.z);
    let lamp_x = 4.5*(fract(x/4.5+0.5)-0.5);
    let pool = sy_strip(lamp_x*0.73)*sy_strip((z-7.46)*0.80);
    let amber = vec3f(1.0,0.38,0.074);
    let copper = vec3f(0.84,0.365,0.158);
    let steel = vec3f(0.28,0.48,0.83);
    var col = vec3f(0.0);
    if draw.p.x == 0.0 {
        let n = normalize(i.n);
        let pos = i.uv.x;
        let beam = mix(sy_packet(-pos,y),sy_packet(pos,y),draw.p.w);
        let hue = draw.e.rgb;
        let tie = abs(fract(pos/0.48+0.5)-0.5);
        let sleeper = 1.0-smoothstep(0.19,0.26,tie);
        let bolt = sy_strip((y-0.706)*23.0)*sy_strip(tie*10.0);
        let rail = smoothstep(0.486,0.529,y)*(1.0-smoothstep(0.58,0.619,y));
        let joint = smoothstep(0.014,0.036,abs(fract(pos/3.84+0.5)-0.5));
        let rim = sy_strip((y-0.882)*30.0);
        let metallic = joint*(rail+0.32*rim+0.57*bolt);
        let view = normalize(f.cam.xyz-p);
        let shine = sy_strip((reflect(-view,n).x-0.19*f.g[0].z)*5.2);
        let high = smoothstep(0.32,1.1,p.y);
        col = steel*(0.023+0.082*sleeper+0.038*high)*(0.28+0.72*max(n.y,0.0));
        col += metallic*(copper*(0.37+0.28*high)+steel*shine*0.54);
        col += hue*(4.1*beam.x+0.85*beam.y+1.36*metallic*beam.z)+vec3f(0.62)*beam.x*beam.x;
        col += amber*pool*(0.3+metallic);
    } else if draw.p.x == 1.0 {
        // Ballast between the decks and a narrow service walk outside.
        let seam = abs(fract(x/1.5+0.5)-0.5);
        let speck = fract(52.982*fract(dot(floor(p.xz*21.0),vec2f(0.06711,0.00584))));
        let walk = smoothstep(6.91,7.04,z)*smoothstep(0.006,0.03,seam);
        col = steel*(0.012+0.029*speck+0.06*walk)+amber*pool*(0.24+0.21*speck);
        col *= 1.0-smoothstep(7.7,9.0,z);
    } else {
        let bulb = sy_strip(11.0*y)*(1.0-smoothstep(0.30,0.35,abs(i.uv.x)));
        col = steel*0.14+amber*(0.26+5.2*bulb)*max(i.n.y,0.0);
    }
    let fall = 1.0-0.6*smoothstep(10.0,18.0,abs(x));
    return vec4f(ACES_MATCH*fall*col,1.0);
}
