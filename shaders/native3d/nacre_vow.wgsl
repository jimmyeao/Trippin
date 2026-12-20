// Gilded fracture faces around a thrown porcelain shell.
struct Frame { vp:mat4x4f, cam:vec4f, g:array<vec4f,128> }
struct Draw { m:array<vec4f,3>, nm:array<vec4f,3>, p:vec4f, e:vec4f }
@group(0) @binding(0) var<uniform> f:Frame;
@group(0) @binding(1) var<uniform> d:Draw;
struct V {
    @builtin(position) pos:vec4f,
    @location(0) uv:vec4f,
    @location(1) p:vec3f,
    @location(2) n:vec3f,
    @location(3) info:vec3f,
}
const TAU = 6.2831853;
const GOLD = vec3f(1.,0.52,0.132);
fn bell(x:f32) -> f32 {return exp(-x*x);}
fn spin(a:f32) -> mat2x2f {
    return mat2x2f(cos(a),sin(a),-sin(a),cos(a));
}
fn tint(x:f32) -> vec4f {
    return mix(mix(f.g[2],f.g[3],min(x*2.,1.)),f.g[4],max(0.,x*2.-1.));
}
fn radius(h:f32) -> f32 {
    return 0.52+1.17*bell((h-0.392)*3.62)+0.17*bell((h-0.03)*18.)
        -0.17*bell((h-0.835)*10.)+0.153*bell((h-1.)*36.);
}
// Shared, periodic shear fields leave matching edges even across the
// longitude seam. Keep the foot and mouth on a horizontal plane.
fn fracture(grid:vec2f) -> vec2f {
    let a = grid.x*TAU/d.p.z;
    let v = grid.y/d.p.w;
    let h = v+sin(0.5*TAU*v)*(0.032*sin(5.*a+13.*v)+0.015*cos(11.*a-11.*v)
        +0.008*sin(23.*a+7.*v)+0.003*cos(43.*a+9.*v));
    return vec2f(a+0.14*sin(14.*h+2.*a)+0.071*cos(29.*h-a)+0.025*sin(83.*h+3.*a),h);
}

@vertex fn vs_main(@builtin(vertex_index) vi:u32,@builtin(instance_index) id:u32) -> V {
    let t = f.g[0].x;
    if d.p.x==0. {
        let q = vec2f(f32(vi&1u),1.-f32(vi>>1u))*2.-1.;
        return V(vec4f(q,0.99999,1.),vec4f(q,0.,0.),vec3f(0.),vec3f(0.),vec3f(0.));
    }
    let steps = u32(d.p.y);
    let count = steps*2u+4u;
    let piece = id/count;
    let row = id%count;
    let cell = vec2f(f32(piece%u32(d.p.z)),f32(piece/u32(d.p.z)));
    let start = fracture(cell+0.5);
    let s = f32(vi>>1u)/d.p.y;
    let side = f32(vi&1u);
    let wall = row>=2u*steps;
    var depth = select(0.,1.,row>=steps);
    var local = vec2f((f32(row%steps)+abs(side+depth-1.))/d.p.y,s);
    if wall {
        let edge = row-2u*steps;
        let end = f32(edge&1u);
        local = select(vec2f(end,s),vec2f(s,end),edge>=2u);
        // Walk left and top from the outer glaze towards the cavity.
        // The other two strips run in reverse so all four face out.
        depth = select(side,1.-side,edge==1u || edge==2u);
    }
    let uv = fracture(cell+local);
    let rad = radius(uv.y)-depth*0.084;
    let tilt = (radius(uv.y+0.001)-radius(uv.y-0.001))/0.0086;
    let a = uv.x+t;
    let phi = start.x+t;
    let axis = vec3f(sin(phi),0.,-cos(phi));
    let tangent = vec3f(cos(phi),0.,sin(phi));
    let up = vec3f(0.,1.,0.);
    let seed = fract(sin(f32(piece)*53.21+2.)*1738.61);
    let centre = radius(start.y)*axis+4.3*(start.y-0.5)*up;
    let p = vec3f(rad*sin(a),4.3*(uv.y-0.5),-rad*cos(a));
    let normal = normalize(vec3f(sin(a),-tilt,-cos(a)));
    let wave = 0.5+0.5*sin(start.x*2.+start.y*7.-f.g[0].y);
    let bin = tint(wave).w;
    let span = (0.004+0.47*f.g[0].z+0.048*f.g[0].w+0.056*bin)
        *(0.47+0.67*seed)*(0.72+0.43*wave)*(0.22+0.85*bell(3.7*(start.y-0.43)));
    let twist = spin(span*(seed-0.46)*1.21);
    let offset = p-centre;
    let r = twist*vec2f(dot(offset,tangent),offset.y);
    let nr = twist*vec2f(dot(normal,tangent),normal.y);
    let push = axis+0.51*(start.y-0.5)*up+0.29*(wave-0.5)*tangent;
    let pos = centre+push*span+dot(offset,axis)*axis+r.x*tangent+r.y*up;
    let n = dot(normal,axis)*axis+nr.x*tangent+nr.y*up;
    return V(f.vp*vec4f(pos,1.),vec4f(uv,local),pos,n,vec3f(depth,select(0.,1.,wall),seed));
}

