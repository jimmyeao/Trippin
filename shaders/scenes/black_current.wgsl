// @title Black Current
// @bloom 0.19
// Oil lenses suspended above ink. A tide of metallic pigment rolls up into two counter-rotating eddies.

// xy is the vector from a drop centre, z its radius. Each drop casts a
// shadow independently of which contact line is closest at this pixel.
const BC_KEY = vec2f(-0.5932,-0.8051);
fn bc_peak(x:f32) -> f32 { return exp(-x*x); }
fn bc_shadow(b:vec3f) -> f32 {
    let q = b.xy/max(0.002,b.z)+0.15*BC_KEY;
    return 1.-0.85*bc_peak((length(q)-0.9)*3.2)*smoothstep(0.,0.034,b.z);
}
fn bc_closer(a:vec4f,b:vec3f) -> vec4f {
    return vec4f(select(a.xyz,b,length(a.xy)-a.z > length(b.xy)-b.z),a.w*bc_shadow(b));
}
fn bc_lenses(p:vec2f,t:f32,k:f32) -> vec4f {
    let l = p-vec2f(0.49+0.21*sin(t),-0.12+0.19*cos(t));
    let b = rot(-0.8*sin(t))*l;
    let e = 1.+0.19*k;
    let oval = rot(0.8*sin(t))*(b*vec2f(1./e,e));
    let big = vec3f(oval,0.41+0.022*cos(3.*t));
    var d = vec4f(big,bc_shadow(big));
    d = bc_closer(d,vec3f(l-rot(0.41*sin(t))*vec2f(-0.49,0.51),0.118+0.018*k));
    d = bc_closer(d,vec3f(l-rot(0.58*cos(t))*vec2f(0.53,0.34),0.073));
    let s = p-vec2f(-0.76+0.16*cos(t),0.25+0.17*sin(2.*t));
    d = bc_closer(d,vec3f(s,0.218+0.054*k));
    d = bc_closer(d,vec3f(s+rot(0.6*cos(t))*vec2f(0.33,0.20),0.082));
    d = bc_closer(d,vec3f(p-vec2f(-1.27+0.13*sin(2.*t),-0.46+0.23*cos(t)),0.125));
    d = bc_closer(d,vec3f(p-vec2f(1.42+0.12*sin(t),0.38-0.15*cos(t)),0.171));
    // Tiny satellite beads travel with the surface. Shrink to zero near
    // another meniscus, leaving enough room to avoid a hard intersection.
    let cell = (p+vec2f(0.13*cos(t),-0.18*sin(t)))*5.2;
    let h = hash22(floor(cell));
    let xy = (fract(cell)-0.5+0.40*(h-0.5))/5.2;
    let rr = 0.005+0.035*pow(hash21(cell+73.),5.);
    let gap = length(d.xy)-d.z;
    let radius = rr*smoothstep(0.028,0.15,gap);
    return bc_closer(d,vec3f(xy,radius));
}

fn bc_eddy(p:vec2f,c:vec2f,s:f32) -> vec2f {
    let v = p-c;
    return c+rot(s*exp(-2.35*dot(v,v)))*v;
}

