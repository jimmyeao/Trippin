// A macro lens over the movement. Separate machined faces, cut edges,
// enamel and cabochons. All shadows use the same axle coordinates as the train.
const TAU = 6.28318530718;
struct Frame {
    view_proj: mat4x4f,
    cam: vec4f,
    g: array<vec4f,128>,
}
@group(0) @binding(0) var<uniform> f: Frame;
struct Instance {
    @location(3) x: vec4f, @location(4) y: vec4f, @location(5) z: vec4f,
    @location(6) nx: vec4f, @location(7) ny: vec4f, @location(8) nz: vec4f,
    @location(9) p: vec4f, @location(10) e: vec4f,
}
struct V {
    @builtin(position) pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) n: vec3f,
    @location(2) local: vec3f,
    @location(3) @interpolate(flat) info: vec2f,
}
fn turn(p: vec2f, a: f32) -> vec2f {
    return p*cos(a)+vec2f(-p.y,p.x)*sin(a);
}
@vertex
fn vs_main(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f, d: Instance) -> V {
    var v = vec4f(p,1.);
    var normal = n;
    if d.p.x == 4. {
        // Wind the inner turns more than the outer stud.
        let k = clamp((2.98-length(p.xy))/2.56,0.,1.);
        let a = f.g[0].y*k;
        let bend = 1.-0.19*sin(k*3.14159)*f.g[0].w;
        v = vec4f(turn(p.xy,a)*bend,p.z,1.);
        normal = vec3f(turn(n.xy,a),n.z);
    }
    let wp = vec3f(dot(d.x,v),dot(d.y,v),dot(d.z,v));
    let wn = vec3f(dot(d.nx.xyz,normal),dot(d.ny.xyz,normal),dot(d.nz.xyz,normal));
    return V(f.view_proj*vec4f(wp,1.),wp,wn,p,d.p.xy);
}

fn bell(x:f32) -> f32 { return exp(-x*x); }
fn grain(p:vec2f) -> f32 {
    var h = fract(vec3f(p.xyx)*vec3f(0.1031,0.103,0.0973));
    h += dot(h,h.yzx+33.33);
    return fract((h.x+h.y)*h.z);
}
fn ggx(n:vec3f,v:vec3f,l:vec3f,a:f32) -> f32 {
    let nh = max(dot(n,normalize(v+l)),0.);
    let nl = max(dot(n,l),0.);
    let nv = max(dot(n,v),0.);
    let q = nh*nh*(a*a-1.)+1.;
    return a*a*nl/(3.14159*q*q*max(0.05,4.*mix(nl,1.,a*0.5)*mix(nv,1.,a*0.5)));
}
fn studio(ray:vec3f,soft:f32) -> vec3f {
    // Long strip boxes, adjacent black flags and a coloured bounce card.
    let x = ray.x+ray.y*0.37;
    let y = ray.y-ray.x*0.24;
    let key = bell((x+0.37)/(0.105+soft))+0.45*bell((x+0.57)/(0.024+soft));
    let rim = bell((y-0.54)/(0.09+soft))+0.28*bell((y-0.69)/(0.02+soft));
    return vec3f(0.14,0.18,0.28)*(0.7+0.65*ray.y)
         + vec3f(1.45,1.25,1.04)*key+vec3f(0.55,0.85,1.37)*rim
         + f.g[2].rgb*1.45*bell((x-0.64)/0.18)+f.g[3].rgb*0.85*bell((y+0.76)/0.15);
}

