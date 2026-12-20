// Each column is a section across the same twisting, suspended light curtain.
struct Frame {
    vp: mat4x4f,
    cam: vec4f,
    g: array<vec4f,128>,
}
struct Draw {
    m: array<vec4f,3>,
    nm: array<vec4f,3>,
    p: vec4f,
    e: vec4f,
}
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<uniform> d: Draw;

struct V {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) tint: vec3f,
    @location(2) optics: vec3f,
}
const TAU = 6.283185307;
fn bell(x:f32) -> f32 { return exp(-x*x); }
fn sample_at(x:f32) -> vec4f {
    let h = clamp(x,0.,1.)*31.;
    let k = min(30u,u32(h));
    return mix(f.g[1u+k],f.g[2u+k],h-f32(k));
}

@vertex fn vs_main(@builtin(vertex_index) vi:u32,@builtin(instance_index) id:u32) -> V {
    let t = f.g[0].x;
    let m = f.g[0].y;
    let kick = f.g[0].z;
    let side = f32(vi&1u)*2.-1.;
    let corner = vec2f(side,f32(vi>>1u)*2.-1.);
    if d.p.x==0. {
        return V(vec4f(corner,0.999,1.),corner,f.g[12].rgb,vec3f(t,0.,0.));
    }
    let row = f32(id%12u)/11.-0.5;
    let rand = fract(f32(id)*vec2f(0.618034,0.324718));
    let u = (f32(id/12u)+0.5+row*0.48)/192.;
    let x = (u-0.5)*18.8;
    let a = 0.47*x+2.*t;
    let twist = 0.72*x-m;
    let spec = sample_at(abs(2.*u-1.)).w;
    let depth = 5.75*row;
    let drift = 0.68*cos(a)+0.67*sin(twist);
    // The motor changes the payout. The fixed suspension rail never sways.
    let pleat = row*(2.6*sin(twist)+1.05*cos(2.*a));
    let payout = -0.6+1.38*sin(a)+0.43*sin(twist*2.+row)
               + pleat+0.21*(rand.y-0.5)+0.85*(spec-0.5)
               + kick*(1.05*cos(a+2.3*row)+0.43)+0.36*f.g[0].w*sin(twist);
    // Ease the ends of the stroke so near rows don't fall out of shot.
    let near = smoothstep(0.2,3.8,-depth-drift);
    let height = 0.16+payout*inverseSqrt(1.+(0.022+0.039*near)*payout*payout);
    let sway = 1.05*cos(a+0.7*row)+0.72*kick*sin(twist);
    let strand = d.p.x==1.;
    let h = select(0.,f32(vi/2u)/20.,strand);
    let weight = 1.-h;
    let p = vec3f(x+weight*weight*sway,mix(height,9.,h),depth+weight*drift);
    let tangent = vec3f(-2.*weight*sway,9.-height,-drift);
    let eye = normalize(f.cam.xyz-p);
    let across = normalize(cross(eye,tangent));
    let up = cross(across,eye);
    // A travelling plane of focus leaves a sharp seam of glass and broad
    // circles of confusion towards the front and back rows.
    let focus = abs(p.z-0.76*sin(m));
    let blur = smoothstep(0.28,4.0,focus);
    let drop = 0.036+0.029*rand.y;
    let radius = drop+0.118*blur;
    let width = 0.024+0.09*blur;
    let local = select(corner,vec2f(side,h),strand);
    let offset = select(radius*2.3*(across*corner.x+up*corner.y),width*side*across,strand);
    let hue = 0.48+0.30*sin(a-0.5*m+0.76*row)+0.18*cos(2.*twist+row);
    let dye = sample_at(hue).rgb;
    let colour = mix(dye,vec3f(0.043,0.39,1.),0.73*smoothstep(0.24,0.49,row));
    let flux = (0.23+0.77*rand.x*rand.x)*(0.76-0.41*row);
    let travel = 0.27+0.22*cos(2.*a-m+row)+0.14*spec;
    let coverage = select(drop*drop/(radius*radius),0.024/width,strand);
    return V(f.vp*vec4f(p+offset,1.),local,colour*flux*coverage,vec3f(blur,travel,rand.y));
}

@fragment fn fs_main(i:V) -> @location(0) vec4f {
    if d.p.x==0. {
        let q = i.uv;
        let beam = bell(1.8*(q.x+0.31*q.y-0.25*cos(i.optics.x)));
        let haze = (vec3f(0.005,0.016,0.046)+0.018*i.tint)*beam*bell(q.y-0.65);
        return vec4f(haze,1.);
    }
    let soft = i.optics.x;
    if d.p.x==1. {
        let x = i.uv.x;
        let h = i.uv.y;
        let reach = i.optics.y;
        // Filter the narrow reflection when the strand drops below two pixels.
        let aa = clamp(fwidth(x)*0.45,0.,1.);
        let scale = inverseSqrt(1.+8.*aa*aa);
        let coat = scale*(bell(3.7*scale*(x-0.23))+0.42*bell(6.2*scale*(x+0.47)));
        let filament = mix(coat,bell(1.93*x),soft)*(1.-smoothstep(0.67,1.,abs(x)));
        let gleam = bell((h-reach)*38.)+0.26*bell((h-reach-0.048)*95.);
        let attenuation = exp(-6.8*h)+0.062*(1.-h);
        return vec4f(i.tint*filament*(0.42*attenuation+0.39*gleam),1.);
    }
    let q = i.uv*2.3;
    let r = length(q);
    // A glass bead with a hot end face, off-axis reflection and lower
    // caustic. Defocused beads conserve flux and pick up an aperture rim.
    let body = 1.-smoothstep(0.82,1.06,r);
    let rim = bell((r-0.83)*9.);
    let glint = bell(4.8*length(q-vec2f(-0.24,0.36)));
    // The lower caustic faces away from the strip. Keep an unlit gap
    // between it and the upper reflection even on the saturated tips.
    let facet = bell(4.6*(length(q-vec2f(-0.11,0.16))-0.77))*max(0.,-q.y)*body;
    let glass = body*0.29+rim*(1.2+0.68*q.x)+6.4*facet+glint*4.4;
    let bokeh = 1.74*body+0.45*rim;
    let light = mix(glass,bokeh,soft)+0.12*bell(0.97*r);
    let core = vec3f(length(i.tint)*glint*(1.-soft)*2.7);
    return vec4f(i.tint*light+core,1.);
}
