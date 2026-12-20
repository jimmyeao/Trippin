// Fine flight feather, lit along the tangent of each strand.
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
    @location(0) uv: vec3f,
    @location(1) xyz: vec3f,
    @location(2) fibre: vec3f,
}
fn bell(x:f32) -> f32 { return exp(-x*x); }
fn sample_at(x:f32) -> vec4f {
    let u = clamp(x,0.,1.)*31.;
    let i = min(30u,u32(u));
    return mix(f.g[2u+i],f.g[3u+i],u-f32(i));
}
fn turn(p:vec2f,a:f32) -> vec2f {
    return p*cos(a)+vec2f(-p.y,p.x)*sin(a);
}

// Each barb sweeps towards the tip as it leaves the shaft. A common
// bend and twist carried along the rachis keeps both vanes attached.
fn bend(u:f32, w:f32, lift:f32) -> vec3f {
    let t = f.g[0].x;
    let m = f.g[0].y;
    let pulse = f.g[0].z;
    let twist = 0.53*sin(5.*u+m)+0.29*cos(t*2.)+pulse*0.32;
    let vane = turn(vec2f(w,lift),twist);
    let arch = sin(u*3.141593);
    let y = (0.58+0.77*pulse)*sin(6.*u-m)*arch+0.38*sin(t*2.)+vane.x;
    let z = 1.28*sin(4.*u+t)+vane.y;
    let xy = turn(vec2f((u-0.51)*12.8,y-0.21),f.g[1].x+0.112*sin(t));
    // Ease the high side of a lifted vane over before it crosses the
    // landscape frame. Portrait uses the full length of the quill.
    let excess = max(0.,abs(xy.y)-2.62);
    let eased = xy.y-sign(xy.y)*excess*excess/(0.94+excess);
    return vec3f(xy.x,mix(eased,xy.y,smoothstep(0.31,1.1,f.g[1].x)),z);
}
@vertex fn vs_main(@builtin(vertex_index) vi:u32,@builtin(instance_index) id:u32) -> V {
    let side = f32(vi&1u)*2.-1.;
    if d.p.x==0. {
        let p = vec2f(side,1.-2.*f32(vi>>1u));
        return V(vec4f(p,0.99999,1.),vec3f(p,0.),vec3f(0.),vec3f(0.));
    }
    let h = f32(vi>>1u)/d.p.z;
    if d.p.x==2. {
        let shaft = (0.008+0.096*(1.-h))*sqrt(smoothstep(0.,0.012,h));
        let p = bend(h,shaft*side,-shaft-0.018);
        return V(f.vp*vec4f(p,1.),vec3f(h,0.,side),p,vec3f(0.));
    }
    let signY = f32(id&1u)*2.-1.;
    // Join neighbouring roots exactly. Separate only the tips and the
    // loose down, where a real feather no longer zips together.
    let root = (f32(id>>1u)+0.5-0.5*signY*side)/d.p.y;
    let a = 0.106+0.894*root;
    let t = f.g[1].y;
    let down = 1.-smoothstep(0.04,0.28,root);
    let spread = (sample_at(root-0.022).w+2.*sample_at(root).w+sample_at(root+0.022).w)*0.25;
    let seam = pow(0.5+0.5*sin(73.*root+signY+2.4*cos(22.*root)),14.);
    let lift = f.g[0].z+0.39*f.g[0].w;
    let tip = smoothstep(0.43,1.,root);
    let width = pow(max(0.,sin(3.141593*root)),0.62+0.49*tip)*(1.93+0.28*signY+0.38*lift);
    let tuft = 0.5+0.5*sin(root*317.+sin(173.*root));
    let fringe = (0.011*sin(382.*root)+0.005*cos(714.*root))*pow(h,8.);
    let len = width*(1.-0.15*down*tuft*pow(h,5.)-0.12*seam+0.10*spread+fringe);
    let s = h*len;
    let gap = sin(73.*root+signY+2.4*cos(22.*root))*seam;
    let wind = sin(18.*root-2.*t+signY)+0.39*sin(43.*root+t);
    let sweep = min(0.51*(1.-a),width*0.086);
    let advance = sweep*h*(0.74+0.26*h+0.09*wind*h+0.04*tuft*down);
    let parted = 0.012*gap*h*h*width*(0.36+lift);
    // Both strips sharing a boundary must evaluate the same displacement
    // there. An instance-based offset left dotted cracks across the vane.
    let group = root*d.p.y/37.;
    let weight = smoothstep(0.86,1.,fract(group));
    let angle = 9.*floor(group)+signY;
    let part = mix(sin(angle),sin(angle+9.),weight);
    let split = 0.004*part*smoothstep(0.54,1.,h)*(1.-tip);
    let u = a+advance+parted+split*width;
    let flutter = s*h*(0.105*wind+0.18*spread+0.11*down*tuft);
    let bow = -0.28*s*(1.-h)+flutter;
    let p = bend(u,s*signY,bow);
    let dir = bend(u+0.01*sweep,(s+0.01*len)*signY,bow+0.01*(0.28*len*(2.*h-1.)+2.*flutter))-p;
    // The two collapsed end barbs have no tangent. Supply the direction
    // of a neighbouring barb to keep their interpolated highlights finite.
    let tangent = select(dir,vec3f(0.7,signY,0.),dot(dir,dir)<1e-10);
    return V(f.vp*vec4f(p,1.),vec3f(root,h*signY,side),p,normalize(tangent));
}

