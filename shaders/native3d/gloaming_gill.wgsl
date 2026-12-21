// A macro lens below a fluted cap. Even and odd ridges emerge at
// different radii, like secondary gills filling gaps as a cap grows.
struct Frame { vp:mat4x4f, cam:vec4f, g:array<vec4f,128> }
struct Draw { m:array<vec4f,3>, nm:array<vec4f,3>, p:vec4f, e:vec4f }
@group(0) @binding(0) var<uniform> f:Frame;
@group(0) @binding(1) var<uniform> d:Draw;
struct V {
    @builtin(position) pos:vec4f,
    @location(0) uv:vec4f,
    @location(1) p:vec3f,
    @location(2) n:vec3f,
    @location(3) dye:vec3f,
}
const TAU = 6.2831853;
fn bell(x:f32) -> f32 {return exp(-x*x);}
fn salt(v:f32) -> f32 {return fract(sin(v*47.813)*2117.34);}
fn tint(x:f32) -> vec4f {
    return mix(mix(f.g[2],f.g[3],min(x*2.,1.)),f.g[4],max(0.,x*2.-1.));
}

fn surface(s:f32, lane:f32) -> vec3f {
    let t = f.g[0].x;
    let m = f.g[0].y;
    let kick = f.g[0].z;
    let a = lane*(TAU/d.p.z);
    let stem = max(0.,1.-s/0.32);
    let u = max(0.,(s-0.32)/0.68);
    let reach = u*u*(1.86-0.86*u);
    let ang = a+0.19*sin(2.*a+3.*s+t)*s+0.24*cos(5.*s+t)+0.11*sin(t);
    let ripple = sin(5.*a+m+1.9*reach)+0.47*sin(9.*a-2.*m);
    let wave = 0.5+0.5*sin(3.*a-m+4.*s);
    let amp = tint(wave).w;
    let fluting = 0.5+0.5*cos(lane*TAU);
    let primary = 0.5+0.5*cos(lane*TAU*0.5);
    let height = mix(smoothstep(0.15,0.52,u),smoothstep(0.17,0.45,s),primary);
    let rib = fluting*fluting*height*(1.-smoothstep(0.895,1.,u));
    let pulse = 0.36*kick+0.17*f.g[0].w;
    let span = 2.74+pulse+0.19*sin(3.*a+t)+0.088*ripple;
    // The pleats merge into broader cords down the stalk. Keeping the
    // full relief here aliases across the much smaller circumference.
    let cords = cos(13.*ang+1.7*sin(8.*s+3.*a));
    let r = 0.28+0.19*stem+reach*span+0.017*fluting*smoothstep(0.29,0.51,s)
        +0.011*cords*(1.-smoothstep(0.26,0.48,s))
        +0.093*bell((u-0.966)*25.);
    let base = -0.93-1.01*stem-7.8*stem*stem;
    let y = base+1.28*u+0.22*sin(3.14159*u)+reach*(0.23*sin(2.*a-t)+0.15*ripple)
        +reach*(0.18*amp+kick*(wave-0.54)*0.61)-0.18*bell((u-1.)*39.)
        -rib*(0.065+0.19*reach+0.069*wave+0.084*kick);
    let sway = 0.22*sin(t)+0.32*stem+0.58*sin(4.*stem*stem);
    return vec3f(r*cos(ang)+sway,y,r*sin(ang));
}

@vertex fn vs_main(@builtin(vertex_index) vi:u32,@builtin(instance_index) id:u32) -> V {
    let quad = vec2f(f32(vi&1u),1.-f32(vi>>1u))*2.-1.;
    let t = f.g[0].x;
    if d.p.x==0. {
        return V(vec4f(quad,0.99999,1.),vec4f(quad,0.,0.),vec3f(0.),vec3f(0.),vec3f(0.));
    }
    if d.p.x==2. {
        let j = f32(id)+1.;
        let seed = salt(j);
        let z = 16.*salt(j+21.)-7.;
        let drift = fract(salt(j+7.)+t/TAU*(1.+floor(3.*seed)));
        let p = vec3f(13.*(salt(j+12.)-0.5)+(0.55+0.12*f.g[1].x)*sin(7.*drift+seed*28.+t),
                      mix(5.,-6.,drift),z);
        let defocus = smoothstep(1.,8.,abs(z));
        let size = 0.008+seed*0.013+0.143*defocus*defocus;
        var clip = f.vp*vec4f(p,1.);
        clip = vec4f(clip.xy+quad*size*4.3/vec2f(f.g[1].z,1.),clip.zw);
        let fade = smoothstep(0.,0.15,min(drift,1.-drift));
        return V(clip,vec4f(quad,defocus,fade),p,vec3f(0.),mix(vec3f(0.04,0.62,0.94),f.g[4].rgb,seed*seed));
    }
    let lane = f32(id+1u-(vi&1u))/d.p.w;
    let s = f32(vi>>1u)/d.p.y;
    let p = surface(s,lane);
    let tangent = surface(s+0.003,lane)-surface(s-0.003,lane);
    let across = surface(s,lane+0.058)-surface(s,lane-0.058);
    let n = normalize(cross(tangent,across));
    let a = lane*TAU/d.p.z;
    let dye = tint(0.5+0.5*sin(2.*a+5.*s+f.g[0].y)).rgb;
    return V(f.vp*vec4f(p,1.),vec4f(s,lane,a,0.),p,n,dye);
}

