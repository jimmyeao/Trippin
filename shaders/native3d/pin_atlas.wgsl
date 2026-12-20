// The top is satin ceramic set into a chrome chamfer. A narrow luminous
// collar catches the edges of the pins on the far side of a valley.
const ACES_MATCH = 0.6;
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
    @location(3) @interpolate(flat) controls: vec4f,
    @location(4) @interpolate(flat) dye: vec4f,
}

@vertex
fn vs_main(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f, d: Instance) -> V {
    // Trim the hidden end just below the deck. The full shaft would
    // otherwise show outside the tray when viewed across the low side.
    var v = vec4f(p,1.0);
    if d.p.x == 0.0 { v.y = max(p.y,-d.p.y-0.03); }
    let wp = vec3f(dot(d.x,v),dot(d.y,v),dot(d.z,v));
    return V(f.view_proj*vec4f(wp,1.0),wp,n,p,d.p,d.e);
}

fn gleam(x: f32) -> f32 { return exp(-x*x); }

@fragment
fn fs_main(i: V) -> @location(0) vec4f {
    let p = i.wp;
    let n = normalize(i.n);
    let eye = normalize(f.cam.xyz-p);
    let ray = reflect(-eye,n);
    let steel = vec3f(0.29,0.46,0.76);
    let gold = vec3f(1.0,0.63,0.31);
    let scan = gleam(0.61*(p.x-8.3*f.g[0].y+0.64*p.z));
    if i.controls.x > 1.5 {
        let d = length(max(abs(p.xz)-vec2f(9.91,4.9),vec2f(0.0)));
        let pool = exp(-1.26*d);
        return vec4f(ACES_MATCH*(vec3f(0.005,0.007,0.017)+steel*pool*(0.075+0.12*scan)),1.0);
    }
    // A narrow reflection on the bevel was often smaller than one
    // pixel. Use a larger, dimmer softbox to keep the glint continuous.
    let edge = 0.74*gleam(5.0*(ray.y-0.18))+0.28*gleam(7.5*(ray.x+0.6));
    if i.controls.x > 0.5 {
        let rail = gleam(31.0*(p.y+0.255));
        let base = steel*(0.026+0.31*edge+0.042*scan)+gold*rail*(0.26+scan);
        return vec4f(ACES_MATCH*base,1.0);
    }
    let dye = i.dye.rgb;
    let relief = i.controls.z;
    let wave = i.controls.w;
    let depth = i.controls.y-p.y;
    let rim = gleam(23.0*(depth-0.083));
    // Light drops away steeply between the shoulders. The caps share
    // one broad travelling reflection, so the terrain reads at phone size.
    var col = steel*(0.041+0.43*edge+0.073*scan);
    col += dye*(0.16+0.39*wave+1.13*rim);
    col *= (0.14+0.86*exp(-1.6*max(0.0,depth)))*smoothstep(0.0,0.24,p.y);
    if n.y > 0.98 {
        let radial = length(i.local.xz);
        let sheen = 0.17*gleam(16.0*(radial-0.171));
        col = dye*(0.34+0.74*relief+0.31*wave+0.21*i.dye.w)
            + steel*(0.029+0.24*scan)+gold*sheen*(0.27+0.73*scan);
    } else if n.y > 0.45 {
        col += (gold+0.36*dye)*(0.12+0.56*edge+0.19*scan);
    }
    return vec4f(ACES_MATCH*col,1.0);
}
