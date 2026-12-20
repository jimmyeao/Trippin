// Closed scan in a black room. The projector is drawn by lasers.wgsl.
// Only a camera ray's intervals inside the laser sheet can scatter light.
const ACES_MATCH = 0.6;
const TAU = 6.28318530718;
struct Frame {
    view_proj: mat4x4f,
    cam: vec4f,
    g: array<vec4f, 128>,
}
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(2) var noise: texture_3d<f32>;
@group(0) @binding(3) var wrap_smp: sampler;
@group(0) @binding(4) var air_out: texture_storage_3d<rgba16float, write>;
@group(0) @binding(5) var air: texture_3d<f32>;
@group(0) @binding(6) var clamp_smp: sampler;
@group(1) @binding(0) var scene: texture_depth_2d;

const lo = vec3f(-14.0, -7.0, -31.0);
const span = vec3f(28.0, 24.0, 34.0);
const flip = vec3f(1.0, 1.0, -1.0);
const sides = 120u;
const steps = 96u;
const skin = 0.019; // radial half thickness in metres

fn sample_air(q: vec3f) -> vec4f {
    return textureSampleLevel(noise, wrap_smp, q, 0.0);
}

// The domain warp and rolling banks in common.wgsl's smoke2d, in world
// space. Bake the slow scales once. No scan colour or illumination here.
@compute @workgroup_size(4, 4, 4)
fn smoke(@builtin(global_invocation_id) id: vec3u) {
    let p = lo+(vec3f(id)+0.5)/vec3f(textureDimensions(air_out))*span;
    let drift = f.g[0].xyz;
    let q = (p-drift)/12.0;
    let turn = sample_air(q*0.86+0.27+drift*0.034).gba-0.5;
    let warp = turn*vec3f(2.3, 3.8, 1.65);
    let swirled = q+warp*0.16;
    let billow = sample_air(swirled).b;
    let folds = sample_air(swirled.zxy*2.35+0.63-drift*0.032).b;
    // A bank of fog rolls across the room. Viewed down the axis, the
    // places where it catches the scan describe a broken, smoky opening.
    let front = p.z+7.8+0.23*p.x+1.7*warp.z+1.1*sin(drift.y*0.8+0.4*p.x);
    let bank = exp(-0.32*front*front);
    if f.g[25].x>0.0 {
        // On axis a whole wall projects into the lens. Leave holes
        // on the scale of the rolling banks, shared by both scans.
        textureStore(air_out, id, vec4f(warp, mix(billow, folds, 0.27)-0.012+0.026*bank));
        return;
    }
    textureStore(air_out, id, vec4f(warp, mix(billow, folds, 0.36)-0.014+0.062*bank));
}

// Keep the wisps off the coarse grid. At four base cells per tile the
// two detail scales roll over ~36 cm and ~8 cm, with finer fbm within.
fn density(p: vec3f) -> f32 {
    let bank = textureSampleLevel(air, clamp_smp, (p-lo)/span, 0.0);
    let q = p-f.g[0].xyz;
    if f.g[25].x>0.0 {
        // Fine detail can feather a cloud, but can't fill a clear patch.
        // The smoother Perlin channel keeps distant wisps from sparkling.
        let cloud = smoothstep(0.456, 0.570, bank.w);
        let wisp = sample_air((q+bank.xyz*0.34)*0.57+vec3f(0.23, 0.47, 0.03)).b;
        return cloud*(0.48+0.54*smoothstep(0.34, 0.66, wisp));
    }
    let w = q+bank.xyz*0.66;
    let curl = sample_air(w*0.69+vec3f(0.23, 0.47, 0.03));
    let grain = sample_air((w.yzx+bank.zxy*0.13)*3.1+0.7);
    // The blue channel occupies roughly 0.37..0.64. Stretch it before
    // carving holes, so bright clouds alternate with almost clean air.
    let d = 0.55*bank.w+0.30*curl.b+0.15*grain.b;
    let fog = smoothstep(0.447, 0.565, d);
    return fog*fog*(0.48+1.65*grain.r+0.56*curl.a);
}

fn spoke(index: u32) -> vec2f {
    let j = (index%sides)*2u;
    let a = TAU*f32(j)/240.0;
    let cs = f.g[1].xy;
    let dir = cs*cos(a)+vec2f(-cs.y, cs.x)*sin(a);
    return dir*f.g[26u+j/4u][j%4u];
}
fn section(k: u32) -> f32 {
    return f.g[86u+k/4u][k%4u];
}

struct Cell {
    @builtin(position) pos: vec4f,
    @location(0) entry: vec3f,
    @location(1) @interpolate(flat) edges: vec4f,
    @location(2) @interpolate(flat) plane: vec4f,
    @location(3) @interpolate(flat) ends: vec2f,
    @location(4) @interpolate(flat) layer: u32,
}

