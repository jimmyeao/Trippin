// Projector hardware uses lasers.wgsl. Here the only source of light
// in the air is a crossing of the swept surface.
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
@group(0) @binding(4) var light_out: texture_storage_3d<rgba16float, write>;
@group(0) @binding(5) var light_vol: texture_3d<f32>;
@group(0) @binding(6) var clamp_smp: sampler;
@group(1) @binding(0) var scene: texture_depth_2d;

// Centre the volume on the optical axis. Both halves of the scan can
// pass through y=0 without hitting a floor or a volume boundary.
const lo = vec3f(-14.0, -7.0, -31.0);
const span = vec3f(28.0, 24.0, 34.0);
const sides = 240u;
const steps = 96u;
const inner = 0.63;

fn outline(j: u32) -> f32 {
    let k = j % sides;
    return f.g[26u+k/4u][k%4u];
}
fn section(j: u32) -> f32 {
    return f.g[86u+j/4u][j%4u];
}
fn radius(q: vec3f) -> f32 {
    // Undo the rotation before looking up the very same chords the
    // triangles use. The noise stays in room coordinates as they turn.
    let cs = f.g[1].xy;
    let v = vec2f(dot(q.xy, cs), dot(q.xy, vec2f(-cs.y, cs.x)));
    let a = fract(atan2(v.y, v.x+1e-7)/TAU)*f32(sides);
    let u = saturate(-q.z/f.g[3].w)*f32(steps);
    let j = u32(a);
    let k = min(u32(u), steps-1u);
    return mix(outline(j), outline(j+1u), fract(a))*mix(section(k), section(k+1u), u-f32(k));
}

fn tint(z: f32, inside: f32) -> vec3f {
    let h = 0.5+0.5*sin(0.41*z-0.24*f.g[1].z);
    return mix(mix(f.g[23].rgb, f.g[24].rgb, h), f.g[25].rgb, inside);
}

fn density(p: vec3f) -> f32 {
    let q = (p-f.g[0].xyz)/26.0;
    let a = textureSampleLevel(noise, wrap_smp, q, 0.0).b;
    let b = textureSampleLevel(noise, wrap_smp, q*2.7+0.37, 0.0).b;
    return f.g[0].w*smoothstep(0.345, 0.58, 0.62*a+0.38*b);
}

fn wisps(p: vec3f) -> f32 {
    let fine = textureSampleLevel(noise, wrap_smp, (p-1.6*f.g[0].xyz)*(3.0/26.0)+0.53, 0.0).b;
    return smoothstep(0.27, 0.63, fine);
}

@compute @workgroup_size(4, 4, 4)
fn splat(@builtin(global_invocation_id) id: vec3u) {
    let p = lo+(vec3f(id)+0.5)/vec3f(textureDimensions(light_out))*span;
    let q = p-f.g[3].xyz;
    let r = radius(q);
    let d = length(q.xy);
    // A 5 cm halo would disappear between 30 cm voxels. Interpolate
    // signed offsets first and apply the narrow profile in the march.
    textureStore(light_out, id, vec4f(d-r, d-inner*r, 0.0, density(p)));
}

fn extent(p: vec3f) -> f32 {
    let q = p-f.g[3].xyz;
    let end = 1.0-smoothstep(0.89, 1.0, -q.z/f.g[3].w);
    return end*smoothstep(0.06, 0.4, -q.z)*(1.0-smoothstep(10.0, 11.8, length(q.xy)));
}

struct Full { @builtin(position) pos: vec4f, @location(0) xy: vec2f }
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> Full {
    let xy = vec2f(f32((i<<1u)&2u), f32(i&2u))*2.0-1.0;
    return Full(vec4f(xy, 1.0, 1.0), xy);
}