@fragment fn fs_main(i:V) -> @location(0) vec4f {
    let t = f.g[0].x;
    if d.p.x==0. {
        let q = i.uv.xy*vec2f(f.g[1].z/f.g[1].w,1.);
        let light = bell(1.18*length(q-vec2f(0.45*sin(t),0.16)));
        let pool = bell(1.67*length(q*vec2f(1.,0.61)));
        return vec4f(vec3f(0.002,0.003,0.011)+vec3f(0.006,0.057,0.107)*light
            +0.064*f.g[3].rgb*pool,1.);
    }
    let a = i.uv.x;
    let h = i.uv.y;
    let edge = min(i.uv.zw,1.-i.uv.zw);
    let margin = min(edge.x,edge.y);
    let v = normalize(f.cam.xyz-i.p);
    // Reconstruct a tangent across each cut. Vary the glaze normal over
    // the last few millimetres so a narrow reflection follows the lip.
    let dx = dpdx(i.p);
    let dy = dpdy(i.p);
    let face = normalize(cross(dy,dx));
    let outward = normalize(i.n);
    let across = dpdx(margin)*cross(dy,outward)+dpdy(margin)*cross(outward,dx);
    let tangent = across*inverseSqrt(max(dot(across,across),1e-20));
    let bevel = 1.-smoothstep(0.,0.034,margin);
    let n = normalize(outward+0.51*bevel*tangent);
    let light = normalize(vec3f(-0.76+0.18*sin(t),0.83,-0.57));
    let nl = max(0.,dot(n,light));
    let fres = pow(1.-clamp(dot(n,v),0.,1.),4.);
    let dye = tint(0.5+0.5*cos(3.*a+7.*h-f.g[0].y)).rgb;
    let refl = reflect(-v,n);
    let key = bell((refl.x+0.53)*8.)*bell((refl.y-0.49)*3.6);
    let strip = bell((refl.x-0.69)*21.)*bell((refl.y-0.17)*1.65);
    let sheen = (key+0.57*strip+0.34*bell(16.*(refl.y-0.86)))*smoothstep(-0.37,0.17,-refl.z);
    // Overlapping scallops under cobalt glaze, with gold wheel lines.
    let uv = vec2f(24.*a/TAU,h*18.);
    let wave = vec2f(fract(uv.x+0.5*floor(uv.y))-0.5,fract(uv.y));
    let shell = min(length(wave*vec2f(2.,0.78)),length(vec2f(1.-2.*abs(wave.x),0.78*(1.+wave.y))));
    let lines = 0.5+0.5*cos(24.*shell)*bell(8.*fwidth(shell));
    let paint = smoothstep(0.15,0.21,h)*(1.-smoothstep(0.62,0.68,h));
    let brush = 0.5+0.5*sin(21.*h+1.4*sin(6.*a+13.*h)+0.37*cos(29.*a-36.*h));
    let blue = mix(vec3f(0.004,0.017,0.065),vec3f(0.008,0.28,0.35),brush*brush);
    let china = mix(vec3f(0.56,0.69,0.78),blue,0.93*paint+0.07*brush);
    let gild = bell(364.*(h-0.144))+bell(311.*(h-0.67))+bell(485.*(h-0.69))
        +bell(172.*(h-0.978))+bell(171.*(h-0.027));
    let aa = max(0.001,0.52*fwidth(margin));
    let seam = 1.-smoothstep(0.013-aa,0.013+aa,margin);
    var col = china*(0.081+0.87*nl)*(0.67+0.33*lines)*(1.-0.48*bevel);
    col += vec3f(0.5,0.89,1.)*(0.18*fres+0.82*sheen)+0.13*dye*max(0.,n.x);
    let gold = GOLD*(0.12+0.74*nl+1.37*sheen+0.38*lines+0.4*fres);
    col = mix(col,gold,clamp(gild+seam,0.,1.));
    let glow = dye*(0.22+1.24*bell(4.*(h-0.42)))+0.14*GOLD;
    let cavity = 0.07+0.74*bell(0.85*length(i.p.xy));
    col = mix(col,glow*cavity*(0.72+0.28*lines),i.info.x);
    if i.info.y>0.5 {
        // The exposed gold sidewalls pick up the key on their outer
        // lip and palette light from the cavity along the inner edge.
        let wall = face*sign(dot(v,face));
        let depth = i.info.x;
        let diffuse = max(0.,dot(light,wall));
        let glint = pow(max(0.,dot(normalize(v+light),wall)),18.);
        let lip = bell(10.*(depth-0.15));
        let metal = GOLD*(0.12+0.87*diffuse+0.32*i.info.z)*(0.72+0.28*lines);
        let occlusion = 1.-0.62*smoothstep(0.08,0.86,depth);
        col = mix(metal*occlusion,glow*0.43,depth*depth)
            +GOLD*(0.37+0.65*diffuse)*lip+0.82*glint*occlusion;
    }
    return vec4f(col,1.);
}
