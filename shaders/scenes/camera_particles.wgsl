// @sim 120000 @bloom 0.34 @tonemap agx
// @title Camera Particles
// @no-dancer
// Camera Particles: the DJ on the webcam (Settings > Camera) as a living
// cloud of 120,000 glowing particles in the show's colours, mirrored like a
// selfie; none of the camera picture is shown. Every particle chases a point
// on the body, and the points ride the camera's own motion (optical flow,
// camflow.rs), so the shape tracks every move; each particle catches up at
// its own pace, so a moving arm pulls a streaming trail of particles after
// it. The points swirl on a flow (faster with the mids). Each kick blows the cloud out from the body and it
// flows back (shape), and particles break off as dust that drifts up and
// away, more on kicks and in breakdowns. Only in rotation while a camera is
// sending frames.

// Its controls (Perform > scene controls): u.roto4 = dissolve, burst, flow,
// size; u.roto5 = colour, trails.

// pos.xy: where the particle is (screen uv, y down); pos.zw: the point on
// the body it chases. vel.xy: velocity (uv/s); vel.z: dust time left (s,
// 0 = with the body); vel.w: how visible it is.

struct POut {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) col: vec3<f32>,
};

// The camera's motion at a screen uv, uv per second (camflow.rs writes it
// into the last mip's colour as 0.5 + v / 4, in camera space, so x flips).
fn cam_flow(uv: vec2<f32>) -> vec2<f32> {
    let q = clamp(vec2<f32>(1.0 - uv.x, uv.y), vec2<f32>(0.0), vec2<f32>(1.0));
    let f = (textureSampleLevel(cam_tex, samp, q, 3.0).rg - vec2<f32>(0.5)) * 4.0;
    return vec2<f32>(-f.x, f.y);
}

// How much of the person is at a screen uv (the camera mirrored), from the
// cut-out at mip `lod`.
fn body(uv: vec2<f32>, lod: f32) -> f32 {
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 0.0;
    }
    return textureSampleLevel(cam_tex, samp, vec2<f32>(1.0 - uv.x, uv.y), lod).a;
}

// The direction into the body at uv: the blurred cut-out's slope.
fn inward(uv: vec2<f32>) -> vec2<f32> {
    let e = 0.03;
    let gx = body(uv + vec2<f32>(e, 0.0), 2.5) - body(uv - vec2<f32>(e, 0.0), 2.5);
    let gy = body(uv + vec2<f32>(0.0, e), 2.5) - body(uv - vec2<f32>(0.0, e), 2.5);
    let g = vec2<f32>(gx, gy);
    let l = length(g);
    return select(vec2<f32>(0.0), g / max(l, 1e-4), l > 1e-3);
}

// A fresh random point on the person near `at` (first within ~0.12 of the
// screen, then ~0.3), else anywhere; w = 0 when nothing hit.
fn spot_near(i: u32, at: vec2<f32>) -> vec3<f32> {
    let asp = aspect();
    for (var k = 0u; k < 10u; k++) {
        let a = sim_rand_f(i, 20u + 2u * k) * 6.2831853;
        let rr = select(0.3, 0.12, k < 5u) * sqrt(sim_rand_f(i, 21u + 2u * k));
        let h = at + vec2<f32>(cos(a) / asp, sin(a)) * rr;
        if body(h, 0.0) > 0.3 {
            return vec3<f32>(h, 1.0);
        }
    }
    for (var k = 0u; k < 8u; k++) {
        let h = vec2<f32>(sim_rand_f(i, 50u + 2u * k), sim_rand_f(i, 51u + 2u * k));
        if body(h, 0.0) > 0.3 {
            return vec3<f32>(h, 1.0);
        }
    }
    return vec3<f32>(at, 0.0);
}

fn sim_spawn(i: u32) -> Particle {
    var s = spot_near(i, vec2<f32>(0.5, 0.5));
    var p: Particle;
    p.pos = vec4<f32>(s.xy, s.xy);
    p.vel = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    return p;
}