// Integral of a parabolic light profile through the two shells. Each
// segment contributes only its length inside +/-5 cm of a surface.
fn crossing(a: vec2f, b: vec2f) -> vec2f {
    let width = vec2f(0.05);
    let d = max(abs(b-a), vec2f(0.0001));
    let x = min(a,b);
    return (smoothstep(-width,width,x+d)-smoothstep(-width,width,x))*(4.0/3.0)*width/d;
}

@fragment fn fs_smoke(i: Full) -> @location(0) vec4f {
    let m = transpose(f.view_proj);
    let dir = m[3].xyz + m[0].xyz*i.xy.x/dot(m[0].xyz,m[0].xyz)
                       + m[1].xyz*i.xy.y/dot(m[1].xyz,m[1].xyz);
    let ro = f.cam.xyz;
    let rd = normalize(dir);
    let depth = textureLoad(scene, vec2i(i.pos.xy), 0);
    let scale = dot(m[2].xyz, m[3].xyz);
    let limit = length(dir)*(scale*m[3].w-m[2].w)/max(scale-depth, 1e-6);
    // All three camera paths are inside the box. Clip at the exit,
    // the aperture plane or the first piece of opaque hardware.
    let far_corner = select(lo, lo+span, rd>vec3f(0.0));
    let exit_dist = abs(far_corner-ro)/max(abs(rd),vec3f(1e-6));
    let stop = min(limit, (f.g[3].z-ro.z)/max(rd.z, 1e-6));
    let last = min(stop, min(exit_dist.x,min(exit_dist.y,exit_dist.z)));
    let first = f.g[2].z;
    if last<=first { return vec4f(0.0); }
    let dt = (last-first)/20.0;
    var prev = textureSampleLevel(light_vol, clamp_smp, (ro+rd*first-lo)/span, 0.0);
    var rgb = vec3f(0.0);
    for (var k = 1; k<=20; k++) {
        let t = first+f32(k)*dt;
        let value = textureSampleLevel(light_vol, clamp_smp, (ro+rd*t-lo)/span, 0.0);
        let path = crossing(prev.xy, value.xy)*vec2f(1.0, f.g[2].x);
        let cloud = 0.5*(prev.a+value.a);
        prev = value;
        if max(path.x,path.y)*cloud < 0.0001 { continue; }
        let mid = t-0.5*dt;
        let p = ro+rd*mid;
        let fade = smoothstep(first, f.g[2].w, mid)*extent(p);
        let colour = tint(f.g[3].z-p.z, 0.0)*path.x+f.g[25].rgb*path.y;
        rgb += colour*(cloud*wisps(p)*fade*dt);
    }
    // Pure additive scattering. Unlit haze neither colours nor obscures the room.
    return vec4f(rgb*(0.085*ACES_MATCH*f.g[2].y), 0.0);
}

struct Sheet {
    @builtin(position) pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) scan: vec2f,
    @location(2) @interpolate(flat) nested: f32,
    @location(3) normal: vec3f,
}

