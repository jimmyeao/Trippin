// One meridian for each spectral peak. Position and slope agree at the
// valleys, so the profile can use different crest heights without seams.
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
}

const TAU = 6.28318530718;

fn surface(uv: vec2f) -> vec3f {
    let a = TAU*uv.x;
    let count = f.g[0].w;
    let spoke = floor(uv.x*count+0.5);
    let tip = f.g[5u+u32(spoke-count*floor(spoke/count))];
    let lobe = 0.5 + 0.5*cos(count*a);
    let jet = lobe*lobe*lobe*lobe;
    let v = uv.y;
    let waist = sin(3.14159265*v);
    let rib = sin(a*7.0+v*4.0+f.g[1].x)+0.48*sin(a*13.0-5.0*v);
    let r = f.g[0].x + v*v*f.g[0].z + jet*v*v*tip.y + waist*(0.12*rib-0.67);
    let h = v*f.g[0].y + v*v*v*jet*tip.x;
    return vec3f(r*cos(a),h,r*sin(a));
}

@vertex
fn vs_main(@location(0) p: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f) -> V {
    if draw.p.x == 0.0 {
        let wp = surface(uv);
        let du = surface(uv+vec2f(0.00037,0.0))-surface(uv-vec2f(0.00037,0.0));
        let dv = surface(uv+vec2f(0.0,0.001))-surface(uv-vec2f(0.0,0.001));
        return V(f.view_proj*vec4f(wp,1.0),wp,normalize(cross(dv,du)),uv);
    }
    let v = vec4f(p,1.0);
    let wp = vec3f(dot(draw.m[0],v),dot(draw.m[1],v),dot(draw.m[2],v));
    let n = vec3f(dot(draw.nm[0].xyz,normal),dot(draw.nm[1].xyz,normal),dot(draw.nm[2].xyz,normal));
    return V(f.view_proj*vec4f(wp,1.0),wp,normalize(n),uv);
}

fn strip(x: f32) -> f32 { return exp(-x*x); }

@fragment
fn fs_main(i: V) -> @location(0) vec4f {
    let p = i.wp;
    let view = normalize(f.cam.xyz-p);
    let t = f.g[1].x;
    let a = atan2(p.z,p.x+1e-7);
    let r = length(p.xz);
    let dark = f.g[2].rgb;
    let body = f.g[3].rgb;
    let edge = f.g[4].rgb;
    let cool = vec3f(0.17,0.43,1.0);
    let tint = mix(body,edge,0.5+0.5*sin(3.0*a+t));
    if draw.p.x == 2.0 {
        // Only the pool ripples. Let the mirrored draw below it show
        // through between the crests, with no ground plane at the horizon.
        let d = r-f.g[0].x;
        // Cross-waves break the specular return into arcs on the pool.
        let cross_wave = sin(3.1*p.z+t+sin(2.3*p.x-t))+0.48*sin(6.2*p.x+4.1*p.z+t);
        let ripple = 0.5+0.5*cos(10.8*d-2.0*f.g[1].w-3.2*f.g[1].y+0.65*cross_wave);
        let light = 0.12+0.88*strip(1.6*sin(3.0*a-t+0.53*cross_wave));
        let glint = light*pow(max(ripple,0.0),4.0)*strip((d-0.92)*0.47)*smoothstep(0.0,1.1,r);
        let ring = strip(d*7.0);
        let colour = tint*(glint*0.35+ring*0.84)+cool*0.049*strip(d*0.55);
        return vec4f(ACES_MATCH*colour,0.0);
    }
    let n = normalize(i.n);
    let ray = reflect(-view,n);
    let fres = pow(1.0-clamp(abs(dot(n,view)),0.0,1.0),3.0);
    let azimuth = atan2(ray.z,ray.x+1e-7);
    // The smaller beads only have room for one overhead catchlight.
    if draw.p.x == 1.0 {
        let lamp = max(0.0,dot(ray,normalize(vec3f(-0.5,0.8,-0.45))));
        let bead = mix(dark,tint,0.5-0.48*ray.y)*(0.45+0.98*fres)
            + cool*(0.04+0.36*fres)+vec3f(3.5,3.2,2.8)*pow(lamp,9.0);
        return vec4f(ACES_MATCH*bead,1.0);
    }
    let box = strip((ray.y-0.65+0.16*ray.x)*15.0);
    let under = strip((ray.y+0.38)*7.7);
    let vertical = strip(6.3*cos(azimuth-t));
    let ripples = sin(p.y*6.1+4.0*a+1.48*sin(6.0*a+t));
    let fold = strip((ray.y+0.12*ripples)*13.0);
    let rim = smoothstep(0.96,1.0,i.uv.y);
    let base = mix(dark,tint,0.45+0.35*ray.y);
    var col = base*(0.27+0.12*ripples+vertical*1.45)+cool*(0.062+under*1.3);
    col += (tint+0.19)*(rim*1.74+1.34*fres)+vec3f(1.0,0.93,0.84)*(box*1.81+fold*0.61);
    col += edge*(0.39+0.13*ripples)*strip((p.y-0.17)*4.7);
    return vec4f(ACES_MATCH*col,1.0);
}