// Work in projector coordinates (+z along the scan). Between two
// sections each chord sweeps a plane. Offset that plane by +/-skin
// along the spokes and close the four sides. The cells tile exactly,
// even where a kick folds the profile or a star turns back on itself.
// Rasterize only the entry faces, so a grazing ray can cross several
// cells without counting any part of its illuminated path twice.
@vertex fn vs_sheet(@builtin(vertex_index) vertex: u32, @builtin(instance_index) layer: u32) -> Cell {
    let empty = Cell(vec4f(2.0, 2.0, 2.0, 1.0), vec3f(0.0), vec4f(0.0), vec4f(0.0), vec2f(0.0), layer);
    if layer==1u && f.g[2].x<=0.0 { return empty; }
    let cell = vertex/24u;
    let face = vertex/6u%4u;
    let j = cell%sides;
    let k = cell/sides;
    let a = spoke(j);
    let b = spoke(j+1u);
    let edges = vec4f(-a.y, a.x, b.y, -b.x);
    // dot(gradient,a) == dot(gradient,b) == 1.
    let gradient = (edges.xy+edges.zw)/dot(edges.xy,b);
    let dz = f.g[3].w/f32(steps);
    let z0 = max(0.25, f32(k)*dz);
    let z1 = f32(k+1u)*dz;
    let scale = select(1.0, 0.63, layer==1u);
    let r1 = section(k+1u)*scale;
    let r0 = select(section(k)*scale, r1*z0/z1, k==0u);
    let slope = (r1-r0)/(z1-z0);
    let plane = vec4f(gradient, -slope, slope*z0-r0);
    let eye = (f.cam.xyz-f.g[3].xyz)*flip;
    let uv = array(vec2f(0,0), vec2f(1,0), vec2f(0,1), vec2f(0,1), vec2f(1,0), vec2f(1,1))[vertex%6u];

    // At most one of each pair of parallel faces can face the camera.
    // Both angular boundaries can face it on the far side of the tube.
    var right = uv.x>0.5;
    var far_end = uv.y>0.5;
    var outside = uv.x>0.5;
    if face==0u {
        let side = dot(plane, vec4f(eye, 1.0));
        if abs(side)<=skin { return empty; }
        outside = side>0.0;
    } else if face==1u {
        if eye.z>=z0 && eye.z<=z1 { return empty; }
        far_end = eye.z>z1;
        outside = uv.y>0.5;
    } else {
        right = face==3u;
        if dot(select(edges.xy,edges.zw,right),eye.xy)>=0.0 { return empty; }
    }
    let radius = select(r0,r1,far_end)+select(-skin,skin,outside);
    let q = vec3f(select(a,b,right)*radius, select(z0,z1,far_end));
    let wp = f.g[3].xyz+flip*q;
    return Cell(f.view_proj*vec4f(wp,1.0), q, edges, plane, vec2f(z0,z1), layer);
}

// Positive half space. Only planes we're leaving bound the interval.
fn exit_at(h: f32, rate: f32) -> f32 {
    return select(1000.0, max(h,0.0)/max(-rate,1e-8), rate < -1e-8);
}

fn path_length(i: Cell, rd: vec3f) -> f32 {
    let q = i.entry;
    let s = dot(i.plane, vec4f(q,1.0));
    let ds = dot(i.plane.xyz, rd);
    let wall = min(exit_at(skin-s,-ds), exit_at(skin+s,ds));
    let ends = min(exit_at(i.ends.y-q.z,-rd.z), exit_at(q.z-i.ends.x,rd.z));
    let a = exit_at(dot(i.edges.xy,q.xy),dot(i.edges.xy,rd.xy));
    let b = exit_at(dot(i.edges.zw,q.xy),dot(i.edges.zw,rd.xy));
    return min(min(wall,ends),min(a,b));
}

fn crest(z: f32, centres: vec4f, strength: vec4f) -> f32 {
    // A travelling compression of the lit smoke. No independent line
    // at the crest, so it disappears in the same gaps as the sheet.
    let x = (centres-z)*1.65;
    return dot(strength, exp(-x*x));
}

fn axial_gain(z: f32, eye_z: f32, rate: f32, inner: bool) -> f32 {
    // The length through the two parallel walls is 2*skin/rate.
    // Above 6 cm let it grow as sqrt(length). Use the unsplit slab
    // for this gain so crossing a cell boundary doesn't reset the knee.
    let grazing = sqrt(min(1.0, max(rate, 0.012)*0.06/(2.0*skin)));

    // Measure projected radius in units of this shell's own outline.
    // The same broad bank follows a turning square, its nested copy
    // and the moving bulge without tracing a line around any of them.
    let r = z/max((eye_z-z)*f.g[25].x, 0.1);
    // Leave a trough between the two colours as the second scan fades in.
    let rise = mix(0.43, 0.79, f.g[2].x);
    let rim = smoothstep(rise, 1.03, r)*(1.0-smoothstep(1.03, select(1.90, 1.30, inner), r));
    let apex = 1.0-smoothstep(0.45, 2.2, z);
    return grazing*select(1.0, 0.38, inner)*(0.012+1.55*rim+0.21*apex);
}

