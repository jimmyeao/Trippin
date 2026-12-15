// @sim 120000 @bloom 0.6 @tonemap agx
// @title Camera Particles
// @no-dancer
// Camera Particles: the DJ on the webcam (Settings > Camera) as a living
// cloud of 120,000 glowing particles in the show's colours, mirrored like a
// selfie; none of the camera picture is shown. The particles stream through
// the shape of the body on a slow flow (faster with the mids) and are held in
// it by the cut-out's pull, so when the person moves the cloud pours after
// them. Each kick blows the cloud out from the body and it flows back
// (shape), and particles break off as dust that drifts up and away, more on
// kicks and in breakdowns. Only in rotation while a camera is sending frames.

// Its controls (Perform > scene controls): u.roto4 = dissolve, burst, flow,
// size; u.roto5 = colour, trails.

// pos.xy: where the particle is (screen uv, y down); pos.z: its age (s);
// pos.w: its colour key. vel.xy: velocity (uv/s); vel.z: dust time left
// (s, 0 = in the body); vel.w: how visible it is.

struct POut {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) col: vec3<f32>,
};

// How much of the person is at a screen uv (the camera mirrored), from the
// cut-out blurred to mip `lod` (the blur makes a pull that reaches outside).
fn body(uv: vec2<f32>, lod: f32) -> f32 {
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 0.0;
    }
    return textureSampleLevel(cam_tex, samp, vec2<f32>(1.0 - uv.x, uv.y), lod).a;
}

// The direction into the body at uv: the blurred cut-out's slope.
fn inward(uv: vec2<f32>, lod: f32, e: f32) -> vec2<f32> {
    let gx = body(uv + vec2<f32>(e, 0.0), lod) - body(uv - vec2<f32>(e, 0.0), lod);
    let gy = body(uv + vec2<f32>(0.0, e), lod) - body(uv - vec2<f32>(0.0, e), lod);
    return vec2<f32>(gx, gy) / (2.0 * e);
}

// A fresh random spot on the person (w = 0 when none of the tries hit).
fn spot(i: u32) -> vec3<f32> {
    for (var k = 0u; k < 12u; k++) {
        let h = vec2<f32>(sim_rand_f(i, 20u + 2u * k), sim_rand_f(i, 21u + 2u * k));
        if body(h, 0.0) > 0.6 {
            return vec3<f32>(h, 1.0);
        }
    }
    return vec3<f32>(0.5, 0.5, 0.0);
}

fn life(i: u32) -> f32 {
    return 1.2 + 1.8 * sim_rand(i, 3u);
}

fn sim_spawn(i: u32) -> Particle {
    let s = spot(i);
    var p: Particle;
    // Start at a random age so the cloud doesn't renew all at once.
    p.pos = vec4<f32>(s.xy, life(i) * sim_rand(i, 2u), sim_rand(i, 1u));
    p.vel = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    return p;
}

fn sim_step(i: u32, p_in: Particle, dt: f32) -> Particle {
    var p = p_in;
    let asp = aspect();
    let dissolve = clamp(u.roto4.x, 0.0, 1.0);
    var pos = p.pos.xy;
    var v = p.vel.xy;
    var age = p.pos.z + dt;
    var dust = p.vel.z;
    let b = body(pos, 0.0);
    let far = body(pos, 3.0);

    // Renewal: at the end of its life, or lost far from the person (they
    // moved away faster than it could follow), a particle comes back at a
    // new spot on the body, invisible, and fades in.
    if (age > life(i) && dust <= 0.0) || (far < 0.01 && dust <= 0.0) {
        let s = spot(i);
        if s.z > 0.0 {
            p.pos = vec4<f32>(s.xy, 0.0, p.pos.w);
            p.vel = vec4<f32>(0.0, 0.0, 0.0, 0.0);
            return p;
        }
    }

    // Breaking off as dust: a trickle all the time, more on each kick and in
    // breakdowns (Dissolve scales all of it).
    if dust <= 0.0 && b > 0.3 {
        let chance = dissolve * (0.03 * dt + 0.05 * simc.onset.x + 0.12 * u.calm * dt);
        if sim_rand_f(i, 4u) < chance {
            dust = 1.5 + 2.5 * sim_rand_f(i, 5u);
        }
    }

    // The flow through the figure, aspect-true; the mids speed it.
    let fl = sim_curl2(vec2<f32>(pos.x * asp, pos.y) * 3.0, u.clock4.z * 0.04 + f32(i & 1u) * 0.5);
    let flow = vec2<f32>(fl.x / asp, fl.y) * u.roto4.z * (0.05 + 0.12 * u.lvl4.y + 0.04 * u.pres4.x);

    if dust > 0.0 {
        // Dust drifts up and away on the flow, and fades as it goes.
        let wind = vec2<f32>(0.0, -0.08 - 0.06 * sim_rand(i, 6u)) + flow * 1.5;
        v += (wind - v) * (1.0 - exp(-3.0 * dt));
        dust = max(dust - dt, 0.0);
        if dust <= 0.0 {
            age = life(i) + 1.0; // renewed on the body next frame
        }
    } else {
        // Held in the shape: inside, it rides the flow; toward the edge and
        // outside, the cut-out's slope pulls it back in (the blurrier mip
        // reaches further), so a moving person drags the cloud after them.
        var g = inward(pos, 1.5, 0.012);
        if dot(g, g) < 0.04 {
            g = inward(pos, 3.0, 0.04);
        }
        let gl = length(g);
        let gdir = select(vec2<f32>(0.0), g / max(gl, 1e-4), gl > 1e-3);
        let out = 1.0 - smoothstep(0.3, 0.6, b);
        let pull = gdir * out * (0.35 + 0.9 * (1.0 - b));
        let target_v = flow * (0.4 + 0.6 * smoothstep(0.3, 0.6, b)) + pull;
        v += (target_v - v) * (1.0 - exp(-6.0 * dt));
        // Each kick blows the cloud out of the body (away from the nearest
        // edge, plus a scatter) and the pull brings it back: an impulse, so
        // the push lands on the beat.
        let a = sim_rand(i, 7u) * 6.2831853;
        let kick = simc.onset.x * u.roto4.y * (0.08 + 0.22 * sim_rand(i, 8u));
        let outv = -gdir * 0.7 + vec2<f32>(cos(a) / asp, sin(a)) * 0.6;
        v += outv * kick;
    }
    pos += v * dt;

    // Visible in the body and as dust; fading in when new and out at its end.
    let lf = life(i);
    let env = smoothstep(0.0, 0.35, age) * (1.0 - smoothstep(lf - 0.5, lf, age));
    let inb = smoothstep(0.1, 0.5, body(pos, 0.5));
    let want_vis = select(env * inb, clamp(dust, 0.0, 1.0), dust > 0.0);
    let vis = p.vel.w + (want_vis - p.vel.w) * (1.0 - exp(-10.0 * dt));
    p.pos = vec4<f32>(pos, age, p.pos.w);
    p.vel = vec4<f32>(v, dust, vis);
    return p;
}

