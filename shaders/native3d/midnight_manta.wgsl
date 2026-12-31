// A closed wing disc built from elliptical cross sections, plus the
// cephalic fins and tail. Keep the pattern attached in rest coordinates.
struct Frame { vp: mat4x4f, cam: vec4f, g: array<vec4f,128> }
struct Draw { m: array<vec4f,3>, nm: array<vec4f,3>, p: vec4f, e: vec4f }
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<uniform> d: Draw;
struct V {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec3f,
    @location(1) world: vec3f,
    @location(2) normal: vec3f,
}
const TAU = 6.283185307;
fn bell(x:f32) -> f32 { return exp(-x*x); }
fn hash(p:vec2f) -> f32 {
    let a = fract(p.xyx * vec3f(.1031,.1030,.0973));
    let b = a+dot(a,a.yzx+33.33);
    return fract((b.x+b.y)*b.z);
}
fn point(u:f32, a:f32, side:f32) -> vec3f {
    let t = f.g[0].x;
    let m = f.g[0].y;
    let sa = sin(a);
    let ca = cos(a);
    if d.p.x==2. {
        let r = .072*(1.-.75*u);
        let x = .54*u*sin(5.*u-2.*m);
        return vec3f(x+r*ca, .23*u*sin(7.*u-t)+r*sa, 1.36+2.52*u);
    }
    if d.p.x==3. {
        let w = .146*(1.-.77*u);
        let curl = .16*sin(3.4*u)+.075*u*f.g[1].z;
        return vec3f(side*(.48+curl+w*ca), .075-.22*u+.27*u*u*u+w*sa, -1.24-1.09*u);
    }
    let span = 2.*u-1.;
    let s = min(1.,abs(span));
    let core = bell(s*4.4);
    let nose = -1.58+2.32*pow(s,1.43);
    let rear = .74+1.06*core-.18*sin(s*3.14159);
    let chord = .5*(1.+ca);
    let z = mix(nose,rear,chord);
    let thickness = (.39*core+.118*(1.-s))*sqrt(max(0.,1.-s*s));
    // A travelling bend reaches the tips and trailing edge last.
    let lag = chord*(1.-smoothstep(.6,1.,s));
    let bend = t-2.95*s-1.08*lag;
    let lift = f.g[0].w*s*s*(1.72*sin(bend)+.29*sin(2.*bend))*(1.-.28*lag);
    let edge = .14*s*sin(8.*s+2.*m)*lag;
    let x = span*(4.28-.32*s*s*abs(sin(bend)));
    return vec3f(x, sa*thickness + lift + edge + .09*core*sin(chord*3.14), z);
}
@vertex fn vs_main(@builtin(vertex_index) vi:u32,@builtin(instance_index) id:u32) -> V {
    if d.p.x==0. {
        let p = vec2f(2.*f32(vi&1u)-1.,1.-2.*f32(vi>>1u));
        return V(vec4f(p,.99999,1.),vec3f(p,0.),vec3f(0.),vec3f(0.));
    }
    let u = f32(id%u32(d.p.y)+(vi&1u))/d.p.y;
    let a = TAU*f32(vi>>1u)/d.p.z;
    let side = select(-1.,1.,f32(id)>=d.p.y);
    let p = point(u,a,side);
    let du = point(min(1.,u+.001),a,side)-point(max(0.,u-.001),a,side);
    let da = point(u,a+.012,side)-point(u,a-.012,side);
    let n = cross(du,da);
    return V(f.vp*vec4f(p,1.),vec3f(u,cos(a),sin(a)),p,n*inverseSqrt(max(1e-15,dot(n,n))));
}

