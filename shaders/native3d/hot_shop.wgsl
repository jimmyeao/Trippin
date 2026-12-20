// Hot Shop. The angular coordinate belongs to the glass. Its colour
// inclusions follow the twist, the studio windows stay put.
const ACES_MATCH = 0.6;
const TAU = 6.28318530718;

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
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
}

fn gather(row: u32, turn: f32) -> vec3f {
    let count = f.g[0].w;
    let section = f.g[5u+u32(count)+row];
    let x = section.w;
    let a = TAU*fract(turn);
    let rib = floor(fract(turn)*count+0.5);
    let band = f.g[5u+u32(rib-count*floor(rib/count))].x;
    let groove = 0.5+0.5*cos(a*count);
    let r = section.y*(0.96+(0.048+0.086*band)*groove*groove*(1.0-x*x));
    let phi = a+f.g[0].x+x*(f.g[0].y+0.48*sin(3.0*x+f.g[1].x));
    return vec3f(section.x,section.z+r*cos(phi),r*sin(phi));
}

@vertex
fn vs_main(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f) -> V {
    if draw.p.x == 1.0 {
        let v = vec4f(p,1.0);
        let wp = vec3f(dot(draw.m[0],v),dot(draw.m[1],v),dot(draw.m[2],v));
        return V(f.view_proj*vec4f(wp,1.0),wp,n,uv);
    }
    let last = u32(f.g[0].z);
    let row = u32(round(uv.x*f.g[0].z));
    let wp = gather(row,uv.y);
    var normal = vec3f(select(-1.0,1.0,row==last),0.0,0.0);
    if row>0u && row<last {
        let along = gather(row+1u,uv.y)-gather(row-1u,uv.y);
        let around = gather(row,uv.y+0.001)-gather(row,uv.y-0.001);
        normal = normalize(cross(around,along));
    }
    return V(f.view_proj*vec4f(wp,1.0),wp,normal,uv);
}

fn stripe(x: f32) -> f32 { return exp(-x*x); }

@fragment
fn fs_main(i: V) -> @location(0) vec4f {
    let dark = f.g[2].rgb;
    let body = f.g[3].rgb;
    let hot = f.g[4].rgb;
    let blue = vec3f(0.15,0.4,0.92);
    if draw.p.x == 1.0 {
        let halo = exp(-dot(i.wp.xy*i.wp.xy,vec2f(0.006,0.026)));
        return vec4f(ACES_MATCH*(vec3f(0.004,0.005,0.016)+(dark*0.095+blue*0.038)*halo),1.0);
    }

    let n = normalize(i.normal);
    let eye = normalize(f.cam.xyz-i.wp);
    let ray = reflect(-eye,n);
    let grazing = 1.0-clamp(dot(eye,n),0.0,1.0);
    let fresnel = grazing*grazing*grazing;
    let t = f.g[1].x;
    let x = i.wp.x*0.117;
    let a = TAU*i.uv.y;
    let taper = max(0.0,1.0-x*x);

    // Long coloured canes inside the glass appear displaced by the
    // fluted surface. Fade their angular detail where all ribs meet.
    let vein = a*5.0+4.3*x+1.26*sin(3.0*a+x*6.0+t)+0.58*ray.y;
    let layer = 0.5+0.5*cos(vein);
    let thread = stripe(7.2*sin(vein+0.42*cos(5.0*x-a)));
    let fire = mix(dark,body,0.5+0.46*sin(4.5*x+t));
    var col = mix(fire,hot,taper*layer*layer)*(0.22+0.47*grazing+0.33*layer*taper);
    col += (0.5*hot+vec3f(0.43,0.13,0.018))*thread*taper;
    col += hot*0.46*stripe(7.8*(x-0.75*sin(t)))*taper;
    col *= 0.34+0.66*smoothstep(-0.71,0.72,n.y-0.2*ray.x);

    // Two strip lights, a black flag between them and a cobalt bounce.
    let window = stripe(9.5*(ray.y-0.62-0.16*ray.x));
    let strip = stripe(32.0*(ray.y-0.425-0.16*ray.x));
    let side = stripe(15.0*(ray.x+0.74));
    let bottom = stripe(8.4*(ray.y+0.74));
    col += vec3f(1.0,0.89,0.72)*(1.84*window+0.57*strip+0.61*side);
    col += blue*(0.57*bottom+0.12*fresnel);
    col += (hot+0.23)*1.44*fresnel;
    return vec4f(ACES_MATCH*col,1.0);
}