fn sim_step(i: u32, p_in: Particle, dt: f32) -> Particle {
    var p = p_in;
    let asp = aspect();
    let dissolve = clamp(u.roto4.x, 0.0, 1.0);
    var pos = p.pos.xy;
    var tgt = p.pos.zw;
    var v = p.vel.xy;
    var dust = p.vel.z;
    var vis = p.vel.w;
    var has = true;
    var tv = vec2<f32>(0.0);

    // The flow, aspect-true; the mids speed it.
    let fl = sim_curl2(vec2<f32>(tgt.x * asp, tgt.y) * 3.0, u.clock4.z * 0.04 + f32(i & 1u) * 0.5);
    let flow = vec2<f32>(fl.x / asp, fl.y) * u.roto4.z * (0.04 + 0.12 * rx_mids() + 0.03 * rx_bass());

    if dust <= 0.0 {
        // The target moves with the person: the camera's motion where it is.
        tv = cam_flow(tgt);
        tgt += tv * dt;
        // Re-picked near the particle when it's off the person anyway (the
        // flow missed, or the mask disagrees: the blurred mask and a low bar,
        // since the mask runs ~0.1 s behind the camera), and now and then
        // (that keeps the density even).
        if body(tgt, 1.5) < 0.15 || sim_rand_f(i, 3u) < 0.25 * dt {
            // Near the old target, not the particle: a lagging particle
            // re-picking near itself stayed behind the person.
            let s = spot_near(i, tgt);
            has = s.z > 0.0;
            if has {
                tgt = s.xy;
            }
        }
        // A few re-appear somewhere else on the body (a lost particle, or
        // the global balance: a newly raised arm gets its share at once).
        // Optical flow can converge on a bright trouser seam. Redistribute
        // often enough that it cannot monopolise the whole point budget.
        if sim_rand_f(i, 9u) < 1.1 * dt || (body(pos, 3.0) < 0.01 && body(tgt, 0.0) < 0.2) {
            let s = spot_near(i, vec2<f32>(-9.0));
            if s.z > 0.0 {
                p.pos = vec4<f32>(s.xy, s.xy);
                p.vel = vec4<f32>(0.0, 0.0, 0.0, 0.0);
                return p;
            }
        }
        // Breaking off as dust: a trickle all the time, more on each kick
        // and in breakdowns (Dissolve scales all of it).
        let chance = dissolve * (0.03 * dt + 0.05 * simc.onset.x + 0.12 * u.calm * dt);
        if sim_rand_f(i, 4u) < chance {
            dust = 1.5 + 2.5 * sim_rand_f(i, 5u);
        }
    }

    if dust > 0.0 {
        // Dust drifts up and away on the flow, and fades as it goes.
        let wind = vec2<f32>(0.0, -0.08 - 0.06 * sim_rand(i, 6u)) + flow * 1.5;
        v += (wind - v) * (1.0 - exp(-3.0 * dt));
        dust = max(dust - dt, 0.0);
        if dust <= 0.0 {
            // Re-forms on the body: invisible, at a new point, fades in.
            let s = spot_near(i, pos);
            p.pos = vec4<f32>(s.xy, s.xy);
            p.vel = vec4<f32>(0.0, 0.0, 0.0, 0.0);
            return p;
        }
    } else {
        // Chasing its point on a well-damped spring, each particle at its
        // own pace (from ~0.08 s to ~0.3 s behind), so a moving limb pulls a
        // trail that strings out behind it and catches up.
        let slow = pow(sim_rand(i, 11u), 3.0);
        let k = mix(390.0, 48.0, slow);
        // The flow swirls it round its point (no drift: see above).
        let goal = tgt + flow * (0.045 + 0.31 * slow);
        // The quick ones also take on the person's own velocity, so the
        // figure sits on the person while moving (a spring alone lags in
        // proportion to speed); the slow ones don't, and string out into the
        // trail that catches up when the move stops or turns.
        let ff = tv * (1.0 - slow);
        v += ((goal - pos) * k + (ff - v) * 1.6 * sqrt(k)) * dt;
        // Each kick blows the cloud out of the body (away from the nearest
        // edge, plus a scatter) and the spring brings it back: an impulse,
        // so the push lands on the beat.
        let a = sim_rand(i, 7u) * 6.2831853;
        // Most points trace the body. A looser layer peels off in a
        // coherent wave before the springs pull it back to the same pose.
        let burst = simc.onset.x * u.roto4.y * (0.12 + 1.15 * slow);
        let outv = -inward(tgt) * vec2<f32>(1.0 / asp, 1.0) + vec2<f32>(cos(a) / asp, sin(a)) * 0.38;
        v += outv * burst;
    }
    pos += v * dt;

    // Visible with a body to chase (catching up included); dust fades over
    // its last second; a new particle fades in.
    let want_vis = select(select(0.0, 1.0, has), clamp(dust, 0.0, 1.0), dust > 0.0);
    vis += (want_vis - vis) * (1.0 - exp(-select(5.0, 8.0, want_vis > vis) * dt));
    p.pos = vec4<f32>(pos, tgt);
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
    let d = vv * (0.021 + 0.043 * rx_kick() * u.roto4.y);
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
    // Colour runs from icy white to the palette. Dust takes more colour.
    let key = f32(pcg(ii * 747796405u + 1u) & 0xFFFFu) / 65536.0;
    // Neighbours share a colour instead of averaging the whole palette
    // to white. Use the chased point so each strand keeps its colour.
    let band = 4.6 * pp.pos.w + 1.7 * pp.pos.z + u.clock4.x * 0.12;
    let pc = palette(0.5 + 0.46 * sin(band + 0.52 * key));
    let ice = vec3<f32>(0.65, 0.83, 1.0);
    let pal = clamp(u.roto5.x + select(0.0, 0.5, dust), 0.0, 1.0);
    let c = mix(ice, pc * pc * 1.55 + vec3<f32>(0.04), sqrt(pal));
    // The minimum screen footprint can cover several times the intended
    // area in the preview. Pay for that here, before additive blending.
    let footprint = min(1.0, 0.0021 / size);
    let power = select(0.055, 0.29, dust) * footprint * footprint * (size / len);
    o.col = c * power * pp.vel.w;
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
    let last = prev(in.uv);
    var col = last * (trails / (1.0 + 0.48 * max(last.r, max(last.g, last.b))));
    // A layer of grains pinned to the current matte guarantees coverage
    // even on a newly raised arm. Two looser banks peel away on the hit.
    let uv = in.uv;
    let cell = uv * vec2<f32>(aspect(), 1.0) * min(285.0, u.res_y * 0.46);
    let seed = hash21(floor(cell));
    let delta = fract(cell) - 0.5;
    let grain = (0.32 + seed) * (1.0 - smoothstep(0.11, 0.52, length(delta)));
    let band = 0.51 + 0.4 * sin(uv.y * 6.0 + u.clock4.x * 0.12);
    let pc = palette(band);
    let ink = mix(vec3<f32>(0.66, 0.84, 1.0), pc * pc + 0.08, clamp(u.roto5.x, 0.0, 1.0));
    let kick = rx_kick() * u.roto4.y;
    let warp = sin(uv.y * 14.0 - u.clock4.z * 0.26);
    let dx = vec2<f32>((0.012 + kick * 0.15) * (0.87 + 0.22 * warp + seed * 0.23) / aspect(), 0.0);
    let flank = max(body(uv + dx, 1.5), body(uv - dx, 1.5));
    let me = smoothstep(0.32, 0.67, body(uv, 0.0));
    let rim = me * (1.0 - smoothstep(0.45, 0.94, body(uv, 2.8)));
    let core = me * (0.19 + 0.97 * grain) + 0.9 * rim;
    col += ink * (core + (1.0 - me) * flank * grain * (0.27 + 0.65 * u.roto4.x));
    col += vec3<f32>(0.002, 0.002, 0.005);
    return vec4<f32>(finite(col), 1.0);
}