@fragment fn fs_main(i:V) -> @location(0) vec4f {
    let u = i.uv.x;
    let h = abs(i.uv.y);
    let t = f.g[0].x;
    if d.p.x==0. {
        let q = i.uv.xy;
        let pool = bell(length(q-vec2f(0.24*sin(t),0.17))*1.35);
        let beam = bell(2.1*(q.x-0.48*q.y+0.41));
        return vec4f(vec3f(0.009,0.05,0.088)*pool+vec3f(0.019,0.029,0.083)*beam*pool,1.);
    }
    let eye = normalize(f.cam.xyz-i.xyz);
    if d.p.x==2. {
        let x = i.uv.z;
        let gloss = bell(6.*(x-0.38+eye.y));
        let bone = vec3f(1.,0.63,0.31)*max(0.032,0.16+0.37*x+0.39*bell(2.*x));
        return vec4f((bone+gloss*vec3f(1.,0.92,0.68))*(1.-0.84*u),1.);
    }
    // Kajiya-Kay lobes on the barbs. Interference colour follows the
    // changing angle of the tiny platelets along each branch.
    let tangent = normalize(i.fibre);
    let key = normalize(vec3f(0.43*sin(t),0.72,-0.65));
    let tilt = dot(tangent,normalize(eye+key));
    let fan = sign(i.uv.y)*tilt;
    let lobe = bell(4.2*(fan-0.21));
    let fringe = 0.5+0.5*sin(13.*u+2.1*h-4.*fan+0.8*sin(22.*u));
    let copper = sample_at(0.12+0.74*fringe).rgb;
    let teal = mix(vec3f(0.033,0.09,0.62),vec3f(0.044,0.87,0.83),fringe);
    let dye = mix(teal,copper,smoothstep(0.41,0.54,u+0.14*fringe-0.25*h));
    let stripe = 0.5+0.5*sin(38.*u+6.*h-4.*fan+1.2*sin(14.*u));
    let occlusion = (0.35+0.65*smoothstep(0.,0.19,h))*(0.73+0.27*stripe);
    let phase = u*1426.+0.85*sin(h*3.+u*160.)+1.9*sin(211.*u)+0.54*cos(734.*u);
    let fine = exp(-0.13*pow(fwidth(phase),2.));
    let fibres = 0.68+0.31*cos(phase)*fine+0.12*cos(u*643.)+0.1*cos(u*175.);
    let hooks = 278.*h+phase*0.68+1.2*sin(57.*h+31.*u);
    let sheen = cos(hooks)*exp(-0.18*pow(fwidth(hooks),2.));
    let barbs = fibres*(0.84+0.16*cos(phase*0.19)+0.112*sheen);
    let spec = bell(14.*(fan-0.28))*0.36+0.3*bell(11.*(fan+0.42));
    let body = dye*(0.06+0.69*lobe+0.32*fringe)+mix(dye,vec3f(1.),0.38)*spec;
    let edge = 0.26*bell((h-0.89)*18.)*fringe;
    return vec4f((body*barbs*occlusion+edge*copper)*(0.47+0.53*smoothstep(0.,0.23,u)),1.);
}
