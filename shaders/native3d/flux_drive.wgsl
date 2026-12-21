// Variable-pitch blades, sealed around the leading and trailing edges.
struct Frame { vp: mat4x4f, cam: vec4f, g: array<vec4f,128> }
struct Draw { m: array<vec4f,3>, nm: array<vec4f,3>, p: vec4f, e: vec4f }
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<uniform> d: Draw;
const TAU = 6.28318530718;
const FIRE = vec3f(1.,0.194,0.034);
const ICE = vec3f(0.31,0.65,1.);
struct V {
    @builtin(position) pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
    @location(3) band: vec4f,
}

fn foil(uv:vec2f, index:f32, note:f32) -> vec3f {
    let rear = d.p.x-1.;
    let phase = index*f.g[1].x;
    let kick = f.g[0].z;
    let bass = f.g[0].w;
    let x = uv.x;
    let theta = TAU*uv.y;
    // Pinch the section to a rounded end inside the opening.
    let cap = sqrt(smoothstep(0.,0.066,x));
    let v = -cos(theta)*cap;
    let pitch = 0.49 + 0.36*note + 0.27*kick + 0.17*sin(phase*2.+f.g[0].y);
    let throat = 0.235+0.14*kick+0.06*bass+0.064*note-0.034*rear;
    let r = mix(throat,1.11-0.055*rear,x) + 0.025*v;
    let sweep = (1.-x)*(0.61+0.19*bass+0.12*kick+0.15*f.g[1].z) + 0.11*sin(x*4.);
    let a = d.p.y+phase+(1.-2.*rear)*sweep+0.54*f.g[1].x*v*cos(pitch);
    let z = -0.12+0.36*rear+0.105*x-0.13*sin(3.14*x)
          + r*0.13*v*sin(pitch)-0.029*sin(theta)*cap;
    return vec3f(r*cos(a),r*sin(a),z);
}

@vertex fn vs_main(@location(0) p:vec3f, @location(1) n:vec3f, @location(2) uv:vec2f) -> V {
    if d.p.x==0. {
        let q = vec3f(p.xy*16.,0.56);
        return V(f.vp*vec4f(q,1.),q,n,uv,vec4f(0.));
    }
    if d.p.x==3. {
        return V(f.vp*vec4f(p,1.),p,n,uv,vec4f(0.));
    }
    let band = f.g[2u+u32(p.z)];
    let q = foil(uv,p.z,band.w);
    let du = foil(uv+vec2f(0.001,0.),p.z,band.w)-q;
    let dv = foil(uv+vec2f(0.,0.001),p.z,band.w)-q;
    let normal = normalize(select(cross(dv,du),vec3f(-q.xy,0.),uv.x==0.));
    return V(f.vp*vec4f(q,1.),q,normal,uv,band);
}

fn peak(x:f32) -> f32 { return exp(-x*x); }
fn slots(n:f32,a:f32) -> f32 { return abs(fract(n*a+0.5)-0.5); }

// Shear the combustion pattern around the exhaust. Sample Cartesian
// noise after the twist so there is no join at the back of the circle.
fn spark(p:vec2f) -> f32 {
    var v = fract(p.xyx*vec3f(0.1031,0.11369,0.13787));
    v += dot(v,v.yzx+19.19);
    return fract((v.x+v.y)*v.z);
}
fn plume(p:vec2f) -> f32 {
    let b = floor(p);
    let u = smoothstep(vec2f(0.),vec2f(1.),fract(p));
    return mix(mix(spark(b),spark(b+vec2f(1.,0.)),u.x),
               mix(spark(b+vec2f(0.,1.)),spark(b+1.),u.x),u.y);
}