@fragment
fn fs_main(i:V) -> @location(0) vec4f {
    let p = i.wp;
    let local = i.local.xy;
    let r = length(local);
    let a = atan2(local.y,local.x+0.000001);
    let v = normalize(f.cam.xyz-p);
    let n = normalize(i.n);
    let ray = reflect(-v,n);
    let edge = pow(1.-clamp(dot(n,v),0.,1.),5.);
    let mode = i.info.x;
    let t = f.g[0].x;
    let rad = length(p.xy);
    let gold = vec3f(0.97,0.48,0.126);
    let steel = vec3f(0.29,0.49,0.78);
    let coat = mix(f.g[1].rgb,f.g[3].rgb,0.5+0.5*sin(2.*a+t));
    var ao = 1.;
    var metal = gold;
    var light = vec3f(0.);
    let fine = grain(floor(local*178.));
    let lathe = sin(r*233.)*exp(-0.22*fwidth(r)*233.);
    let rough = 0.036+0.016*fine+0.011*lathe;
    // Fixed dark plate with overlapping engine-turned circles. A wheel
    // blocks its key, but a little coloured fill reaches the tooth roots.
    if mode == 0. {
        let st = p.xy*1.85;
        // Staggered perlage. Blend the cut circles before the cell edge.
        let d = length(fract(st+vec2f(0.5*floor(st.y),0.))-0.5);
        var shade = 1.;
        for(var j=36u;j<=38u;j++){
            let wheel = f.g[j];
            let q = p.xy-wheel.xy-vec2f(0.23,-0.25);
            let b = length(q);
            let spoke = select(3.,4.,j==36u);
            let theta = atan2(q.y,q.x+0.00001)-wheel.w;
            let occlusion = max(bell((b-wheel.z+0.22)*2.8),bell(sin(theta*spoke)*b*0.99));
            shade *= 1.-0.86*max(occlusion,1.-smoothstep(0.45,1.2,b))*(1.-smoothstep(wheel.z,wheel.z+0.43,b));
        }
        let machining = 0.82+(0.22*cos(16.*d+1.5*st.y)+0.083*cos(46.*d))*(1.-smoothstep(0.34,0.5,d));
        let under = vec3f(0.019,0.041,0.092)*machining+coat*(0.008+0.085*bell(rad-3.7));
        let spill = bell((abs(p.x)-5.7)*0.45)*bell((p.y-0.21*p.x)*0.39);
        return vec4f(under*shade*(0.12+0.36*bell((rad-4.)*0.5)+0.65*spill),1.);
    }
    if mode == 1. {
        metal = mix(gold,steel,select(0.16,0.72,i.info.y>3.));
        ao = 0.67-0.5*bell(2.8*(rad-3.48))-0.34*bell(rad*0.6);
        let ring = r-i.info.y+0.21;
        metal *= 1.-0.72*bell(ring*52.);
        light += coat*0.36*bell(ring*93.);
        // The front bezel casts a lip shadow across the rear teeth.
        ao *= 1.-0.67*bell((length(p.xy-vec2f(0.19,-0.20))-3.60)*2.15);
    } else if mode == 2. {
        // Countersunk balance weights and two narrow concentric cuts.
        let q = turn(local,-round(a*12./TAU)*TAU/12.);
        let seat = length(q-vec2f(3.245,0.));
        ao = 0.27+0.73*smoothstep(0.136,0.20,seat);
        metal *= 1.-0.68*bell((abs(r-3.255)-0.135)*72.);
        light += gold*0.35*bell((seat-0.167)*90.);
    } else if mode == 3. {
        metal = steel;
        // Slotted blued screws set into the rim.
        let q = turn(local,-round(a*12./TAU)*TAU/12.);
        let cut = smoothstep(0.018,0.033,abs(q.y));
        metal *= mix(0.055,1.,cut);
    } else if mode == 4. {
        metal = steel;
        let u = clamp((r-0.36)*0.39,0.,1.);
        let q = p.xy-vec2f(0.12,-0.1);
        let h = atan2(q.y,q.x+0.00001)-f.g[0].y;
        let fork = (acos(clamp(cos(3.*h),-1.,1.))/3.)*length(q);
        ao = 0.81-0.63*bell((fork-0.086-0.115*pow(abs(length(q)-0.43),2.))*5.);
        light += mix(f.g[2].rgb,f.g[1].rgb,u)*(0.17+0.28*max(0.,-n.z))*ao;
    } else if mode == 5. {
        metal = steel*0.078;
        let h = a*96./TAU;
        let bar = round(h);
        let band = u32(round((1.-cos(bar*TAU/96.))*15.5));
        let reach = 0.054+0.21*f.g[4u+band].x;
        let led = (1.-smoothstep(0.105,0.21,abs(h-bar)))*smoothstep(3.67,3.70,r)
                 *(1.-smoothstep(3.67+reach,3.70+reach,r));
        light += mix(f.g[1].rgb,f.g[3].rgb,f32(band)/31.)*led*0.97;
    } else if mode == 7. {
        let glint = ggx(n,v,normalize(vec3f(-0.4,0.64,-0.8)),0.11);
        // The dark spindle shows through the crown. Refraction concentrates
        // the overhead strip on the opposite shoulder of the bearing.
        let back = local-0.135*v.xy;
        let facets = 0.5+0.5*cos(12.*atan2(back.y,back.x+0.00001));
        let caustic = bell((length(back)-0.202)*21.)*smoothstep(-0.16,0.23,back.x-back.y);
        let stone = vec3f(0.68,0.001,0.035)*(0.043+0.53*smoothstep(0.08,0.26,length(back)))
            +vec3f(1.56,0.085,0.12)*caustic*(0.44+facets);
        return vec4f(stone+studio(ray,0.018)*(0.058+edge)+0.56*glint,1.);
    } else if mode == 8. {
        light = coat*1.12;
    } else if mode == 9. {
        // Stepped blued-steel bearing seats behind the brass train.
        let groove = bell((r-2.64)*48.);
        metal = mix(0.23*steel,0.08*gold,groove);
        ao = 0.66-0.49*bell((rad-3.8)*2.3);
        light = groove*coat*ao*0.19;
    } else if mode == 10. {
        metal = 0.35*steel*smoothstep(0.012,0.029,abs(local.y));
    }
    // Concentric brushing favours a pair of arcs facing the strip lights.
    let lobe = bell(4.*sin(a+0.42+0.32*f.g[0].z));
    let brushed = 0.55+0.065*fine+0.13*lathe+0.89*lobe;
    let key = normalize(vec3f(-0.32+0.2*f.g[0].z,0.38,-1.));
    let shine = studio(ray,rough)*0.70+0.054*ggx(n,v,key,rough+0.055);
    let spec = mix(metal,vec3f(1.),edge)*shine;
    let bounce = metal*(vec3f(0.055,0.043,0.04)+0.15*coat*bell(rad-3.45));
    var col = ((spec+bounce)*brushed*ao+light);
    // A grazing strip outlines the outside teeth when the key misses.
    col += metal*ao*0.34*bell((ray.x+0.03-0.31*ray.y)*5.)*smoothstep(3.7,5.3,rad);
    col *= 1.-0.42*smoothstep(4.7,9.6,rad);
    return vec4f(0.6*col,1.);
}
