// @sim 120000 @bloom 0.6 @tonemap agx
// @title Camera Particles
// @no-dancer
// Camera Particles: the DJ on the webcam (Settings > Camera), cut out of the
// room and rebuilt from 120,000 glowing particles in the camera's own
// colours, mirrored like a selfie. Every particle keeps a home on the body
// (re-picked when the person moves off it) and is sprung to it, so the
// figure follows every move in a flowing cloud. Each kick knocks the cloud
// off the body and it snaps back (shape), the mids swirl it (motion), and
// particles break off as dust that drifts up and away and comes back to
// re-form, more on kicks and in breakdowns. Only in rotation while a camera
// is sending frames.

// Its controls (Perform > scene controls): u.roto4 = dissolve, burst,
// swirl, size; u.roto5 = palette, trails.

// pos.xy: where the particle is (screen uv, y down); pos.zw: its home.
// vel.xy: velocity (uv/s); vel.z: dust time left (s, 0 = on the body);
// vel.w: how visible it is (fades in after re-forming, out without a home).

struct POut {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) col: vec3<f32>,
};

// How much of the person is at a screen uv (the camera mirrored).
fn body(uv: vec2<f32>) -> f32 {
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 0.0;
    }
    return cam_person(vec2<f32>(1.0 - uv.x, uv.y));
}

// A particle's home: the first of its own 24 fixed spots on the screen
// that's on the person (w = 0 when none is). Every particle's first hit is
// equally likely anywhere on the body, so the body is always evenly
// covered, wherever it moves; as the person moves, a particle whose spot
// they leave hops to its next one.
fn find_home(i: u32) -> vec3<f32> {
    for (var k = 0u; k < 24u; k++) {
        let h = vec2<f32>(0.12 + 0.76 * sim_rand(i, 10u + 2u * k), 0.04 + 0.96 * sim_rand(i, 11u + 2u * k));
        if body(h) > 0.5 {
            return vec3<f32>(h, 1.0);
        }
    }
    return vec3<f32>(0.5, 0.5, 0.0);
}

fn sim_spawn(i: u32) -> Particle {
    let h = find_home(i);
    var p: Particle;
    p.pos = vec4<f32>(h.xy, h.xy);
    p.vel = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    return p;
}

fn sim_step(i: u32, p_in: Particle, dt: f32) -> Particle {
    var p = p_in;
    let asp = aspect();
    let dissolve = clamp(u.roto4.x, 0.0, 1.0);
    let found = find_home(i);
    let has_home = found.z > 0.0;
    let home = select(p.pos.zw, found.xy, has_home);
    // A hop to another spot (the person moved off the last) is a jump, not
    // a flight: particles crossing the body smeared the whole figure.
    if has_home && p.vel.z <= 0.0 && distance(home, p.pos.zw) > 0.02 {
        p.pos = vec4<f32>(home, home);
        p.vel = vec4<f32>(0.0, 0.0, 0.0, 0.0);
        return p;
    }
    var v = p.vel.xy;
    var dust = p.vel.z;
    // Breaking off as dust: a trickle all the time, more on each kick and in
    // breakdowns (the Dissolve control scales all of it).
    if dust <= 0.0 && has_home {
        let chance = dissolve * (0.02 * dt + 0.06 * simc.onset.x + 0.12 * u.calm * dt);
        if sim_rand_f(i, 4u) < chance {
            dust = 1.5 + 2.5 * sim_rand_f(i, 5u);
        }
    }
    // The swirl, in aspect-true space (the mids stir it).
    let sw = sim_curl2(vec2<f32>(p.pos.x * asp, p.pos.y) * 2.2, u.clock4.z * 0.03);
    let swirl = u.roto4.z * (0.03 + 0.25 * u.lvl4.y);
    if dust > 0.0 {
        // Dust drifts up and away on the flow, and fades as it goes.
        let wind = vec2<f32>(0.0, -0.10 - 0.06 * sim_rand(i, 6u)) + vec2<f32>(sw.x / asp, sw.y) * (0.12 + swirl);
        v += (wind - v) * (1.0 - exp(-3.0 * dt));
        dust -= dt;
        if dust <= 0.0 {
            // Re-forms on the body: back home, faded out, fades in.
            dust = 0.0;
            p.pos = vec4<f32>(home, home);
            p.vel = vec4<f32>(0.0, 0.0, 0.0, 0.0);
            return p;
        }
    } else {
        // Sprung to home (stiff, well damped), the swirl riding on top.
        let k = 90.0;
        let d = home - p.pos.xy;
        v += (d * k - v * 1.7 * sqrt(k)) * dt;
        v += vec2<f32>(sw.x / asp, sw.y) * swirl * 0.04;
        // Each kick knocks it off the body, outward from its own home on a
        // random heading (an impulse, so the push lands on the beat).
        let a = sim_rand(i, 7u) * 6.2831853;
        let kick = simc.onset.x * u.roto4.y * (0.12 + 0.3 * sim_rand(i, 8u));
        v += vec2<f32>(cos(a) / asp, sin(a)) * kick;
    }
    let pos = p.pos.xy + v * dt;
    // Visible while it has a body to belong to; dust fades over its last second.
    let want_vis = select(0.0, 1.0, has_home) * select(1.0, clamp(dust, 0.0, 1.0), dust > 0.0);
    let vis = p.vel.w + (want_vis - p.vel.w) * (1.0 - exp(-select(4.0, 14.0, want_vis > p.vel.w) * dt));
    p.pos = vec4<f32>(pos, home);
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
    // A streak along its motion: fast particles smear.
    let d = vv * 0.035;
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
    // Its colour: the camera's at its home, toward the palette by the
    // Palette control; dust cools into the palette as it drifts.
    let h = pp.pos.zw;
    // The camera's hue at a lifted level: a DJ under club lighting is mostly
    // dark, and taken as it is only the lit patches showed (as blobs).
    let raw = untonemap(cam_lod(vec2<f32>(1.0 - h.x, h.y), 0.5));
    let l = dot(raw, vec3<f32>(0.299, 0.587, 0.114));
    // Hue from the brightest channel (stable even in the near-black), paled
    // where the camera has little colour to give.
    let hue = raw / max(max(raw.r, max(raw.g, raw.b)), 1e-3);
    let cc = mix(vec3<f32>(0.85, 0.9, 1.0), hue, 0.65) * (0.6 + 0.6 * smoothstep(0.0, 0.4, l));
    let pc = palette(fract(h.y * 0.7 + u.clock4.x * 0.02));
    let pal = clamp(u.roto5.x + select(0.0, 0.5, dust), 0.0, 1.0);
    let c = mix(cc * 1.4 + vec3<f32>(0.02), pc * pc * 1.2, pal);
    let speed = length(vv);
    o.col = c * (0.3 + 0.1 * u.pres4.y + 0.05 * min(speed, 2.0)) * select(1.0, 0.6, dust) * (size / len) * pp.vel.w;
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
