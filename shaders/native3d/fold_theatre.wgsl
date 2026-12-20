// Projection mapping on pleated ivory paper. All distances are in metres.
const ACES_MATCH = 0.6;
struct Frame {
    view_proj: mat4x4f,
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
@group(0) @binding(1) var<uniform> draw: Draw;
struct V {
    @builtin(position) pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
    @location(3) @interpolate(flat) ridges: vec4f,
    @location(4) @interpolate(flat) audio: vec2f,
}

@vertex
fn vs_main(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f) -> V {
    let v = vec4f(p,1.0);
    let wp = vec3f(dot(draw.m[0],v),dot(draw.m[1],v),dot(draw.m[2],v));
    let i = u32(uv.x);
    // Strip the index before interpolation. Rounding at an integer on
    // a ridge would otherwise wrap the first pixel to the opposite fold.
    let local = vec2f(fract(uv.x)*1.25,uv.y);
    return V(f.view_proj*vec4f(wp,1.0),wp,n,local,f.g[8u+i],f.g[44u+i].xy);
}

fn wedge(a: vec2f, b: vec2f) -> f32 {
    return a.x*b.y-a.y*b.x;
}

// Cast toward the projector until the ray crosses the opposite ridge
// in plan. A crossing beyond the cut end of the paper casts no shadow.
fn shadow(p: vec3f, light: vec3f, ridge: vec2f) -> f32 {
    let den = wedge(ridge,light.xy);
    if abs(den)<0.0001 { return 0.0; }
    let r = wedge(p.xy,light.xy)/den;
    let t = wedge(p.xy,ridge)/den;
    let cover = smoothstep(0.0,0.06,t)*smoothstep(f.g[2].x,f.g[2].x+0.035,r)
              * (1.0-smoothstep(0.97,1.0,r));
    return cover*smoothstep(-0.025,0.055,p.z+t*light.z-r*f.g[2].y);
}

@fragment
fn fs_main(i: V) -> @location(0) vec4f {
    let light = f.g[0].xyz;
    let kick = f.g[0].w;
    let pan = f.g[1].z;
    let primary = f.g[3].rgb;
    let accent = f.g[4].rgb;
    let gold = f.g[5].rgb;
    let q = i.wp.xy/vec2f(1.46,1.0);
    if draw.p.x>0.5 {
        // Spill falls on a recessed black cyclorama. Leave the aperture dark.
        let d = length(q);
        let spill = exp(-0.56*abs(d-4.3))*smoothstep(0.35,1.8,d);
        let pool = exp(-1.3*abs(d-1.45))*smoothstep(0.65,1.45,d);
        return vec4f(ACES_MATCH*(primary*0.115*spill+accent*0.33*pool),1.0);
    }
    let x = i.uv.x;
    let r = (i.uv.y-f.g[2].x)/(1.0-f.g[2].x);
    let ridge = select(i.ridges.zw,i.ridges.xy,x>0.5);
    let visible = 1.0-0.91*shadow(i.wp,light,ridge);
    let incidence = max(0.0,dot(i.n,normalize(light)));
    let side = 2.0*abs(x-0.5);
    let occlusion = 0.24+0.76*sqrt(side);
    let paper = vec3f(0.97,0.86,0.71);
    let chalk = paper*(0.025+0.14*incidence*visible)*occlusion;

    // One continuous strip bends over both slopes. Keep its luminous
    // leading edge visible as the kick broadens the wedges up the fans.
    let height = 0.09+0.48*i.audio.x+0.22*kick+0.10*f.g[1].y;
    let head = height+0.095*side+0.072*i.audio.y*pan;
    let width = 0.12+0.55*kick+0.17*f.g[1].x;
    let spread = smoothstep(0.86-width,1.03-width,side);
    let wash = (1.0-smoothstep(head-0.02,head+0.02,r))*(0.15+0.85*spread);
    let chase = exp(-13.0*abs(r-0.45-0.29*pan-0.14*i.audio.y));
    let edge = exp(-112.0*abs(r-head));
    let filament = exp(-38.0*abs(1.0-side));
    let outline = exp(-120.0*abs(r-0.985))+exp(-96.0*r);
    let dye = mix(primary,accent,smoothstep(0.0,0.68,r));
    let projected = mix(dye,gold,0.42*chase)*(wash+0.37*chase);
    let key = projected*(0.09+1.45*incidence*visible)*occlusion;
    let trim = (0.12+gold)*(0.29*outline+filament*(0.23+0.83*chase)+edge*(0.31+0.53*spread));
    return vec4f(ACES_MATCH*(chalk+key+trim),1.0);
}