fn plankton(p:vec2f, t:f32) -> f32 {
    let cell = p+vec2f(.32*sin(t),.45*cos(t));
    let h = hash(floor(cell));
    let q = fract(cell)-.18-.64*vec2f(h,hash(floor(cell)+17.));
    return smoothstep(.71,1.,h)*(.12*bell(length(q)*8.)+.72*bell(length(q)*32.));
}
fn water(p:vec2f) -> vec3f {
    let t = f.g[0].y;
    let sun = vec2f(-.58+.34*sin(t),1.54);
    let delta = p-sun;
    let x = delta.x/(sun.y-p.y);
    let ripples = sin(18.*x+sin(t))+sin(35.*x+.9*cos(t))+.6*sin(86.*x+.7*sin(2.*t));
    let scatter = .49+.13*ripples+.1*sin(96.*x+.9*sin(20.*x-t))+.09*cos(x*53.-t);
    let rays = exp(-.39*dot(delta,delta))*pow(max(.0,scatter),3.);
    let fade = exp(-1.45*length(delta));
    let specs = plankton(p*12.,t)+.41*plankton(p*28.,2.*t);
    return vec3f(.0007,.001,.012)+vec3f(.026,.36,.69)*(1.26*fade+.36*rays)
        + vec3f(.21,.84,1.)*(.65*specs+.032*exp(-dot(p,p)));
}
@fragment fn fs_main(i:V) -> @location(0) vec4f {
    if d.p.x==0. { return vec4f(water(i.uv.xy*vec2f(f.g[1].x,1.)),1.); }
    let t = f.g[0].y;
    let eye = normalize(f.cam.xyz-i.world);
    let n = normalize(i.normal+1e-8);
    let rim = pow(1.-clamp(abs(dot(eye,n)),0.,1.),2.7);
    let l = normalize(vec3f(-.64,.86,-.25));
    let sun = max(0.,dot(n,l));
    let blue = mix(vec3f(.023,.48,1.),f.g[2].rgb,.24);
    let pearl = vec3f(.36,1.,.92);
    let u = i.uv.x;
    if d.p.x>1. {
        let filament = bell(3.4*(i.uv.y-.65));
        let striation = .6+.4*cos(28.*u-t*3.);
        return vec4f(blue*(.32*rim+.075)+pearl*(.28+.39*striation)*filament,1.);
    }
    let s = abs(2.*u-1.);
    let v = i.uv.y*.5+.5;
    let idx = s*23.;
    let bin = min(22u,u32(idx));
    let band = mix(f.g[3u+bin].x,f.g[4u+bin].x,idx-f32(bin));
    let wave = .5+.5*cos(12.*s-2.*f.g[0].x+v*3.);
    let glint = bell((s-.58-.32*sin(f.g[1].w+v)) * 17.);
    let shoulder = bell((s-.17-.13*v)*18.)*(1.-smoothstep(.24,.65,v));
    let flank = bell((v-.74+.21*s+.065*sin(s*12.+t))*28.);
    let cord = .52+.48*cos(190.*s-7.*v+2.4*sin(19.*s+2.*v));
    let spine = bell(s*19.);
    let hide = vec3f(.006,.031,.075)+blue*(.06+.29*wave)*(.21+.79*cord)*smoothstep(.1,.6,s);
    let sheen = pow(max(0.,dot(n,normalize(l+eye))),19.);
    var col = hide*(.41+.73*sun)+blue*(.61*rim+.32*sheen+.12*spine);
    let spots = vec2f(37.*s+.52*sin(v*9.+s*15.),16.*v*(1.1-.83*s)+2.1*sin(s*7.));
    let h = hash(floor(spots));
    let spot = fract(spots)-.25-.5*vec2f(h,hash(floor(spots)+7.));
    let size = .034+.122*h*h+.047*band;
    let dots = bell(length(spot)/size)*smoothstep(.18,.62,h);
    let edge = .62*bell(v*43.)+bell((v-.98)*66.);
    let running = .19+.94*wave+.83*band+.65*glint;
    let markings = (1.54*dots+.29*shoulder+.28*edge+.16*flank)*running;
    col += blue*glint*(.13+.33*band)*cord;
    col += mix(blue,pearl,.35+.55*wave)*(markings+.42*rim);
    let socket = vec2f((s-.184)*40.,(v-.063)*28.);
    let iris = length(socket);
    let spec = bell(6.*length(socket-vec2f(.23,.18)));
    let pupil = vec3f(.001,.004,.012)+vec3f(.55,.27,.07)*bell((iris-.61)*11.)+.76*spec;
    col = mix(col,pupil,1.-smoothstep(.72,1.18,iris));
    return vec4f(col,1.);
}
