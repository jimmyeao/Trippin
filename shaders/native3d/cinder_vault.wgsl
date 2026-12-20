// Projection masks in object space on a stepped basalt ceiling.
struct Frame {
    vp: mat4x4f, cam: vec4f, g: array<vec4f,128>,
}
struct Draw {
    m: array<vec4f,3>, nm: array<vec4f,3>, p: vec4f, e: vec4f,
}
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<uniform> d: Draw;
struct V {
    @builtin(position) pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) normal: vec3f,
    @location(2) local: vec3f,
}
@vertex fn vs_main(@location(0) p:vec3f,@location(1) n:vec3f) -> V {
    let v = vec4f(p,1.);
    let wp = vec3f(dot(d.m[0],v),dot(d.m[1],v),dot(d.m[2],v));
    let wn = vec3f(dot(d.nm[0].xyz,n),dot(d.nm[1].xyz,n),dot(d.nm[2].xyz,n));
    return V(f.vp*vec4f(wp,1.),wp,wn,p);
}
fn bell(x:f32) -> f32 { return exp(-x*x); }
fn grade(x:f32) -> vec4f {
    let k = 31.*clamp(x,0.,1.);
    let j = min(30u,u32(k));
    return mix(f.g[j+2u],f.g[j+3u],k-f32(j));
}
fn hash(p:vec2f) -> f32 {
    var v = fract(p.xyx*vec3f(0.1031,0.11369,0.13787));
    v += dot(v,v.yzx+19.19);
    return fract((v.x+v.y)*v.z);
}
fn noise(p:vec2f) -> f32 {
    let b = floor(p);
    let u = smoothstep(vec2f(0.),vec2f(1.),fract(p));
    return mix(mix(hash(b),hash(b+vec2f(1.,0.)),u.x),
               mix(hash(b+vec2f(0.,1.)),hash(b+1.),u.x),u.y);
}
fn ggx(n:vec3f,v:vec3f,l:vec3f,a:f32) -> f32 {
    let nh = max(0.,dot(n,normalize(v+l)));
    let nl = max(0.,dot(n,l));
    let nv = max(0.,dot(n,v));
    let q = 1.+nh*nh*(a*a-1.);
    return nl*a*a/(3.14159*q*q*max(0.05,4.*mix(nl,1.,a*0.5)*mix(nv,1.,a*0.5)));
}

@fragment fn fs_main(i:V) -> @location(0) vec4f {
    let p = i.wp;
    let q = i.local;
    let v = normalize(f.cam.xyz-p);
    let n = normalize(i.normal);
    let t = f.g[0].x;
    let m = f.g[0].y;
    let kick = f.g[0].z;
    let row = d.p.y;
    let lamp = vec3f(0.,f.g[1].x,0.);
    let ray = lamp-p;
    let blue = vec3f(0.044,0.24,0.62);
    let amber = vec3f(1.,0.41,0.083);
    let fire = grade(0.62+0.17*sin(m)).rgb;
    let dist = distance(f.cam.xyz,p);
    let fog = 1.-exp(-max(0.,dist-13.)*0.048);
    let fogCol = blue*0.091+fire*0.078*bell((p.y-5.)*0.24);
    if d.p.x==0. || d.p.x==3. {
        let st = p.xy*0.22+vec2f(1.5*sin(t),row-1.8*sin(m));
        let dust = noise(st+noise(st*0.73))+0.47*noise(st*3.7)+0.19*noise(st*9.5);
        let shafts = pow(max(0.,cos(p.x*0.78+0.09*p.y)),9.);
        let fill = bell((p.y-5.)*0.19)*bell(p.x*0.07);
        if d.p.x==0. {
            return vec4f((blue*(0.043+0.134*shafts)+fire*fill*0.105)*(0.4+0.75*dust),1.);
        }
        let hot = bell((p.y-4.4)*0.34)*bell(p.x*0.26);
        let mist = (fire*hot*0.47+blue*shafts*0.12+blue*0.068)*dust*dust;
        return vec4f(mist*select(0.085,0.48,row>0.),0.);
    }
    let l = normalize(ray);
    let nv = clamp(dot(v,n),0.,1.);
    let fres = pow(1.-nv,5.);
    let tex = vec2f(p.x+0.65*p.z,p.y-0.19*p.z);
    let pores = noise(tex*33.);
    let patina = noise(tex*3.+0.124*pores);
    let rough = 0.11+0.11*patina+0.044*pores;
    let lambert = max(0.,dot(n,l));
    let material = vec3f(0.11,0.13,0.18)*(0.43+0.51*patina+0.24*pores);
    let key = ggx(n,v,l,rough);
    let light = material*lambert+vec3f(0.09+0.5*fres)*key;
    var col = light*(fire+amber*0.3)*35./(3.+dot(ray,ray));
    if d.p.x==1. {
        let grooves = cos((q.x+q.z)*29.);
        let wash = grade(0.49+0.39*sin(m+row*0.36+d.p.z)).rgb;
        let z = 0.5*q.z+0.5;
        let rim = bell((z-0.105)*27.)*abs(n.x);
        let y = p.y-4.-2.9*sin(t*2.+row*0.53+d.p.z)-kick*5.1;
        col += (blue+wash*0.27)*(0.062+0.038*grooves)*abs(n.x);
        col += wash*(1.19*rim+0.082)*bell(0.46*y);
        col += (blue+wash*0.36)*bell((y+1.73)*4.2)*abs(n.x)*0.48;
        col *= 0.58+0.42*smoothstep(0.,0.7,p.y);
    } else {
        let width = d.p.w;
        let height = f.g[1].z;
        let corner = min(abs(q.x),abs(q.z));
        let along = width-corner;
        let ledge = width-max(abs(q.x),abs(q.z));
        let lip = height*0.5+q.y*d.p.z;
        let mask = grade(row*0.046+0.023);
        let band = 0.5+0.5*sin(0.43*row-2.*m-3.76*kick+0.41*along);
        let sweep = 0.29+0.21*sin(2.*t+0.16*row)+0.46*kick;
        let zone = (along/width-sweep)*6.;
        let projection = bell(zone)*(0.22+0.78*band)+0.64*pow(band,6.);
        let source = grade(0.42+0.33*cos(0.23*row+t)+0.14*along/width).rgb;
        let occlusion = 1.-0.83*smoothstep(0.17,0.43,ledge);
        let edge = bell((lip-0.069)*44.)+0.75*bell((ledge-0.073)*52.);
        let bronze = bell((lip-0.132)*88.)+bell((ledge-0.14)*92.);
        let panel = abs(fract(1.52*along+0.5)-0.5);
        let join = smoothstep(0.005,0.029,panel);
        let lit = 1.-smoothstep(0.04,0.08,along-width*mask.w);
        let meter = lit*smoothstep(0.06,0.14,panel)*bell((lip-0.24)*24.);
        // A cooler chase on the underside follows the moving projection.
        let chase = bell(zone*1.7)*bell((ledge-0.21)*21.);
        col += source*((0.046+2.83*projection)*edge+0.076*projection+0.46*meter);
        col += (blue+mask.rgb)*chase*0.88;
        col += (0.26+fres)*amber*(bronze*0.58+0.07)*patina+blue*0.056;
        col += material*(0.22+0.19*fres)*blue;
        col *= occlusion*(0.77+0.23*join);
    }
    return vec4f(0.65*col*(1.-0.39*fog)+fogCol*fog*fog,1.);
}
