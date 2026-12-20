// The backing skin and the plated surface use the same moving spine.
struct Frame { vp:mat4x4f, cam:vec4f, g:array<vec4f,128> }
struct Draw { m:array<vec4f,3>, nm:array<vec4f,3>, p:vec4f, e:vec4f }
@group(0) @binding(0) var<uniform> f:Frame;
@group(0) @binding(1) var<uniform> d:Draw;

struct V {
    @builtin(position) pos:vec4f,
    @location(0) world:vec3f,
    @location(1) normal:vec3f,
    @location(2) tangent:vec3f,
    @location(3) tile:vec4f,
    @location(4) pigment:vec3f,
}
const TAU = 6.2831853;
fn bell(x:f32) -> f32 { return exp(-x*x); }
fn orient(p:vec3f) -> vec3f {
    return select(p,vec3f(-p.y,p.x,p.z),f.g[1].x>1.);
}

fn band(x:f32) -> vec4f {
    let q = clamp(3.*x,0.,3.);
    let a = mix(f.g[2],f.g[3],min(1.,q));
    let b = mix(f.g[4],f.g[5],max(0.,q-2.));
    return mix(a,b,clamp(q-1.,0.,1.));
}

@vertex fn vs_main(@builtin(vertex_index) vi:u32,@builtin(instance_index) id:u32) -> V {
    let side = f32(vi&1u);
    if d.p.x==0. {
        let p = vec2f(2.*side-1.,1.-2.*f32(vi>>1u));
        return V(vec4f(p,0.99999,1.),vec3f(p,0.),vec3f(0.),vec3f(0.),vec4f(0.),vec3f(0.));
    }
    let rows = d.p.y;
    let count = d.p.z;
    let pitch = 0.335;
    let t = f.g[0].x;
    let k = f.g[0].z;
    let bass = f.g[0].w;
    let m = f.g[0].y;
    let s = f32(vi>>1u);
    var x = (0.5*s-0.5*rows)*pitch;
    var az = TAU*(f32(id)+side)/count;
    var lift = -0.028;
    var uv = vec4f(0.);
    if d.p.x==2. {
        let scale = id/u32(d.p.w);
        let j = scale/u32(count);
        let col = scale%u32(count);
        // Diamond packing. Every second row sits in the previous row's gaps.
        let center = f32(col)+0.5*f32(j&1u);
        let u = s/f.g[1].w;
        let v = (f32(id%u32(d.p.w))+side)*2./d.p.w-1.;
        let width = sqrt(max(0.,1.-pow(abs(u*2.-1.),2.4)))*(0.54+0.11*u);
        let seed = fract(sin(f32(scale)*3.771)*247.13);
        x = (f32(j)-0.5*rows+(u-0.5)*2.16)*pitch;
        az = TAU*(center+v*width)/count;
        let sweep = 0.5+0.5*cos(1.44*x-2.*m+0.72*sin(az));
        let power = band(0.5+0.5*sin(az+0.39*x)).w;
        let flex = (0.038+0.125*k+0.08*power+0.022*f.g[1].y)*sweep*sweep;
        lift = (0.10+flex)*u*u+0.044*(1.-v*v)*width+0.009*seed;
        uv = vec4f(u,v,seed,flex);
    }
    // Axial travelling wave. Section planes remain parallel so the
    // inside of a tight bend never folds through itself.
    let a = 0.61*x-m+0.29*sin(t);
    let b = 0.38*x+t;
    let height = 1.17+0.36*k+0.14*bass;
    let y = height*sin(a)+0.23*cos(b);
    let z = 1.36*cos(0.48*x+t)+0.32*sin(a);
    let dy = height*0.61*cos(a)-0.23*0.38*sin(b);
    let dz = -1.36*0.48*sin(0.48*x+t)+0.32*0.61*cos(a);
    let roll = 0.56*sin(b)+0.28*sin(t)+0.16*k*cos(a);
    let theta = az + roll;
    let radius = 1.02+0.14*bass+0.26*k*(0.72+0.28*sin(a))+0.064*cos(2.*a);
    let radial = vec2f(sin(theta),-cos(theta));
    let p = orient(vec3f(x,vec2f(y,z)+radial*(radius+lift)));
    let n = orient(normalize(vec3f(-dot(vec2f(dy,dz),radial),radial)));
    let along = orient(normalize(vec3f(1.,dy,dz)));
    let pattern = 0.5+0.5*cos(0.99*x+0.86*sin(az*3.)+0.56*cos(az));
    // Exactly 19 pigment cycles per 4096-beat clock wrap.
    let shell = band(0.5+0.47*cos(0.55*x+az+(19./64.)*t));
    let green = mix(vec3f(0.012,0.072,0.21),vec3f(0.008,0.67,0.37),0.5+0.5*cos(az*2.-0.91*x));
    let dye = mix(green,shell.rgb,smoothstep(0.62,0.91,pattern));
    return V(f.vp*vec4f(p,1.),p,n,along,uv,dye);
}