@vertex
fn vs_particles(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> POut {
    var o: POut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.q = vec2<f32>(0.0);
    o.col = vec3<f32>(0.0);
    let pp = sim_p[ii];
    if pp.vel.w < 0.01 {
        return o;
    }
    // Screen space, x aspect-true, y up.
    let asp = aspect();
    let sa = vec2<f32>((pp.pos.x * 2.0 - 1.0) * asp, 1.0 - pp.pos.y * 2.0);
    let vv = vec2<f32>(pp.vel.x * 2.0 * asp, -pp.vel.y * 2.0);
    // A streak along its motion: speed reads as shape.
    let d = vv * 0.05;
    let dl = length(d);
    let tang = select(vec2<f32>(1.0, 0.0), d / max(dl, 1e-6), dl > 1e-5);
    let nrm = vec2<f32>(-tang.y, tang.x);
    let dust = pp.vel.z > 0.0;
    let size = max(0.0021 * u.roto4.w * select(1.0, 0.8, dust), 1.2 / u.res_y);
    let len = size + 0.5 * dl;
    let corners = array<vec2<f32>, 3>(vec2<f32>(-1.732, -1.0), vec2<f32>(1.732, -1.0), vec2<f32>(0.0, 2.0));
    let q = corners[vi % 3u];
    let p = sa - 0.5 * d + tang * q.x * len + nrm * q.y * size;
    o.pos = vec4<f32>(p.x / asp, p.y, 0.0, 1.0);
    o.q = q;
    // Its colour: icy white light toward the show's palette (Colour), each
    // particle its own place on the gradient, drifting slowly; dust cools
    // fully into the palette. Fast particles run hotter.
    let pc = palette(fract(pp.pos.w * 0.6 + pp.pos.y * 0.4 + u.clock4.x * 0.02));
    let ice = vec3<f32>(0.75, 0.88, 1.0);
    let pal = clamp(u.roto5.x + select(0.0, 0.5, dust), 0.0, 1.0);
    let speed = length(vv);
    let c = mix(ice, pc * pc * 1.3 + vec3<f32>(0.03), pal) + vec3<f32>(0.25) * smoothstep(0.3, 1.2, speed);
    o.col = c * (0.32 + 0.1 * u.pres4.y) * select(1.0, 0.6, dust) * (size / len) * pp.vel.w;
    return o;
}

@fragment
fn fs_particles(in: POut) -> @location(0) vec4<f32> {
    let r2 = dot(in.q, in.q);
    if r2 > 1.0 {
        discard;
    }
    let g = 1.0 - r2;
    return vec4<f32>(in.col * g * g, 0.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Trails: last frame fading (the Trails control), over a near-black room.
    let trails = clamp(u.roto5.y, 0.0, 0.95);
    var col = prev(in.uv) * trails;
    col += vec3<f32>(0.002, 0.002, 0.005);
    return vec4<f32>(finite(col), 1.0);
}
