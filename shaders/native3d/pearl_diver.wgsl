// Raking sunlight through seawater. The mother of pearl changes colour
// with view angle and picks up warm secondary light from the other valve.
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
fn vs_main(@location(0) p: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f) -> V {
    var q = p;
    var n = normal;
    if draw.p.x==4.0 {
        let y = uv.y;
        let a = 5.1*y+draw.p.w+f.g[0].x;
        let width = 0.038+0.38*sin(3.14159*y);
        q = vec3f(y*y*draw.p.y+0.37*y*sin(a)+(uv.x-0.5)*width,
                  y*draw.p.z, 0.25*y*cos(a)+0.11*abs(uv.x-0.5));
        n = normalize(vec3f(uv.x-0.5,0.22*cos(a),-1.0));
    }
    let v = vec4f(q,1.0);
    let wp = vec3f(dot(draw.m[0],v),dot(draw.m[1],v),dot(draw.m[2],v));
    let wn = vec3f(dot(draw.nm[0].xyz,n),dot(draw.nm[1].xyz,n),dot(draw.nm[2].xyz,n));
    return V(f.view_proj*vec4f(wp,1.0),wp,normalize(wn),uv);
}

// Two crossing wave trains focus the light into moving broken ribbons.
// Everything in the water samples the same pattern in world coordinates.
fn sun(p: vec3f) -> f32 {
    let t = f.g[0].x;
    let q = (p.xz+p.y*vec2f(0.41,0.29))*1.5;
    let a = sin(q.x+0.82*sin(q.y*1.7+t)+t)+cos(q.y+sin(q.x*1.6-t)-t);
    let b = sin(q.y*1.3+sin(q.x+2.0*t))+cos(q.x*1.8+0.73*cos(q.y-t));
    return 0.52*exp(-27.0*a*a)+0.38*exp(-38.0*b*b);
}

@fragment
fn fs_main(i: V) -> @location(0) vec4f {
    let t = f.g[0].x;
    let p = i.wp;
    let v = normalize(f.cam.xyz-p);
    let n = normalize(i.n);
    let light = normalize(vec3f(-0.54+0.23*sin(t),0.87,-0.49));
    let h = normalize(light+v);
    let nl = max(0.0,dot(n,light));
    let nh = max(0.0,dot(n,h));
    let nv = clamp(dot(n,v),0.0,1.0);
    let fres = pow(1.0-nv,3.0);
    let water = vec3f(0.015,0.099,0.155);
    let cyan = vec3f(0.22,0.80,0.95);
    let warm = f.g[3].rgb;
    let rose = f.g[2].rgb;
    let d = length(p-f.g[1].xyz)-f.g[0].z;
    let pool = sun(p);
    let rays = p.x+0.47*p.y+0.41*sin(t);
    let shafts = 0.54+0.27*cos(0.67*rays)+0.19*sin(1.27*rays+0.62*cos(0.8*rays+t));
    var col = water;
    if draw.p.x==3.0 {
        // Distant shafts fade down into the dark water behind the bed.
        let top = smoothstep(0.0,14.0,p.y);
        col = water*mix(0.26,(0.45+1.88*top)*(0.28+1.12*shafts),smoothstep(0.0,4.2,p.y));
        col += cyan*0.22*pow(shafts,5.0)*top;
    } else if draw.p.x==2.0 {
        let sand = vec3f(0.24,0.31,0.36)*(0.16+0.49*pool);
        let shadow = smoothstep(1.7,5.4,length(p.xz*vec2f(0.77,1.0)));
        let bounce = warm*0.13*exp(-0.61*abs(p.z+4.0)-0.34*abs(p.x));
        col = mix((sand+bounce)*(0.13+0.87*shadow),water*0.26,smoothstep(3.0,17.0,p.z));
    } else if draw.p.x==4.0 {
        let vein = exp(-33.0*abs(i.uv.x-0.5));
        let barbs = 0.5+0.5*sin(i.uv.y*152.0-9.0*abs(i.uv.x-0.5));
        let leaf = mix(water,rose*0.32,i.uv.y);
        col = leaf*(0.33+0.35*barbs+0.44*pool)+cyan*(0.035+0.16*vein)*i.uv.y;
    } else {
        let pearl = draw.p.x==1.0;
        let bands = 0.5+0.5*cos(280.0*i.uv.y+1.6*sin(17.0*i.uv.y));
        let glaze = 0.5+0.5*cos(vec3f(0.0,2.13,4.19)+8.5*nv+2.6*n.y+0.36*sin(t));
        let lustre = mix(rose,cyan,glaze)*0.71+warm*0.29;
        let reflected = reflect(-v,n);
        let window = smoothstep(0.29,0.82,reflected.y);
        if pearl {
            let shell = smoothstep(0.0,0.45,-reflected.y);
            col = vec3f(0.31,0.36,0.45)*(0.43+nl);
            col += lustre*(0.23+0.54*fres)+warm*0.31*shell;
            col += vec3f(0.63,0.89,1.0)*window*(0.36+0.21*pool);
            col += vec3f(1.0,0.95,0.83)*(3.1*pow(nh,172.0)+0.64*pow(nh,21.0));
        } else {
            let growth = 0.87+0.13*bands;
            let rim = smoothstep(0.92,1.0,i.uv.y);
            let shade = 0.22+0.78*smoothstep(0.02,1.18,d);
            let enamel = mix(vec3f(0.55,0.51,0.53),lustre,0.62);
            col = enamel*(0.18+0.67*nl+0.46*pool)*growth*shade;
            col += lustre*(0.42*fres+0.31*window+0.45*rim);
            col += vec3f(1.0,0.93,0.89)*(1.11*pow(nh,49.0)+0.15*rim*bands);
            col += warm*0.20*exp(-1.8*max(0.0,d));
        }
    }
    return vec4f(col*ACES_MATCH,1.0);
}
