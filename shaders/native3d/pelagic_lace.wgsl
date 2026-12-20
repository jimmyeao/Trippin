// A calcite shell backlit by an independently moving membrane.
struct Frame { vp: mat4x4f, cam: vec4f, g: array<vec4f,128> }
struct Draw { m: array<vec4f,3>, nm: array<vec4f,3>, p: vec4f, e: vec4f }
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<uniform> d: Draw;
struct V {
    @builtin(position) pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) n: vec3f,
    @location(2) local: vec3f,
    @location(3) uv: vec2f,
}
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
fn turn(p:vec3f) -> vec3f {
    return vec3f(dot(d.m[0].xyz,p),dot(d.m[1].xyz,p),dot(d.m[2].xyz,p));
}
@vertex fn vs_main(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) uv:vec2f) -> V {
    if d.p.x==0. {
        return V(vec4f(p.xy,0.999999,1.),p,n,p,uv);
    }
    let beat = f.g[0].z;
    let m = f.g[0].y;
    let b = f.g[1].y;
    let a = normalize(p);
    let band = grade(0.5+0.5*a.y);
    let wave = sin(a.y*5.-m+a.x*2.);
    let size = 0.902+beat*0.107+f.g[0].w*0.034+0.042*wave;
    var q = p*size;
    if d.p.x==2. {
        let flex = vec3f(sin(m+uv.y),cos(b+uv.y),sin(b+uv.y*5.));
        q += uv.x*uv.x*(a*(0.14*band.w+0.071*beat-0.108)+0.057*flex);
        // Close each stem with a rounded bead instead of a cut tube.
        q -= n*0.016*size*smoothstep(0.92,1.,uv.x);
    }
    if d.p.x==3. {
        q = p*(0.49+0.215*beat+0.07*wave+0.068*band.w);
    }
    let wp = turn(q)+vec3f(0.091*sin(b),0.041*sin(m),0.);
    return V(f.vp*vec4f(wp,1.),wp,turn(n),p,uv);
}
fn dust(p:vec2f,dof:f32) -> f32 {
    let cell = floor(p);
    let h = vec2f(hash(cell),hash(cell+31.));
    let r = length(fract(p)-0.19-0.62*h)/dof;
    return smoothstep(0.58,0.97,h.x)*(exp(-r*r)+0.35*exp(-55.*(r-1.)*(r-1.)));
}
@fragment fn fs_main(i:V) -> @location(0) vec4f {
    let m = f.g[0].y;
    let t = f.g[0].x;
    let p = i.local;
    if d.p.x==0. {
        let q = p.xy*vec2f(f.g[1].x,1.);
        let drift = vec2f(sin(t),cos(t));
        let water = noise(q*2.+0.32*drift);
        let shafts = pow(max(0.,noise(vec2f(5.*q.x-1.81*q.y+water*0.78,1.+drift.x))),4.);
        let pool = exp(-1.57*dot(q+vec2f(0.4,-0.26),q+vec2f(0.4,-0.26)));
        let light = (0.52+water+0.79*shafts)*pool+0.35*shafts*smoothstep(-0.7,1.,q.y);
        let snow = dust(q*8.+drift,0.051)*0.12+dust(q*3.2+1.2*drift,0.14)*0.084;
        return vec4f(vec3f(0.001,0.003,0.009)+vec3f(0.004,0.085,0.119)*light+vec3f(0.25,0.86,1.)*snow,1.);
    }
    let n = normalize(i.n);
    let v = normalize(f.cam.xyz-i.wp);
    let l = normalize(vec3f(-0.62,0.75,-0.32));
    let h = normalize(l+v);
    let al = dot(n,l);
    let view = clamp(dot(n,v),0.,1.);
    let fres = pow(1.-view,4.);
    let s = 0.5+0.46*sin(3.*p.y+m+1.7*p.x);
    let fire = grade(s).rgb;
    let st = p.xy+p.z*vec2f(0.62,-0.38);
    let pigment = noise(st*13.);
    let footprint = length(fwidth(st));
    let fleck = mix(noise(st*115.),0.5,smoothstep(0.006,0.019,footprint));
    let pearl = mix(vec3f(0.015,0.13,0.25),vec3f(0.87,0.96,0.72),pigment*pigment);
    if d.p.x==3. {
        // Intersect two fields at different angles so the pattern never
        // stretches into parallel lines when the core turns edge on.
        let drift = vec2f(sin(t),cos(m));
        let crossFlow = p.zy-p.x*vec2f(0.37,0.68);
        let f1 = 0.58*noise(st*4.+drift)+0.42*noise(crossFlow*5.-drift);
        let f2 = noise(st*12.+1.9*f1+0.65*noise(crossFlow*9.+drift));
        let veins = pow(1.-abs(2.*f2-1.),5.);
        let heat = 0.12+1.45*f1*f1+1.14*veins+0.12*fleck+0.32*fres;
        return vec4f((fire+vec3f(0.32,0.046,0.006))*heat,1.);
    }
    let rough = 0.12+0.19*fleck;
    let nh = max(dot(n,h),0.);
    let den = 1.-nh*nh*(1.-rough*rough);
    let spec = rough*rough/(den*den)*max(al,0.)*0.073;
    let rib = i.uv.x;
    let inside = smoothstep(0.23,0.65,rib);
    let rim = pow(max(dot(n,normalize(vec3f(0.83,0.1,0.6))),0.),3.);
    let env = vec3f(0.026,0.091,0.17)+vec3f(0.21,0.84,1.24)*rim;
    var col = (pearl*(env+max(0.,al)*0.85)+spec)*(1.-0.86*inside);
    let growth = 137.*rib+8.*pigment;
    let stria = 0.88+0.12*sin(growth)*exp(-0.14*pow(fwidth(growth),2.));
    col *= stria*(0.57+0.55*fleck);
    col += (0.08+env)*fres*0.59;
    if d.p.x==1. {
        let transmission = smoothstep(0.39,0.88,rib)*(0.62+0.32*pigment);
        col += fire*(0.019+transmission*(1.-smoothstep(0.74,1.,rib)*0.88));
        col += vec3f(0.63,0.88,1.)*exp(-980.*(rib-0.22)*(rib-0.22))*0.3;
    } else {
        col += (fire+0.08)*smoothstep(0.46,1.,rib)*(0.58+0.84*max(0.,al)+0.68*fres);
    }
    // Mute the far wall and spines seen through the near openings.
    // Use the shell radius direction, not the normals of the pore lips.
    let near = smoothstep(-0.48,0.03,dot(turn(normalize(p)),v));
    return vec4f(mix(col*vec3f(0.08,0.22,0.28)+0.024*fire,col,near),1.);
}