fn highlight(n:vec3f,eye:vec3f,l:vec3f,r:f32) -> f32 {
    let nh = max(0.,dot(n,normalize(l+eye)));
    let r2 = r*r;
    let den = 1.-nh*nh*(1.-r2);
    return r2*r2/(den*den)*smoothstep(0.,0.2,dot(n,l));
}

@fragment fn fs_main(i:V) -> @location(0) vec4f {
    let t = f.g[0].x;
    if d.p.x==0. {
        let q = i.world.xy;
        let pool = bell(length(q-vec2f(0.4*sin(t),0.37))*1.37);
        return vec4f(vec3f(0.002,0.004,0.012)+pool*vec3f(0.012,0.064,0.075),1.);
    }
    let eye = normalize(f.cam.xyz-i.world);
    let radial = normalize(i.normal);
    let x = i.tile.x;
    let y = i.tile.y;
    let seed = i.tile.z;
    let tangent = normalize(i.tangent);
    let binorm = normalize(cross(tangent,radial));
    let facing = max(0.,dot(radial,eye));
    let key = normalize(vec3f(-0.62+0.44*sin(t),0.94,-0.81));
    if d.p.x==1. {
        return vec4f(i.pigment*0.022*(0.31+max(0.,dot(key,radial))),1.);
    }
    // Convex keratin with an enamel lip and fine parallel growth marks.
    let edge = min((1.-abs(y))*0.24,1.-x);
    // Filter the rolled gold lip as it turns edge-on. Preserve its energy
    // across a pixel instead of sparkling at each passing scale.
    let footprint = clamp(fwidth(edge),0.016,0.42);
    let roll = bell((edge-0.037)/(0.018+0.23*footprint));
    let rim = (1.-smoothstep(0.032-0.5*footprint,0.032+0.5*footprint,edge))
        * min(1.,0.084/footprint);
    let tip = smoothstep(0.79,1.,x);
    let arch = x+0.13*y*y;
    let lines = sin(164.*arch+2.*sin(y*9.+seed)+4.*seed)*(1.-smoothstep(0.008,0.024,fwidth(arch)));
    let stria = sin(y*55.+5.*sin(arch*7.)+12.*seed)*(1.-smoothstep(0.023,0.068,fwidth(y)));
    let rough = 0.5+0.24*lines+0.26*stria;
    let keel = bell(9.*y)*sin(3.14159*x);
    let tilt = 0.31*y+0.15*roll*y+0.78*y*keel;
    let axial = 0.41*(x-0.58)-1.45*i.tile.w*x+0.28*tip+0.035*(rough-0.5);
    let n = normalize(radial+binorm*tilt+tangent*axial);
    let nv = clamp(dot(n,eye),0.,1.);
    let sheen = pow(1.-nv,4.);
    let diffuse = max(dot(n,key),0.);
    let ink = mix(i.pigment,vec3f(0.025,0.19,0.69),0.48*bell((nv-0.38)*4.));
    let gold = vec3f(1.,0.48,0.102);
    let lacquer = mix(ink,gold,0.83*rim);
    let occ = smoothstep(0.31,0.77,x)*0.76+0.24;
    let depth = 0.57+0.43*smoothstep(-1.75,0.9,-i.world.z);
    let flank = normalize(vec3f(0.86,-0.56,-0.17));
    let breath = 0.5+0.5*cos(1.45*i.world.x+f.g[1].z);
    var col = lacquer*(0.079+0.57*diffuse+0.13*keel)*(0.71+0.37*seed+0.19*rough);
    let soft = highlight(n,eye,key,0.25);
    let gloss = highlight(n,eye,key,0.078);
    let kicker = highlight(n,eye,flank,0.18);
    let card = reflect(-eye,n);
    let stripe = bell((card.x-0.28*card.y+0.44*cos(t))*13.)*smoothstep(0.18,0.88,card.y);
    col += (0.52*soft+2.31*gloss+1.14*stripe)*mix(0.29+lacquer,2.36*gold,rim);
    col += (0.56*sheen+0.93*kicker)*vec3f(0.12,0.58,1.)*(0.42+breath);
    col += gold*rim*(0.066+0.83*roll+0.24*diffuse+1.6*bell((card.x+0.36)*10.));
    let silhouette = smoothstep(0.,0.27,facing);
    return vec4f(col*depth*occ*(0.22+0.78*silhouette),1.);
}