@vertex
fn vs_sheet(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Sheet {
    // Cull the entire second skin before rasterization in single mode.
    if instance == 1u && f.g[2].x <= 0.0 {
        return Sheet(vec4f(2.0, 2.0, 2.0, 1.0), vec3f(0.0), vec2f(0.0), 1.0, vec3f(0.0));
    }
    let corner = array(vec2u(0,0), vec2u(0,1), vec2u(1,0), vec2u(1,0), vec2u(0,1), vec2u(1,1))[vertex%6u];
    let cell = vertex/6u;
    let j = (cell%sides+corner.x)%sides;
    let k = cell/sides+corner.y;
    let a = TAU*f32(j)/f32(sides);
    let scan = vec2f(cos(a), sin(a));
    let cs = f.g[1].xy;
    let dir = cs*scan.x+vec2f(-cs.y, cs.x)*scan.y;
    let scale = select(1.0, inner, instance == 1u);
    let spoke = outline(j);
    let dz = f.g[3].w/f32(steps);
    let p = f.g[3].xyz+vec3f(section(k)*scale*spoke*dir, -dz*f32(k));
    // A face normal per triangle would put spokes in the grazing
    // highlights. Differentiate both profiles across shared vertices.
    let da = (outline(j+1u)-outline(j+sides-1u))*f32(sides)/(2.0*TAU);
    let before = max(1u, k)-1u;
    let after = min(steps, k+1u);
    let slope = (section(after)-section(before))/(dz*f32(after-before));
    let n = vec3f(dir-vec2f(-dir.y, dir.x)*(da/spoke), slope*scale*spoke);
    return Sheet(f.view_proj*vec4f(p, 1.0), p, scan, f32(instance), normalize(n));
}

fn pixel_step(x: f32) -> f32 {
    return max(1e-5, length(vec2f(dpdx(x), dpdy(x))));
}

fn crest(z: f32, dz: f32, centres: vec4f, strength: vec4f) -> f32 {
    let d = abs(centres-z);
    let line = 1.0-smoothstep(vec4f(0.65*dz), vec4f(1.85*dz), d);
    let skirt = 1.0-smoothstep(vec4f(0.0), vec4f(0.14), d);
    return dot(strength, line+0.19*skirt);
}

@fragment
fn fs_sheet(i: Sheet) -> @location(0) vec4f {
    let p = i.wp;
    let eye = f.cam.xyz-p;
    let dist = length(eye);
    let incidence = dot(normalize(i.normal), eye/max(dist, 1e-5));
    let cosine = abs(incidence);
    let z = f.g[3].z-p.z;
    let time = f.g[1].z;
    // At a silhouette the cosine goes as sqrt(distance to the edge).
    // Use its signed derivative to keep the hot rim about two pixels
    // wide through turns, independent of the cone's projected size.
    let edge_px = cosine/(2.0*pixel_step(incidence));
    let rim = (1.0-smoothstep(0.45, 1.95, edge_px))*(1.0-smoothstep(0.09, 0.29, cosine));

    // From inside, a straight cone has no visible tangent. Thin layers
    // of drifting smoke cutting the sheet trace the actual closed shape
    // at successive depths. They share the rotation and kick deformation.
    let seat = f.cam.xyz-f.g[3].xyz;
    let axial = 1.0-smoothstep(0.12, 0.52, length(seat.xy)/abs(seat.z));
    let phase = z/2.2+0.09*sin(0.81*z-0.32*time)+0.12*sin(time*0.15)+0.33;
    let band_px = abs(phase-round(phase))/min(pixel_step(phase), 0.045);
    let outline_light = axial*(1.0-smoothstep(0.42, 1.35, band_px));
    let dz = min(pixel_step(z), 0.08);
    let lens = smoothstep(f.g[2].z, f.g[2].w, dist);
    let fade = lens*extent(p);
    if fade <= 0.0 { return vec4f(0.0); }

    let cloud = textureSampleLevel(light_vol, clamp_smp, (p-lo)/span, 0.0).a;
    let mist = smoothstep(0.005, 0.14, cloud)*cloud*(0.24+1.13*wisps(p));
    let kick = crest(z, dz, f.g[111], f.g[113])+crest(z, dz, f.g[112], f.g[114]);
    let ripple = 1.0+0.045*sin(8.0*z-6.0*time+3.0*i.scan.x+1.7*i.scan.y);
    let soft = 1.0-0.65*f.g[1].w;
    // Optical path through a thin shell. Both intersections contribute
    // on the side shot, so keep the face-on term very small.
    let path = 1.0/max(cosine, 1.0/32.0);
    let wall = 0.07*path + soft*(1.85*rim+2.05*outline_light+3.6*kick);
    let white = soft*(1.25*rim+0.17*outline_light+0.67*kick);
    let power = f.g[2].y*mix(1.0, f.g[2].x, i.nested);
    let light = tint(z, i.nested)*wall+vec3f(white);
    return vec4f(light*(ACES_MATCH*fade*power*mist*ripple), 0.0);
}
