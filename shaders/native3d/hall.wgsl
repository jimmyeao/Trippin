// Neutral stage hardware, palette-driven lamps and their reflections.
// g[0] contains the three energy angles and a flag for the cyclorama.
// g[1..2] are the cyclorama colours. Each lamp carries its own linear RGB.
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
    @location(3) @interpolate(flat) lamp:vec3f,
}
@vertex fn vs_main(@location(0) p:vec3f,@location(1) n:vec3f,d:Instance)->V {
    let a=vec4f(p,1.);
    let wp=vec3f(dot(d.x,a),dot(d.y,a),dot(d.z,a));
    let wn=vec3f(dot(d.nx.xyz,n),dot(d.ny.xyz,n),dot(d.nz.xyz,n));
    return V(f.vp*vec4f(wp,1.),wp,wn,d.p.x,d.e.rgb);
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
    let accent=f.g[2].rgb;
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
        col=i.lamp*i.mat;
    } else if i.mat == -3. {
        let sky=p.xy*vec2f(.095,.19)+drift;
        let bank=cloud(sky+cloud(sky*.55-drift));
        let colour=mix(key,accent,smoothstep(0.,12.,p.y));
        col=colour*(1.68-1.25*bank+.38*cos(p.y*.33));
    } else if i.mat == -1. {
        // Stained panelled concrete and seams, in world space.
        let q=select(p.xy,p.zy,abs(n.x)>.5);
        let seam=abs(fract(q.x*.24)-.5);
        let patina=cloud(q*vec2f(.64,.21))+.28*noise(q*24.);
        let fill=.009+.059*pool*patina;
        col=vec3f(.64*fill*(.54+.46*smoothstep(0.,.006,seam)));
    } else {
        let r=reflect(-v,n);
        let rim=pow(1.-clamp(dot(n,v),0.,1.),3.);
        let sky=clamp(.5+.5*n.y,0.,1.);
        // Intersect the reflected ray with the luminous face at z=8.94.
        // A side column facing away from it must stay grey.
        let hit=p.xy+r.xy*((8.94-p.z)/max(.001,r.z));
        let bounds=abs(hit-vec2f(0.,6.2));
        let panel=back*step(p.z,8.94)*smoothstep(.0,.12,r.z)*
            (1.-smoothstep(10.3,11.,bounds.x))*(1.-smoothstep(5.4,5.95,bounds.y));
        let strip=bell((r.y-.56)*26.)*bell(r.x*1.45);
        let edge=bell((abs(r.x)-.81)*33.)*bell(r.y*1.6);
        // Only the reflected luminous panel and strip highlights carry colour.
        let steel=vec3f(.64*(.005+.019*sky+.14*rim));
        let mirror=mix(key,accent,smoothstep(0.,12.,hit.y));
        let specular=accent*.25*strip+key*.32*edge+mirror*.22*panel;
        if i.mat == -4. {
            let grain=cloud((p.xy+p.z*.6)*9.);
            let cleave=pow(max(0.,dot(n,normalize(vec3f(.6,.8,.36)))),3.);
            col=vec3f(.64*(.006+(.025+.35*cleave+.42*rim)*grain));
        } else {
            col=(steel+specular)*select(1.,.23,i.mat == -5.);
        }
    }
    // In-scattered light from the ceiling, broken up by drifting haze.
    let fog=1.-exp(-.026*max(d-10.,0.));
    let smoke=cloud((p.xy+p.z*.18)*.16+drift*.6);
    let haze=(.027+.145*pool)*(.4+smoke)*fog;
    col=col*(1.-.48*fog)+vec3f(.64*haze);
    if f.cam.y<0. {
        // Cap mirror brightness without clipping channels independently.
        col*=1.7/max(1.7,max(col.r,max(col.g,col.b)));
    }
    return vec4f(col,1.);
}
