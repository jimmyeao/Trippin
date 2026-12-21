// Blackened stage hardware lit by a cold cyclorama and long softboxes.
// g[0] contains the three energy angles and a flag for the cyclorama.
// g[1] contains the key colour and the extended hall flag.
struct Frame { vp:mat4x4f, cam:vec4f, g:array<vec4f,128> }
@group(0) @binding(0) var<uniform> f:Frame;
struct Instance {
    @location(3) x:vec4f, @location(4) y:vec4f, @location(5) z:vec4f,
    @location(6) nx:vec4f, @location(7) ny:vec4f, @location(8) nz:vec4f,
    @location(9) p:vec4f, @location(10) e:vec4f,
}
struct V {
    @builtin(position) pos:vec4f,
    @location(0) wp:vec3f,
    @location(1) n:vec3f,
    @location(2) @interpolate(flat) mat:f32,
}
@vertex fn vs_main(@location(0) p:vec3f,@location(1) n:vec3f,d:Instance)->V {
    let a=vec4f(p,1.);
    let wp=vec3f(dot(d.x,a),dot(d.y,a),dot(d.z,a));
    let wn=vec3f(dot(d.nx.xyz,n),dot(d.ny.xyz,n),dot(d.nz.xyz,n));
    return V(f.vp*vec4f(wp,1.),wp,wn,d.p.x);
}

fn hash(p:vec2f)->f32 {
    var h=fract(p.xyx*vec3f(.1031,.11369,.13787));
    h+=dot(h,h.yzx+19.19);
    return fract((h.x+h.y)*h.z);
}
fn noise(p:vec2f)->f32 {
    let b=floor(p);
    let u=smoothstep(vec2f(0.),vec2f(1.),fract(p));
    return mix(mix(hash(b),hash(b+vec2f(1.,0.)),u.x),
               mix(hash(b+vec2f(0.,1.)),hash(b+1.),u.x),u.y);
}
fn cloud(p:vec2f)->f32 {
    let q=mat2x2f(.8,.6,-.6,.8)*p;
    return .52*noise(p)+.26*noise(q*2.18)+.145*noise(p*4.61)+.075*noise(q*9.36);
}
fn bell(x:f32)->f32 { return exp(-x*x); }

@fragment fn fs_main(i:V)->@location(0) vec4f {
    let key=f.g[1].rgb;
    let t=f.g[0].x;
    let back=f.g[0].w;
    let p=i.wp;
    let v=normalize(f.cam.xyz-p);
    let n=normalize(i.n);
    let d=distance(f.cam.xyz,p);
    let drift=vec2f(sin(t),cos(t));
    let pool=bell(p.x*.077)*bell((p.y-4.5)*.15);
    var col=vec3f(0.);
    if i.mat>0. {
        col=mix(key,vec3f(1.),.48)*i.mat;
    } else if i.mat == -3. {
        let sky=p.xy*vec2f(.095,.19)+drift;
        let bank=cloud(sky+cloud(sky*.55-drift));
        col=mix(key,vec3f(1.),.37)*(1.38-1.05*bank+.34*cos(p.y*.33));
    } else if i.mat == -1. {
        // Stained panelled concrete and seams, in world space.
        let q=select(p.xy,p.zy,abs(n.x)>.5);
        let seam=abs(fract(q.x*.24)-.5);
        let patina=cloud(q*vec2f(.64,.21))+.28*noise(q*24.);
        let fill=.009+.059*pool*patina;
        col=key*fill*(.54+.46*smoothstep(0.,.006,seam));
    } else {
        let r=reflect(-v,n);
        let rim=pow(1.-clamp(dot(n,v),0.,1.),3.);
        let sky=clamp(.5+.5*n.y,0.,1.);
        let panel=smoothstep(.45,.9,r.z)*bell(r.y*1.7);
        let strip=bell((r.y-.56)*26.)*bell(r.x*1.45);
        let edge=bell((abs(r.x)-.81)*33.)*bell(r.y*1.6);
        let metal=.005+.019*sky+.25*strip+.32*edge+.22*panel*(back+.08)+.14*rim;
        if i.mat == -4. {
            let grain=cloud((p.xy+p.z*.6)*9.);
            let cleave=pow(max(0.,dot(n,normalize(vec3f(.6,.8,.36)))),3.);
            col=key*(.006+(.025+.35*cleave+.42*rim)*grain);
        } else {
            col=key*metal*select(1.,.23,i.mat == -5.);
        }
    }
    // In-scattered light from the ceiling, broken up by drifting haze.
    let fog=1.-exp(-.026*max(d-10.,0.));
    let smoke=cloud((p.xy+p.z*.18)*.16+drift*.6);
    let haze=(.027+.145*pool)*(.4+smoke)*fog;
    col=col*(1.-.48*fog)+key*haze;
    if f.cam.y<0. {
        col=min(col,vec3f(1.28));
    }
    return vec4f(col,1.);
}