// Cooling slots and concentric turned lands on the back of the housing.
fn casing(p:vec2f) -> vec3f {
    let r = length(p);
    let a = atan2(p.y,p.x+1e-8)/TAU;
    let t = f.g[0].x;
    let kick = f.g[0].z;
    let core = 0.124+0.068*kick+0.04*f.g[0].w;
    let h = r-core;
    var col = vec3f(0.);
    if r<0.67 {
        let spin = TAU*a+4.4*r-2.*t;
        let q = vec2f(cos(spin),sin(spin))*r;
        let eddy = plume(16.*q+vec2f(cos(t),sin(t)));
        let flame = 0.5*eddy+0.34*plume(38.*q+eddy)+0.16*plume(78.*q);
        let heat = max(0.,flame-0.26);
        let jets = sin(17.*spin+eddy*3.);
        col = FIRE*(0.11+heat*(0.9+1.5*jets*jets))*peak(h*8.);
        col += vec3f(7.,1.48,0.14)*peak((h+0.037*(flame-0.5))*48.)*(0.21+heat*2.);
        col += FIRE*(1.6*peak((h+0.035)*176.)+0.68*peak((h+0.055)*210.));
        col *= smoothstep(-0.09,-0.044,h);
    }
    let key = pow(0.5+0.5*cos(TAU*a*2.-0.94+sin(t)),5.);
    let strips = smoothstep(0.05,0.083,slots(36.,a));
    let fins = smoothstep(0.16,0.27,slots(144.,a));
    let groove = 0.76+0.24*cos(510.*r);
    col += ICE*(0.016+0.087*key)*strips*groove*smoothstep(0.56,1.,r);
    col += (0.06+key)*ICE*0.56*peak((r-1.34)*129.);
    col += ICE*(0.19+0.8*key)*peak((r-1.402)*15.)*(1.-fins)*strips;
    col += FIRE*strips*(2.3*peak((r-1.31)*174.)+0.48*peak((r-0.81)*35.));
    col += 0.32*ICE*fins*peak((r-0.67)*10.);
    let bolt = length(vec2f(slots(36.,a)*0.268,r-1.53));
    col += ICE*(0.14+key)*(peak((bolt-0.025)*230.)+0.21*peak(bolt*58.));
    return col*exp(-3.7*max(0.,r-1.03));
}

@fragment fn fs_main(i:V) -> @location(0) vec4f {
    if d.p.x==0. { return vec4f(casing(i.wp.xy),1.); }
    let n = normalize(i.n);
    let view = normalize(f.cam.xyz-i.wp);
    let refl = reflect(-view,n);
    let face = clamp(dot(n,view),0.,1.);
    let fres = pow(1.-face,4.);
    let x = i.uv.x;
    if d.p.x==3. {
        let r = length(i.wp.xy);
        let z = i.wp.z;
        let key = dot(refl,normalize(vec3f(0.87,-0.47,-0.21)));
        let spec = 0.34*peak(3.6*(key+0.1))+0.8*peak(19.*(key-0.05));
        let band = smoothstep(0.06,0.085,slots(14.,x));
        let marks = smoothstep(0.22,0.30,slots(196.,x));
        let chamfer = peak((r-1.116)*195.)+0.74*peak((r-1.207)*210.);
        let anodised = mix(ICE,vec3f(1.,0.56,0.24),chamfer);
        var metal = anodised*(0.035+spec+0.17*fres)*(0.52+0.48*band);
        metal += ICE*marks*peak((r-1.169)*63.)*band*0.31;
        metal += FIRE*band*(1.85*peak((r-1.14)*220.)+0.25*peak((r-1.14)*42.));
        let wall = mix(ICE,FIRE,0.54+0.41*cos(4.*TAU*x));
        metal += wall*(0.22+spec)*peak((z+0.09)*27.);
        return vec4f(metal*exp(-5.*max(0.,z+0.09)),1.);
    }
    let v = 0.5-0.5*cos(TAU*i.uv.y);
    let lip = min(v,1.-v);
    let key = dot(refl,normalize(vec3f(-0.49,0.84,-0.25)));
    let softbox = peak(3.9*(key-0.32))+0.63*peak(5.*(key+0.74));
    let detail = smoothstep(0.02,0.33,lip);
    let strip = detail*(1.5*peak(25.*(key-0.37))+0.38*peak(43.*(key-0.28)));
    let brush = 0.92+0.08*cos(345.*x+9.*v);
    let edge = 0.33*peak(lip*10.)+peak((x-0.985)*110.)+peak((x-0.014)*170.);
    let steel = vec3f(0.24,0.39,0.56);
    let plate = 0.035+0.33*softbox+0.51*strip+0.08*fres;
    var col = steel*plate*brush*(0.43+0.57*sqrt(v));
    col += steel*(0.35+strip+0.68*softbox)*edge;
    // Anodised channel recessed into the foil, with two bright contacts.
    let light = mix(ICE,i.band.rgb,0.82);
    let stop = 0.16+0.61*i.band.w+0.125*f.g[0].z+0.085*f.g[1].y;
    let lit = smoothstep(0.038,0.06,x)*(1.-smoothstep(stop-0.018,stop,x));
    let path = v-0.21-0.06*sin(x*4.);
    col *= 1.-0.83*peak(path*10.);
    col += light*lit*(3.5*peak(path*39.)+0.36*peak(path*7.));
    col += light*peak((x-stop)*144.)*peak(path*11.)*2.8;
    col += (0.8+softbox)*FIRE*peak((x-0.925)*125.)*smoothstep(0.35,0.42,v);
    col += FIRE*(0.24+1.5*edge+1.18*softbox)*exp(-7.2*x);
    col += vec3f(3.5,1.1,0.19)*peak(x*65.);
    col *= (1.-0.68*smoothstep(0.78,0.968,x))*mix(1.,0.32,d.p.x-1.);
    return vec4f(col,1.);
}