@fragment fn fs_sheet(i: Cell) -> @location(0) vec4f {
    let eye = (f.cam.xyz-f.g[3].xyz)*flip;
    let ray = i.entry-eye;
    let dist = length(ray);
    let rd = ray/max(dist,1e-6);
    var path = path_length(i,rd);
    let depth = textureLoad(scene, vec2i(i.pos.xy), 0);
    if depth < 1.0 {
        let m = transpose(f.view_proj);
        let scale = dot(m[2].xyz, m[3].xyz);
        let limit = (scale*m[3].w-m[2].w)/max(scale-depth, 1e-6);
        path = min(path, limit/max(dot(m[3].xyz, rd*flip), 1e-6)-dist);
    }
    let lens = smoothstep(f.g[2].z, f.g[2].w, dist+0.5*path);
    if path<=0.0 || lens<=0.0 { return vec4f(0.0); }

    // Quadrature along the exact clipped interval. Long tangencies
    // accumulate more smoke. Empty space costs no volume samples.
    let count = clamp(i32(ceil(path*25.0)), 2, 8);
    let dt = path/f32(count);
    let wp = f.g[3].xyz+i.entry*flip;
    let step_ray = rd*flip*dt;
    var scatter = 0.0;
    for (var k=0; k<count; k++) {
        scatter += density(wp+(f32(k)+0.5)*step_ray);
    }
    let mid = i.entry+rd*(0.5*path);
    let end = 1.0-smoothstep(0.89, 1.0, mid.z/f.g[3].w);
    let kick = crest(mid.z, f.g[111], f.g[113])+crest(mid.z, f.g[112], f.g[114]);

    // Only the faint shutter texture follows the rotating scanner.
    // Integer harmonics close the seam. Suppress them near the aperture
    // where many scan cycles would project onto a single pixel.
    let cs = f.g[1].xy;
    let theta = atan2(dot(mid.xy, vec2f(-cs.y,cs.x)), dot(mid.xy,cs));
    let sweep = 184.0*theta+4.6*mid.z-3.7*f.g[1].z;
    let band = 1.0+0.068*sin(sweep)*smoothstep(0.035,0.14,length(mid.xy)/max(dist,0.1));
    let source = f.g[23u+i.layer].rgb;
    let power = f.g[2].y*select(1.0,f.g[2].x,i.layer==1u);
    let falloff = 40.0/(1.0+0.62*length(mid));
    var energy = scatter*dt*falloff*f.g[0].w*power*end*lens*band*(1.0+1.45*kick);
    if f.g[25].x>0.0 {
        energy *= axial_gain(mid.z, eye.z, abs(dot(i.plane.xyz,rd)), i.layer==1u);
    }
    let clip = 0.24*smoothstep(3.5,9.0,energy);
    return vec4f(ACES_MATCH*energy*mix(source,vec3f(1.0),clip), 0.0);
}

// Local lens diffraction centred on the projected aperture. This is
// independent of the smoke and follows the projector through every cut.
struct Flare { @builtin(position) pos: vec4f, @location(0) delta: vec2f }
@vertex fn vs_flare(@builtin(vertex_index) v: u32) -> Flare {
    let corner = array(vec2f(-1,-1), vec2f(1,-1), vec2f(-1,1), vec2f(-1,1), vec2f(1,-1), vec2f(1,1))[v];
    let m = transpose(f.view_proj);
    let scale = vec2f(length(m[0].xyz), length(m[1].xyz));
    let p = f.view_proj*vec4f(f.g[3].xyz, 1.0);
    let delta = corner*0.19;
    return Flare(vec4f(p.xy/p.w+scale*delta, 0.0, 1.0), delta);
}
fn spike(p: vec2f, axis: vec2f) -> f32 {
    let q = abs(dot(p,axis));
    let d = abs(dot(p,vec2f(-axis.y,axis.x)));
    return exp(-q*26.0-d/(0.00085+q*0.009));
}
@fragment fn fs_flare(i: Flare) -> @location(0) vec4f {
    let p = i.delta;
    let r = length(p);
    let rays = spike(p,vec2f(0.995,0.10))+0.68*spike(p,vec2f(0.411,0.912))
             +0.78*spike(p,vec2f(-0.584,0.812));
    let core = exp(-r*r*21000.0);
    let colour = f.g[23].rgb;
    let glint = vec3f(9.0*core)+colour*(2.5*exp(-r*83.0)+2.8*rays);
    return vec4f(glint*(ACES_MATCH*f.g[2].y*(1.0-smoothstep(0.13,0.19,r))), 0.0);
}