@fragment fn fs_main(i:V) -> @location(0) vec4f {
    let t = f.g[0].x;
    if d.p.x==0. {
        let q = i.uv.xy;
        let light = bell(length(q-vec2f(0.35*cos(t),0.44))*1.28);
        let shafts = 0.5+0.5*sin(14.*q.x-5.*q.y+t+1.5*sin(9.*q.x+t));
        return vec4f(vec3f(0.001,0.006,0.016)+light*vec3f(0.013,0.116,0.17)*(0.55+0.39*shafts),1.);
    }
    if d.p.x==2. {
        let r = length(i.uv.xy);
        let b = i.uv.z;
        let spot = (1.-smoothstep(0.67,1.,r))*(0.36+0.27*bell((r-0.72)*9.)+bell(3.*r));
        return vec4f(i.dye*spot*i.uv.w/(1.+27.*b*b),1.);
    }
    let s = i.uv.x;
    let lane = i.uv.y;
    let a = i.uv.z;
    let u = clamp((s-0.32)/0.68,0.,1.);
    let eye = normalize(f.cam.xyz-i.p);
    let n = normalize(i.n);
    let l = normalize(vec3f(-1.7+sin(t),-0.71,-1.38));
    let detail = 1.-smoothstep(0.14,0.65,fwidth(lane));
    let ridge = 0.5+0.5*cos(TAU*lane)*detail;
    let fibre = 0.5+0.5*cos(3.*TAU*lane+2.*sin(34.*s+5.*a))*detail;
    let variation = 0.53+0.47*cos(19.*a+sin(9.*s+3.*a));
    let lip = smoothstep(0.935,1.,u);
    let crest = mix(ridge*ridge,1.,lip);
    let edge = bell((u-0.963)*56.);
    let transmit = smoothstep(0.23,0.69,s);
    let jade = vec3f(0.012,0.69,0.73);
    let pigments = mix(jade,i.dye,smoothstep(0.36,0.83,s));
    let body = mix(vec3f(0.004,0.015,0.048),pigments,0.068+0.13*transmit);
    let occlusion = 0.2+0.8*crest;
    let nl = max(0.,dot(n,l));
    let fresnel = pow(1.-abs(dot(n,eye)),3.);
    let shine = pow(max(0.,dot(n,normalize(l+eye))),42.);
    let back = 0.54+0.46*sin(3.*a+7.*s-f.g[0].y);
    let core = 0.10+0.68*back+0.26*variation;
    var col = body*(0.32+0.96*nl+0.37*fibre)*occlusion;
    col += pigments*core*transmit*(0.036+1.05*crest)*(0.39+0.83*variation);
    col += vec3f(0.51,0.82,1.)*(0.19*shine+0.09*fresnel)*occlusion*detail;
    col += jade*bell((s-0.31)*7.)*(0.06+0.21*ridge)*variation;
    col += (i.dye+vec3f(0.72,0.31,0.083))*edge*(0.48+0.83*fibre);
    let stalk = normalize(vec3f(cos(a),0.,sin(a)));
    let strands = 0.5+0.5*cos(17.*a+1.5*sin(22.*s+3.*a)+0.66*cos(7.*a+6.*s));
    let warm = i.dye*bell((s-0.32)*9.)*max(0.,stalk.x);
    let stem = jade*(0.035+0.23*max(0.,dot(stalk,l)))*(0.57+0.43*strands)
        +0.31*warm+vec3f(0.09,0.28,0.61)*pow(1.-abs(dot(stalk,eye)),3.);
    col = mix(stem,col,smoothstep(0.18,0.39,s));
    return vec4f(col*(0.22+0.78*smoothstep(-3.,1.,-i.p.z)),1.);
}