fn bc_ink(p:vec2f,t:f32,k:f32) -> vec3f {
    let phase = TAU*u.clock4.z/64.;
    let c = vec2f(0.68*cos(t),0.28*sin(2.*t));
    var q = p+vec2f(0.12*sin(t),0.14*cos(t));
    q.y += 0.16*sin(2.2*q.x+phase)+0.12*k*sin(3.*q.x-t);
    q = bc_eddy(q,vec2f(-0.61,0.12)+c*0.22,3.78+0.94*sin(t)+1.09*k);
    q = bc_eddy(q,vec2f(0.65,-0.18)-c*0.31,-3.1+1.3*cos(t)-0.78*k);
    let flow = u.clock4.y/128.;
    let a = tnoise(vec3f(q*0.28,flow));
    let b = tnoise(vec3f(0.58*q+0.044*a.gb,flow+0.42));
    let n = tnoise(vec3f(q*1.36+0.076*b.gb,0.2+flow));
    let dust = tnoise(vec3f(p*14.8+0.33*b.bg,flow));
    let field = q.y+0.32*q.x+0.18*sin(q.x*3.6+t)
              + 0.32*(a.b-0.5)+0.092*(b.b-0.5)+0.018*(n.g-0.5);
    let width = min(0.1,fwidth(field));
    let vein = field+0.044*sin(14.*field+2.*q.x+phase);
    let flowline = 0.5+0.5*cos(42.*vein+6.*b.b+3.6*sin(21.*field+2.*a.g))*exp(-19.*width);
    let silk = 0.5+0.5*cos(134.*field+5.*a.b+1.7*n.b);
    let comb = mix(0.5,silk,exp(-82.*width));
    let band = bc_peak(field*1.94);
    let pigment = palette(0.48+0.34*sin(4.36*field+2.*q.x+phase)+0.10*flowline);
    let oil = vec3f(0.0024,0.005,0.019)*(0.77+0.49*a.g);
    let density = band*(0.10+0.69*flowline+0.17*comb)*smoothstep(-0.44,0.49,sin(11.*field+q.x)+0.53);
    let powder = vec3f(1.,0.56,0.17);
    let metal = abs(vein-0.24+0.063*sin(q.x*4.+phase));
    let dusting = bc_peak(metal*13.)+0.31*bc_peak((field+0.35)*28.);
    let glitter = smoothstep(0.52,0.90,dust.g)*dusting*exp(-14.*width);
    let foil = bc_peak(metal/(0.012+width))*0.012/(0.012+width)+0.15*dusting*comb;
    return oil + pigment*pigment*density+powder*(foil*(0.37+1.85*n.g)+2.8*glitter);
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.x/64.;
    let k = rx_kick()+0.23*rx_bass();
    let p = centred(in.uv);
    let lens = bc_lenses(p,t,k);
    let d = length(lens.xy)-lens.z;
    let px = 2./u.res_y;
    let r = max(lens.z,px);
    let edge = max(px,r*0.008);
    let uv = lens.xy/r;
    let mask = (1.-smoothstep(-edge,edge,d))*smoothstep(0.,px,lens.z);
    // Snell-like magnification at the crown and a reverse roll at grazing angles.
    let z = sqrt(max(0.,1.-dot(uv,uv)));
    let offset = lens.xy*(0.42+0.34*z)*mask;
    let ink = bc_ink(p-offset,t,k);
    // A finite softbox subtends a different angle at each bead.
    let key = normalize(BC_KEY-0.21*(p-lens.xy)+vec2f(0.11*cos(t),0.));
    let side = dot(uv,key);
    let rim = bc_peak((z-0.38)*8.);
    let reflected = reflect(vec3f(0.,0.,-1.),vec3f(uv,z));
    // A long strip and a thin edge light. Use the longitudinal component
    // too so the reflected panel curves around each lens.
    let card = rot(0.63+0.17*p.x)*(reflected.xy-0.85*key);
    let height = card.y+0.58*(reflected.z-0.52);
    let box = (1.-smoothstep(0.30,0.48,abs(card.x)))*(bc_peak(height*13.)+0.69*bc_peak((height+0.14)*45.));
    let spec = ggx(max(0.,dot(vec3f(uv,z),vec3f(key*0.56,0.82849))),max(0.,side*0.94+z*0.34),0.24);
    let highlight = 0.063*spec+1.34*box*smoothstep(0.62,0.78,z)*smoothstep(1.5,7.,r/px);
    let F = fresnel(0.04,z);
    // Internal return from the opposite contact line shows as a thin,
    // inverted image of the mineral seam inside the drop.
    let back = bc_ink(p-lens.xy*1.48,t,k);
    let inside = (1.-F)*ink*(0.24+0.96*z*z)
        + back*bc_peak((z-0.49)*7.)*(0.27+0.14*clamp(side,-1.,1.))
        + vec3f(0.31,0.54,1.)*(F*(0.08+0.42*max(0.,side))+0.043*rim)
        + vec3f(1.,0.94,0.82)*highlight
        + vec3f(1.,0.52,0.16)*rim*pow(clamp(-side,0.,1.),6.)
        + vec3f(0.56,0.73,1.)*bc_peak((z-0.17)*27.)*pow(clamp(uv.x,0.,1.),6.);
    var col = mix(ink*lens.w,inside,mask);
    // Keep the focal arc inside this lens. Outside, a tiny neighbour can
    // become the closest contact and abruptly cut the arc short.
    let caustic = bc_peak((d/r+0.045)*38.)*bc_peak((side+0.95)*8.);
    col += vec3f(0.51,0.24,0.061)*caustic*mask*smoothstep(0.04,0.21,r);
    col *= 1.-0.62*smoothstep(0.58,2.05,length(p));
    return vec4f(col,1.);
}
